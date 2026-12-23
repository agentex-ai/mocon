//! 3A (Anytime, Anywhere, Any Device) Multi-Slot Portable Run Engine (`mocon-harness`).
//!
//! Embodies Mocon's three orthogonal runtime control dimensions:
//! 1. Cross-cutting step hooks (`mocon-kernel` `HookPoint::AgentPreTool`, `SecurityPreEgress`, etc.)
//! 2. Longitudinal Outcome Closure: First-class `OutcomeGate` + pluggable `OutcomeVerifier`s +
//!    `AcceptancePolicy` encompassing `GoalModePolicy` (Ralph Loop outer progression & stagnation breaker)
//! 3. Cross-layer Lease-Detached `HITL` (`WaitingHuman` checkpoint state releasing `epoch` lease while
//!    awaiting approval, clarification, or mobile camera/audio capture)

#[cfg(feature = "runtime")]
pub mod bridges;
#[cfg(feature = "cli")]
pub mod cli;
pub mod coding;
#[cfg(feature = "runtime")]
pub mod mcp_stdio;
#[cfg(feature = "wasm")]
pub mod wasm_sandbox;

#[cfg(feature = "runtime")]
mod runtime_core {
use anyhow::{Result, bail, ensure};
use mocon_fabric::PairedDevice;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

pub use crate::bridges::{DshHookBridgePlugin, DshPreToolRule, McpSingleStringBridge};
pub use crate::mcp_stdio::McpStdioHost;
#[cfg(feature = "wasm")]
pub use crate::wasm_sandbox::{
    InMemoryWasmKvBackend, WasmExecutionReceipt, WasmHookInterceptorPlugin, WasmKvBackend,
    WasmOutcomeVerifierPlugin, WasmProtocolTranslatorPlugin, WasmSandboxLimits, WasmTextToolPlugin,
    compile_wasm_or_wat, execute_wasm_entrypoint_with_kv, execute_wasm_text_tool,
};

/// Default 3A execution lease duration (30s TTL, renewed every 10s by active worker).
pub const DEFAULT_LEASE_TTL_SECS: u64 = 30;

/// Human-in-the-loop suspension reason unifying pre-tool approval, missing input clarification,
/// deliverable sign-off, and cross-device mobile peripheral capture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum HitlTicket {
    ToolApproval {
        action: String,
        prompt: String,
    },
    ClarificationInput {
        question: String,
    },
    DeviceCapture {
        target_device_id: String,
        capture_modality: String,
        prompt: String,
    },
    DeliverableReview {
        artifact_name: String,
        prompt: String,
    },
}

/// Lifecycle state of a portable 3A run across inner steps, HITL suspensions, and Goal Mode rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum RunLifecycle {
    Running,
    /// Lease-detached suspension awaiting human response; `holder_device_id` is cleared so workers stay free.
    WaitingHuman {
        ticket: HitlTicket,
    },
    /// Single-round policy finished with repairable gaps returned to user (Goal Mode disabled).
    StoppedWithCandidate {
        failed_items: Vec<String>,
    },
    /// Goal Mode halted automatically due to consecutive identical failure signatures or exhausted repair rounds.
    GoalModeHalted {
        reason: String,
        failed_items: Vec<String>,
    },
    FailedUnrecoverable {
        reason: String,
    },
    Completed,
    Cancelled,
}

/// Idempotent checkpoint entry committed by an active lease holder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommittedStep {
    pub step_index: u32,
    pub round_index: u32,
    pub epoch: u64,
    pub device_id: String,
    pub idempotency_key: String,
    pub summary: String,
    pub tool_receipt: Value,
}

/// Candidate or final deliverable inspected by the Harness `OutcomeGate`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliverableArtifact {
    pub name: String,
    pub mime_type: String,
    pub content: String,
    pub sha256: String,
    pub verified_citations_count: usize,
}

impl DeliverableArtifact {
    pub fn new_text(
        name: impl Into<String>,
        mime_type: impl Into<String>,
        content: impl Into<String>,
        verified_citations_count: usize,
    ) -> Self {
        let content = content.into();
        let sha256 = sha256_hex(content.as_bytes());
        Self {
            name: name.into(),
            mime_type: mime_type.into(),
            content,
            sha256,
            verified_citations_count,
        }
    }
}

/// Canonical four-state verdict produced by Mocon's Harness `OutcomeGate`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "kebab-case")]
pub enum OutcomeVerdict {
    Passed {
        evidence_summary: String,
    },
    Repairable {
        failed_items: Vec<String>,
        /// Stable fingerprint used by Goal Mode to detect repeated identical failures (stagnation).
        failure_signature: String,
        suggested_next_step: String,
    },
    NeedsHuman {
        ticket: HitlTicket,
    },
    Unrecoverable {
        reason: String,
    },
}

/// Extension Slot (`OutcomeVerifierSlot`): Domain-specific deterministic verifier plugged into `OutcomeGate`.
pub trait OutcomeVerifier: Send + Sync {
    fn verifier_id(&self) -> &str;
    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict>;
}

/// Built-in configurable deterministic artifact & citation verifier for workflows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterministicArtifactVerifier {
    pub id: String,
    pub require_non_empty_artifact: bool,
    pub min_verified_citations: usize,
    pub required_substring: Option<String>,
}

impl OutcomeVerifier for DeterministicArtifactVerifier {
    fn verifier_id(&self) -> &str {
        &self.id
    }

    fn evaluate(
        &self,
        _run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let Some(artifact) = candidate else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing deliverable artifact".into()],
                failure_signature: "missing-artifact".into(),
                suggested_next_step: "Call artifact generation tool before finishing turn.".into(),
            });
        };

        let computed = sha256_hex(artifact.content.as_bytes());
        if !computed.eq_ignore_ascii_case(&artifact.sha256) {
            return Ok(OutcomeVerdict::Unrecoverable {
                reason: "deliverable SHA-256 integrity check failed".into(),
            });
        }

        let mut failures = Vec::new();
        if self.require_non_empty_artifact && artifact.content.trim().is_empty() {
            failures.push("deliverable content is empty".to_owned());
        }
        if artifact.verified_citations_count < self.min_verified_citations {
            failures.push(format!(
                "verified citations {} < required {}",
                artifact.verified_citations_count, self.min_verified_citations
            ));
        }
        if let Some(sub) = &self.required_substring
            && !artifact.content.contains(sub)
        {
            failures.push(format!("missing required verification marker '{sub}'"));
        }

        if failures.is_empty() {
            Ok(OutcomeVerdict::Passed {
                evidence_summary: format!(
                    "verified sha256={} with {} citations",
                    &artifact.sha256[..12],
                    artifact.verified_citations_count
                ),
            })
        } else {
            let sig = failures.join("|");
            Ok(OutcomeVerdict::Repairable {
                failed_items: failures,
                failure_signature: sig,
                suggested_next_step: "Fix failing verification checks and resubmit deliverable."
                    .into(),
            })
        }
    }
}

fn extract_json_candidate_slice(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(after_open) = trimmed.strip_prefix("```json")
        && let Some((inner, _)) = after_open.split_once("```")
    {
        return inner.trim();
    }
    if let Some(after_open) = trimmed.strip_prefix("```")
        && let Some((inner, _)) = after_open.split_once("```")
    {
        return inner.trim();
    }
    trimmed
}

/// Built-in deterministic JSON schema/fields verifier (`verifier_id = "structured-json-deliverable"`).
/// Validates JSON syntax and optional `run.plugin_scoped_state["required_json_fields"]` keys.
#[derive(Clone, Debug, Default)]
pub struct StructuredJsonOutcomeVerifier;

impl OutcomeVerifier for StructuredJsonOutcomeVerifier {
    fn verifier_id(&self) -> &str {
        "structured-json-deliverable"
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let Some(artifact) = candidate else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing JSON deliverable artifact".into()],
                failure_signature: "missing-json-artifact".into(),
                suggested_next_step: "Emit a valid JSON deliverable before finishing turn.".into(),
            });
        };
        let computed = sha256_hex(artifact.content.as_bytes());
        if !computed.eq_ignore_ascii_case(&artifact.sha256) {
            return Ok(OutcomeVerdict::Unrecoverable {
                reason: "deliverable SHA-256 integrity check failed".into(),
            });
        }
        let json_slice = extract_json_candidate_slice(&artifact.content);
        let parsed: Value = match serde_json::from_str(json_slice) {
            Ok(v) => v,
            Err(e) => {
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: vec![format!("invalid JSON syntax: {e}")],
                    failure_signature: "invalid-json-syntax".into(),
                    suggested_next_step:
                        "Return strictly valid JSON matching all required fields.".into(),
                });
            }
        };

        let required_fields: Vec<String> = run
            .plugin_scoped_state
            .get("required_json_fields")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        if !required_fields.is_empty() {
            let Some(obj) = parsed.as_object() else {
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: vec!["top-level JSON value must be an object".into()],
                    failure_signature: "json-not-object".into(),
                    suggested_next_step: "Wrap output as a JSON object with required keys.".into(),
                });
            };
            let mut missing = Vec::new();
            for key in &required_fields {
                if obj.get(key).is_none_or(Value::is_null) {
                    missing.push(format!("missing required JSON field '{key}'"));
                }
            }
            if !missing.is_empty() {
                let sig = missing.join("|");
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: missing,
                    failure_signature: sig,
                    suggested_next_step:
                        "Populate every missing non-null JSON key and resubmit.".into(),
                });
            }
        }

        Ok(OutcomeVerdict::Passed {
            evidence_summary: format!(
                "verified valid JSON deliverable sha256={} ({} required fields checked)",
                &artifact.sha256[..12],
                required_fields.len()
            ),
        })
    }
}

/// Built-in HTTP state/selector readback verifier (`verifier_id = "http-readback-verified"`).
/// Checks `run.plugin_scoped_state["http_readback_receipt"]` for a 2xx HTTP status and zero missing selectors.
#[derive(Clone, Debug, Default)]
pub struct HttpReadbackOutcomeVerifier;

impl OutcomeVerifier for HttpReadbackOutcomeVerifier {
    fn verifier_id(&self) -> &str {
        "http-readback-verified"
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        if let Some(artifact) = candidate {
            let computed = sha256_hex(artifact.content.as_bytes());
            if !computed.eq_ignore_ascii_case(&artifact.sha256) {
                return Ok(OutcomeVerdict::Unrecoverable {
                    reason: "deliverable SHA-256 integrity check failed".into(),
                });
            }
        }

        let Some(receipt) = run.plugin_scoped_state.get("http_readback_receipt") else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing http_readback_receipt in run state".into()],
                failure_signature: "missing-http-readback-receipt".into(),
                suggested_next_step:
                    "Run HTTP readback verification against target endpoint before completing turn."
                        .into(),
            });
        };

        let status_code = receipt
            .get("status_code")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let url = receipt
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or("<unknown-url>");
        let missing_selectors: Vec<String> = receipt
            .get("missing_selectors")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();

        let mut failures = Vec::new();
        if !(200..300).contains(&status_code) {
            failures.push(format!("HTTP readback status {status_code} is not 2xx on {url}"));
        }
        for sel in &missing_selectors {
            failures.push(format!("HTTP readback missing expected content '{sel}'"));
        }

        if failures.is_empty() {
            Ok(OutcomeVerdict::Passed {
                evidence_summary: format!("verified HTTP {status_code} readback on {url}"),
            })
        } else {
            let sig = failures.join("|");
            Ok(OutcomeVerdict::Repairable {
                failed_items: failures,
                failure_signature: sig,
                suggested_next_step:
                    "Fix service response or expected UI/API state and re-run HTTP readback.".into(),
            })
        }
    }
}

/// Goal Mode (outer Ralph Loop) settings embedded inside [`AcceptancePolicy`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalModePolicy {
    /// Maximum additional outer repair rounds sharing the run's step & token budget.
    pub max_repair_rounds: u32,
    /// Consecutive identical `failure_signature` threshold triggering automatic stagnation stop (default 2).
    pub max_consecutive_same_failure: u32,
    /// When `true`, autonomous repair rounds restrict routing strictly to local $0 BYOC compute.
    pub local_compute_only_repairs: bool,
}

impl Default for GoalModePolicy {
    fn default() -> Self {
        Self {
            max_repair_rounds: 2,
            max_consecutive_same_failure: 2,
            local_compute_only_repairs: false,
        }
    }
}

/// Acceptance & Continuation Policy binding a run to an `OutcomeGate` verifier and optional `Goal Mode`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcceptancePolicy {
    /// Registered `OutcomeVerifier` ID; `None` uses baseline integrity check (pass when turn finishes cleanly).
    pub verifier_id: Option<String>,
    /// Optional Goal Mode outer Ralph Loop configuration.
    pub goal_mode: Option<GoalModePolicy>,
}

/// Compact Ralph Loop handoff brief persisted across outer Goal Mode repair rounds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RalphLoopBrief {
    pub repair_round: u32,
    pub failed_items: Vec<String>,
    pub failure_signature: String,
    pub suggested_next_step: String,
}

/// Portable 3A run state completely free of hardcoded workflow fields.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortableRun {
    pub run_id: String,
    pub title: String,
    pub state: RunLifecycle,
    /// Empty when lease-detached (`WaitingHuman` / terminal states).
    pub holder_device_id: Option<String>,
    /// Monotonically increasing fencing token incremented on every handoff, takeover, or HITL resume.
    pub epoch: u64,
    pub lease_expires_epoch_secs: u64,
    pub remaining_steps_budget: u32,
    pub current_round: u32,
    pub repair_rounds_used: u32,
    pub last_failure_signature: Option<String>,
    pub consecutive_same_failures: u32,
    pub acceptance: AcceptancePolicy,
    pub ralph_brief: Option<RalphLoopBrief>,
    pub required_capabilities: BTreeSet<String>,
    pub steps: Vec<CommittedStep>,
    pub plugin_scoped_state: BTreeMap<String, Value>,
    pub candidate_deliverable: Option<DeliverableArtifact>,
    pub verified_deliverable: Option<DeliverableArtifact>,
    pub outcome_evidence: Option<String>,
    #[serde(default)]
    pub parent_run_id: Option<String>,
    #[serde(default)]
    pub child_run_ids: Vec<String>,
}

/// Multi-slot 3A cross-device run coordinator & `OutcomeGate` host.
#[derive(Default)]
pub struct HarnessEngine {
    runs: BTreeMap<String, PortableRun>,
    verifiers: BTreeMap<String, Arc<dyn OutcomeVerifier>>,
    next_seq: u64,
}

impl HarnessEngine {
    pub fn new() -> Self {
        let mut engine = Self::default();
        // Register default deterministic verifiers usable out-of-the-box by workflows
        engine.register_verifier(Arc::new(DeterministicArtifactVerifier {
            id: "strict-cited-artifact".to_owned(),
            require_non_empty_artifact: true,
            min_verified_citations: 1,
            required_substring: None,
        }));
        engine.register_verifier(Arc::new(StructuredJsonOutcomeVerifier));
        engine.register_verifier(Arc::new(HttpReadbackOutcomeVerifier));
        engine
    }

    pub fn register_verifier(&mut self, verifier: Arc<dyn OutcomeVerifier>) {
        self.verifiers
            .insert(verifier.verifier_id().to_owned(), verifier);
    }

    pub fn unregister_verifier(&mut self, verifier_id: &str) -> bool {
        self.verifiers.remove(verifier_id).is_some()
    }

    pub fn verifiers(&self) -> Vec<String> {
        self.verifiers.keys().cloned().collect()
    }

    pub fn upsert_run(&mut self, run: PortableRun) {
        if let Some(num) = run
            .run_id
            .strip_prefix("run-")
            .and_then(|s| s.parse::<u64>().ok())
            && num > self.next_seq
        {
            self.next_seq = num;
        }
        self.runs.insert(run.run_id.clone(), run);
    }

    pub fn get_run(&self, run_id: &str) -> Option<&PortableRun> {
        self.runs.get(run_id)
    }

    pub fn list_runs(&self) -> Vec<PortableRun> {
        self.runs.values().cloned().collect()
    }

    pub fn create_run(
        &mut self,
        title: impl Into<String>,
        initiator_device_id: impl Into<String>,
        required_capabilities: BTreeSet<String>,
        steps_budget: u32,
        acceptance: AcceptancePolicy,
        now_epoch_secs: u64,
    ) -> PortableRun {
        self.next_seq += 1;
        let run_id = format!("run-{:05}", self.next_seq);
        let run = PortableRun {
            run_id: run_id.clone(),
            title: title.into(),
            state: RunLifecycle::Running,
            holder_device_id: Some(initiator_device_id.into()),
            epoch: 1,
            lease_expires_epoch_secs: now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS),
            remaining_steps_budget: steps_budget.max(1),
            current_round: 1,
            repair_rounds_used: 0,
            last_failure_signature: None,
            consecutive_same_failures: 0,
            acceptance,
            ralph_brief: None,
            required_capabilities,
            steps: Vec::new(),
            plugin_scoped_state: BTreeMap::new(),
            candidate_deliverable: None,
            verified_deliverable: None,
            outcome_evidence: None,
            parent_run_id: None,
            child_run_ids: Vec::new(),
        };
        self.runs.insert(run_id, run.clone());
        run
    }

    /// Links a spawned child subagent run to its parent run in the 3A Subagent Tree.
    pub fn link_subagent_run(
        &mut self,
        parent_run_id: &str,
        child_run_id: &str,
    ) -> Result<(PortableRun, PortableRun)> {
        ensure!(
            self.runs.contains_key(parent_run_id),
            "parent run '{parent_run_id}' not found"
        );
        ensure!(
            self.runs.contains_key(child_run_id),
            "child run '{child_run_id}' not found"
        );
        if let Some(child) = self.runs.get_mut(child_run_id) {
            child.parent_run_id = Some(parent_run_id.to_owned());
        }
        if let Some(parent) = self.runs.get_mut(parent_run_id)
            && !parent.child_run_ids.iter().any(|c| c == child_run_id)
        {
            parent.child_run_ids.push(child_run_id.to_owned());
        }
        Ok((
            self.runs.get(parent_run_id).unwrap().clone(),
            self.runs.get(child_run_id).unwrap().clone(),
        ))
    }

    pub fn renew_lease(
        &mut self,
        run_id: &str,
        device_id: &str,
        epoch: u64,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let run = self.require_active_lease_mut(run_id, device_id, epoch, now_epoch_secs)?;
        run.lease_expires_epoch_secs = now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
        Ok(run.clone())
    }

    /// Commits an inner-loop step under `epoch` fencing with `idempotency_key` deduplication.
    pub fn commit_step(
        &mut self,
        run_id: &str,
        device_id: &str,
        epoch: u64,
        idempotency_key: impl Into<String>,
        summary: impl Into<String>,
        tool_receipt: Value,
        scoped_state_updates: BTreeMap<String, Value>,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let idem = idempotency_key.into();
        let run = self.require_active_lease_mut(run_id, device_id, epoch, now_epoch_secs)?;

        if run.steps.iter().any(|s| s.idempotency_key == idem) {
            return Ok(run.clone());
        }

        ensure!(
            run.remaining_steps_budget > 0,
            "run '{}' exhausted remaining step budget",
            run_id
        );
        run.remaining_steps_budget -= 1;
        let step_index = (run.steps.len() + 1) as u32;
        let round_index = run.current_round;
        run.steps.push(CommittedStep {
            step_index,
            round_index,
            epoch,
            device_id: device_id.to_owned(),
            idempotency_key: idem,
            summary: summary.into(),
            tool_receipt,
        });
        for (plugin_id, state_val) in scoped_state_updates {
            run.plugin_scoped_state.insert(plugin_id, state_val);
        }
        run.lease_expires_epoch_secs = now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
        Ok(run.clone())
    }

    /// Suspends a run for Lease-Detached HITL (triggered by inner `AgentPreTool` hook or `OutcomeGate`),
    /// releasing the active device lease so compute workers are never blocked waiting on humans.
    pub fn suspend_for_human(
        &mut self,
        run_id: &str,
        device_id: &str,
        epoch: u64,
        ticket: HitlTicket,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let run = self.require_active_lease_mut(run_id, device_id, epoch, now_epoch_secs)?;
        run.state = RunLifecycle::WaitingHuman { ticket };
        run.holder_device_id = None;
        run.lease_expires_epoch_secs = 0;
        Ok(run.clone())
    }

    /// Resumes a `WaitingHuman` run after human approval/clarification/capture, granting a new `epoch`
    /// to `resuming_device` (which can be ANY paired device satisfying `required_capabilities`!).
    pub fn resume_from_human(
        &mut self,
        run_id: &str,
        resuming_device: &PairedDevice,
        human_response: Value,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let Some(run) = self.runs.get_mut(run_id) else {
            bail!("run '{}' not found", run_id);
        };
        ensure!(
            matches!(run.state, RunLifecycle::WaitingHuman { .. }),
            "run '{}' is not waiting for human input",
            run_id
        );
        ensure!(
            resuming_device.supports_all(&run.required_capabilities),
            "resuming device '{}' missing required capabilities",
            resuming_device.device_id
        );

        run.epoch += 1;
        run.holder_device_id = Some(resuming_device.device_id.clone());
        run.state = RunLifecycle::Running;
        run.lease_expires_epoch_secs = now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
        run.plugin_scoped_state
            .insert("hitl.last_response".to_owned(), human_response);
        Ok(run.clone())
    }

    /// Proactively hands off a run to `target_device` after dynamically verifying required capabilities.
    pub fn handoff_run(
        &mut self,
        run_id: &str,
        target_device: &PairedDevice,
        expected_epoch: u64,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let Some(run) = self.runs.get_mut(run_id) else {
            bail!("run '{}' not found", run_id);
        };
        ensure!(
            run.state == RunLifecycle::Running,
            "run '{}' is not in running state",
            run_id
        );
        ensure!(
            run.epoch == expected_epoch,
            "409 Stale Epoch: expected {}, current is {}",
            expected_epoch,
            run.epoch
        );
        ensure!(
            !target_device.revoked,
            "target device '{}' is revoked",
            target_device.device_id
        );

        let missing: Vec<_> = run
            .required_capabilities
            .difference(&target_device.capabilities)
            .cloned()
            .collect();
        if !missing.is_empty() {
            bail!(
                "target device '{}' missing required capabilities: {:?}",
                target_device.device_id,
                missing
            );
        }

        run.epoch += 1;
        run.holder_device_id = Some(target_device.device_id.clone());
        run.lease_expires_epoch_secs = now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
        Ok(run.clone())
    }

    /// Reclaims a stalled run after its previous holder dropped offline and its 30s lease expired.
    pub fn takeover_expired_run(
        &mut self,
        run_id: &str,
        new_device: &PairedDevice,
        now_epoch_secs: u64,
    ) -> Result<PortableRun> {
        let Some(run) = self.runs.get_mut(run_id) else {
            bail!("run '{}' not found", run_id);
        };
        ensure!(
            run.state == RunLifecycle::Running,
            "run '{}' is not in running state",
            run_id
        );
        ensure!(
            now_epoch_secs >= run.lease_expires_epoch_secs,
            "previous lease on '{}' is still active until {}",
            run_id,
            run.lease_expires_epoch_secs
        );
        ensure!(
            new_device.supports_all(&run.required_capabilities),
            "takeover device '{}' does not satisfy required capabilities",
            new_device.device_id
        );

        run.epoch += 1;
        run.holder_device_id = Some(new_device.device_id.clone());
        run.lease_expires_epoch_secs = now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
        Ok(run.clone())
    }

    /// Automatic 3A Fault-Drift Lease Sweeper: finds all `Running` runs whose active device lease
    /// has expired (`now_epoch_secs >= lease_expires_epoch_secs`) or whose holder was revoked,
    /// increments `epoch += 1` to fence off zombie commits from the stalled worker, and drifts
    /// execution seamlessly onto an online capable device in `candidate_devices`!
    pub fn reclaim_expired_leases(
        &mut self,
        candidate_devices: &[PairedDevice],
        now_epoch_secs: u64,
    ) -> Vec<PortableRun> {
        let mut reclaimed = Vec::new();
        for run in self.runs.values_mut() {
            if run.state != RunLifecycle::Running {
                continue;
            }
            let holder_revoked = run.holder_device_id.as_ref().is_some_and(|hid| {
                candidate_devices
                    .iter()
                    .find(|d| &d.device_id == hid)
                    .is_some_and(|d| d.revoked)
            });
            if now_epoch_secs < run.lease_expires_epoch_secs && !holder_revoked {
                continue;
            }

            let prev_holder = run.holder_device_id.clone();
            // Prefer migrating to a different online capable device first; otherwise renew onto an online capable node.
            let best_target = candidate_devices
                .iter()
                .find(|d| {
                    !d.revoked
                        && Some(&d.device_id) != prev_holder.as_ref()
                        && d.supports_all(&run.required_capabilities)
                })
                .or_else(|| {
                    candidate_devices
                        .iter()
                        .find(|d| !d.revoked && d.supports_all(&run.required_capabilities))
                });

            if let Some(target) = best_target {
                run.epoch += 1;
                run.holder_device_id = Some(target.device_id.clone());
                run.lease_expires_epoch_secs =
                    now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
                run.plugin_scoped_state.insert(
                    "fault_drift.last_failover".to_owned(),
                    serde_json::json!({
                        "previous_holder": prev_holder,
                        "new_holder": target.device_id,
                        "new_epoch": run.epoch,
                        "ts_epoch_secs": now_epoch_secs,
                    }),
                );
                reclaimed.push(run.clone());
            }
        }
        reclaimed
    }

    /// Authoritative Harness `OutcomeGate` & `AcceptancePolicy` (including `Goal Mode` outer progression).
    ///
    /// Evaluates `candidate` against the configured `OutcomeVerifier`, and either:
    /// - Commits `Completed` on `Passed`,
    /// - Releases lease into `WaitingHuman` on `NeedsHuman`,
    /// - Advances into the next `Goal Mode` Ralph Loop round (or halts on stagnation / budget / disabled Goal Mode) on `Repairable`,
    /// - Marks `FailedUnrecoverable` on `Unrecoverable`.
    pub fn evaluate_turn_outcome(
        &mut self,
        run_id: &str,
        device_id: &str,
        epoch: u64,
        candidate: Option<DeliverableArtifact>,
        now_epoch_secs: u64,
    ) -> Result<(PortableRun, OutcomeVerdict)> {
        // Validate active lease first and snapshot run for read-only verifier evaluation.
        let verifier_id = {
            let run = self.require_active_lease_mut(run_id, device_id, epoch, now_epoch_secs)?;
            run.candidate_deliverable = candidate.clone();
            run.acceptance.verifier_id.clone()
        };
        let verifier_opt = if let Some(vid) = &verifier_id {
            let Some(v) = self.verifiers.get(vid) else {
                bail!("OutcomeVerifier '{}' is not registered in HarnessEngine", vid);
            };
            Some(Arc::clone(v))
        } else {
            None
        };

        let verdict = if let Some(verifier) = verifier_opt {
            let snap = self.runs.get(run_id).expect("run exists");
            verifier.evaluate(snap, candidate.as_ref())?
        } else {
            // Baseline chat / open exploration: if an artifact was provided, check SHA-256 integrity.
            if let Some(art) = &candidate {
                let computed = sha256_hex(art.content.as_bytes());
                ensure!(
                    computed.eq_ignore_ascii_case(&art.sha256),
                    "candidate artifact SHA-256 mismatch"
                );
            }
            OutcomeVerdict::Passed {
                evidence_summary: "baseline turn completion".into(),
            }
        };

        let run = self.require_active_lease_mut(run_id, device_id, epoch, now_epoch_secs)?;
        match &verdict {
            OutcomeVerdict::Passed { evidence_summary } => {
                run.verified_deliverable = candidate;
                run.outcome_evidence = Some(evidence_summary.clone());
                run.state = RunLifecycle::Completed;
                run.holder_device_id = None;
                run.lease_expires_epoch_secs = 0;
            }

            OutcomeVerdict::NeedsHuman { ticket } => {
                run.state = RunLifecycle::WaitingHuman {
                    ticket: ticket.clone(),
                };
                run.holder_device_id = None;
                run.lease_expires_epoch_secs = 0;
            }

            OutcomeVerdict::Unrecoverable { reason } => {
                run.state = RunLifecycle::FailedUnrecoverable {
                    reason: reason.clone(),
                };
                run.holder_device_id = None;
                run.lease_expires_epoch_secs = 0;
            }

            OutcomeVerdict::Repairable {
                failed_items,
                failure_signature,
                suggested_next_step,
            } => {
                if run.last_failure_signature.as_deref() == Some(failure_signature.as_str()) {
                    run.consecutive_same_failures += 1;
                } else {
                    run.last_failure_signature = Some(failure_signature.clone());
                    run.consecutive_same_failures = 1;
                }

                match &run.acceptance.goal_mode {
                    None => {
                        // Standard single-round acceptance policy: hand candidate & gaps back to user.
                        run.state = RunLifecycle::StoppedWithCandidate {
                            failed_items: failed_items.clone(),
                        };
                        run.holder_device_id = None;
                        run.lease_expires_epoch_secs = 0;
                    }
                    Some(goal) => {
                        if run.consecutive_same_failures >= goal.max_consecutive_same_failure {
                            run.state = RunLifecycle::GoalModeHalted {
                                reason: format!(
                                    "stagnation detected: identical failure '{}' repeated {} times",
                                    failure_signature, run.consecutive_same_failures
                                ),
                                failed_items: failed_items.clone(),
                            };
                            run.holder_device_id = None;
                            run.lease_expires_epoch_secs = 0;
                        } else if run.repair_rounds_used >= goal.max_repair_rounds
                            || run.remaining_steps_budget == 0
                        {
                            run.state = RunLifecycle::GoalModeHalted {
                                reason: "Goal Mode repair round or step budget exhausted".into(),
                                failed_items: failed_items.clone(),
                            };
                            run.holder_device_id = None;
                            run.lease_expires_epoch_secs = 0;
                        } else {
                            // Advance outer Ralph Loop into next autonomous repair round!
                            run.repair_rounds_used += 1;
                            run.current_round += 1;
                            run.ralph_brief = Some(RalphLoopBrief {
                                repair_round: run.repair_rounds_used,
                                failed_items: failed_items.clone(),
                                failure_signature: failure_signature.clone(),
                                suggested_next_step: suggested_next_step.clone(),
                            });
                            run.lease_expires_epoch_secs =
                                now_epoch_secs.saturating_add(DEFAULT_LEASE_TTL_SECS);
                        }
                    }
                }
            }
        }

        Ok((run.clone(), verdict))
    }

    fn require_active_lease_mut(
        &mut self,
        run_id: &str,
        device_id: &str,
        epoch: u64,
        now_epoch_secs: u64,
    ) -> Result<&mut PortableRun> {
        let Some(run) = self.runs.get_mut(run_id) else {
            bail!("run '{}' not found", run_id);
        };
        ensure!(
            run.state == RunLifecycle::Running,
            "run '{}' is not running (state={:?})",
            run_id,
            run.state
        );
        ensure!(
            run.epoch == epoch,
            "409 Stale Epoch: request epoch {} != active epoch {}",
            epoch,
            run.epoch
        );
        ensure!(
            run.holder_device_id.as_deref() == Some(device_id),
            "409 Lease Held By Another Device: '{:?}'",
            run.holder_device_id
        );
        ensure!(
            now_epoch_secs < run.lease_expires_epoch_secs,
            "409 Lease Expired at {}",
            run.lease_expires_epoch_secs
        );
        Ok(run)
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mocon_fabric::{DeviceRole, DeviceRoutes};
    use mocon_kernel::{HookPoint, Kernel};
    use mocon_protocol::{HardwareTelemetry, HookDecision};
    use mocon_sdk::mount_plugin;
    use serde_json::json;

    fn mock_device(id: &str, caps: &[&str]) -> PairedDevice {
        PairedDevice {
            device_id: id.to_owned(),
            cluster_id: "home-cluster".to_owned(),
            display_name: id.to_owned(),
            role: DeviceRole::HomelabServer,
            capabilities: caps.iter().map(|s| (*s).to_owned()).collect(),
            hardware: HardwareTelemetry::default(),
            routes: DeviceRoutes::default(),
            token_sha256_hex: String::new(),
            revoked: false,
            last_seen_epoch_secs: 1_000,
        }
    }

    #[test]
    fn outcome_gate_goal_mode_ralph_loop_stagnation_and_lease_detached_hitl() -> Result<()> {
        let mut engine = HarnessEngine::new();
        engine.register_verifier(Arc::new(DeterministicArtifactVerifier {
            id: "code-patch-gate".into(),
            require_non_empty_artifact: true,
            min_verified_citations: 1,
            required_substring: Some("diff --git".into()),
        }));

        let req_caps = BTreeSet::from(["git.snapshot".to_owned(), "sandbox.bwrap".to_owned()]);
        let policy = AcceptancePolicy {
            verifier_id: Some("code-patch-gate".into()),
            goal_mode: Some(GoalModePolicy {
                max_repair_rounds: 3,
                max_consecutive_same_failure: 2,
                local_compute_only_repairs: true,
            }),
        };

        // 1. Phone initiates task at epoch 1
        let run = engine.create_run("Fix payment bug", "dev-phone", req_caps, 8, policy, 1_000);
        assert_eq!(run.epoch, 1);

        // 2. Handoff to capable Homelab Server -> epoch 2; stale phone epoch 1 is fenced out
        let homelab = mock_device("dev-homelab", &["git.snapshot", "sandbox.bwrap"]);
        let run = engine.handoff_run(&run.run_id, &homelab, 1, 1_005)?;
        assert_eq!(run.epoch, 2);
        assert!(
            engine
                .commit_step(
                    &run.run_id,
                    "dev-phone",
                    1,
                    "stale",
                    "stale",
                    json!({}),
                    BTreeMap::new(),
                    1_006
                )
                .is_err()
        );

        // 3. Lease-Detached HITL: Homelab requests mobile photo verification -> releases lease!
        let paused = engine.suspend_for_human(
            &run.run_id,
            "dev-homelab",
            2,
            HitlTicket::DeviceCapture {
                target_device_id: "dev-phone".into(),
                capture_modality: "photo".into(),
                prompt: "Photograph acceptance card".into(),
            },
            1_010,
        )?;
        assert!(paused.holder_device_id.is_none());

        // 20 minutes later, Homelab resumes with human photo receipt under fresh epoch 3!
        let resumed = engine.resume_from_human(
            &run.run_id,
            &homelab,
            json!({"photo_sha256": "abc123"}),
            2_210,
        )?;
        assert_eq!(resumed.epoch, 3);
        assert_eq!(resumed.holder_device_id.as_deref(), Some("dev-homelab"));

        // 4. First turn submission misses citations -> OutcomeGate returns Repairable -> Goal Mode auto-advances round 2!
        let draft_v1 = DeliverableArtifact::new_text("fix.patch", "text/x-diff", "diff --git a/x b/x", 0);
        let (after_r1, v1) =
            engine.evaluate_turn_outcome(&run.run_id, "dev-homelab", 3, Some(draft_v1.clone()), 2_215)?;
        assert!(matches!(v1, OutcomeVerdict::Repairable { .. }));
        assert_eq!(after_r1.state, RunLifecycle::Running);
        assert_eq!(after_r1.current_round, 2);
        assert_eq!(after_r1.repair_rounds_used, 1);
        assert!(after_r1.ralph_brief.is_some());

        // 5. Submitting a fixed artifact with verified citations passes OutcomeGate -> Completed!
        let valid_v2 = DeliverableArtifact::new_text("fix.patch", "text/x-diff", "diff --git a/x b/x", 2);
        let (completed, v2) =
            engine.evaluate_turn_outcome(&run.run_id, "dev-homelab", 3, Some(valid_v2), 2_220)?;
        assert!(matches!(v2, OutcomeVerdict::Passed { .. }));
        assert_eq!(completed.state, RunLifecycle::Completed);
        assert!(completed.verified_deliverable.is_some());

        // 6. Verify Goal Mode Stagnation Breaker halts automatically on 2 identical failures in a row!
        let stag_run = engine.create_run(
            "Stagnating task",
            "dev-homelab",
            BTreeSet::new(),
            8,
            AcceptancePolicy {
                verifier_id: Some("code-patch-gate".into()),
                goal_mode: Some(GoalModePolicy::default()),
            },
            3_000,
        );
        let (s1, _) =
            engine.evaluate_turn_outcome(&stag_run.run_id, "dev-homelab", 1, Some(draft_v1.clone()), 3_005)?;
        assert_eq!(s1.state, RunLifecycle::Running);
        let (s2, _) =
            engine.evaluate_turn_outcome(&stag_run.run_id, "dev-homelab", 1, Some(draft_v1), 3_010)?;
        assert!(matches!(s2.state, RunLifecycle::GoalModeHalted { .. }));

        Ok(())
    }

    #[cfg(feature = "wasm")]
    #[test]
    fn wasm_text_tool_executes_inside_fuel_bounded_sandbox() -> Result<()> {
        let wasm = wat::parse_str(
            r#"(module
                (memory (export "memory") 1)
                (func (export "buffer") (result i32)
                    i32.const 64)
                (func (export "run") (param $len i32) (result i32)
                    (local $i i32)
                    (local $ch i32)
                    (block $done
                        (loop $loop
                            (br_if $done (i32.ge_u (local.get $i) (local.get $len)))
                            (local.set $ch (i32.load8_u (i32.add (i32.const 64) (local.get $i))))
                            (if (i32.and (i32.ge_u (local.get $ch) (i32.const 97))
                                         (i32.le_u (local.get $ch) (i32.const 122)))
                                (then
                                    (i32.store8
                                        (i32.add (i32.const 64) (local.get $i))
                                        (i32.sub (local.get $ch) (i32.const 32)))))
                            (local.set $i (i32.add (local.get $i) (i32.const 1)))
                            (br $loop)))
                    (local.get $len))
            )"#,
        )?;

        let receipt = execute_wasm_text_tool(&wasm, "mocon byoc!", WasmSandboxLimits::default())?;
        assert_eq!(receipt.output, "MOCON BYOC!");
        assert!(receipt.fuel_consumed > 0);
        Ok(())
    }

    #[test]
    fn mcp_single_string_bridge_and_dsh_hooks_bridge_work() -> Result<()> {
        let mcp_bridge = McpSingleStringBridge::wrap(
            "warehouse_search",
            "检索仓储验收台账",
            "query",
            json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer" },
                    "lang": { "type": "string" }
                }
            }),
        );
        let parsed = mcp_bridge.parse_natural_call("搜索验收期限，最多5条 lang=zh")?;
        assert_eq!(parsed["query"], "搜索验收期限");
        assert_eq!(parsed["limit"], 5);
        assert_eq!(parsed["lang"], "zh");

        let kernel = Kernel::new();
        let dsh_hooks = DshHookBridgePlugin::from_json_str(
            "safety",
            r#"[
                {
                    "id": "no-rm-rf",
                    "match_tool": "bash",
                    "deny_contains": "rm -rf /",
                    "message": "destructive root deletion blocked"
                },
                {
                    "id": "confirm-git-push",
                    "match_tool": "git",
                    "approval_contains": "--force",
                    "risk_level": "critical",
                    "message": "force push requires human approval"
                }
            ]"#,
        )?;
        mount_plugin(&kernel, &dsh_hooks)?;

        let d1 = kernel.dispatch_hook(
            HookPoint::AgentPreTool,
            json!({"tool": "bash", "arguments": {"cmd": "rm -rf /"}}),
        )?;
        assert!(matches!(d1, HookDecision::Deny { .. }));

        let d2 = kernel.dispatch_hook(
            HookPoint::AgentPreTool,
            json!({"tool": "git_push", "arguments": {"flags": "--force"}}),
        )?;
        assert!(matches!(d2, HookDecision::RequireApproval { .. }));

        Ok(())
    }
}
} // mod runtime_core

#[cfg(feature = "runtime")]
pub use runtime_core::*;
