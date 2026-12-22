//! Core Domain Workflows Migrated onto Zero-Privilege `mocon-sdk` + `mocon-harness` `OutcomeVerifier`s:
//!
//! 1. `QuoteComparisonWorkflowPlugin` — Deterministic BOM part-number union comparison &
//!    `QuoteBomCoverageVerifier` (`OutcomeGate` checking 100% part-number coverage across quotes).
//! 2. `CodePatchWorkflowPlugin` — Unified diff applier against frozen file snapshots &
//!    `CodePatchApplicableVerifier` (`OutcomeGate` verifying clean patch application before completion).
//! 3. `WebhookAutomationPlugin` — Token/HMAC-authenticated external event triggers (`POST /v1/webhooks/{id}`).

use anyhow::{Result, bail, ensure};
use mocon_harness::{DeliverableArtifact, OutcomeVerdict, OutcomeVerifier, PortableRun};
use mocon_kernel::{HookInterceptor, HookPoint, PluginManifest, PluginScope, PluginTier};
use mocon_protocol::HookDecision;
use mocon_sdk::MoconPlugin;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, RwLock},
};
use subtle::ConstantTimeEq;

/// Parsed row from a supplier quote table (`part_number`, `unit_price`, `moq`, `lead_time`, 1-based `line`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuoteItemRow {
    pub part_number: String,
    pub unit_price: String,
    pub moq: String,
    pub lead_time: String,
    pub source_line: usize,
}

/// Deterministic comparison result across Supplier A and Supplier B quotes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuoteComparisonReport {
    pub union_part_numbers: Vec<String>,
    pub markdown_table: String,
    pub citations_verified: usize,
}

/// Parses tab-, comma-, or pipe-delimited quote text (`料号/Part | 单价/Price | 起订量/MOQ | 交期/Lead`).
pub fn parse_quote_rows(raw: &str) -> Vec<QuoteItemRow> {
    let mut rows = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim().trim_matches('|').trim();
        if trimmed.is_empty() || trimmed.starts_with("---") {
            continue;
        }
        let cols: Vec<&str> = if trimmed.contains('\t') {
            trimmed.split('\t').map(str::trim).collect()
        } else if trimmed.contains('|') {
            trimmed.split('|').map(str::trim).collect()
        } else {
            trimmed.split(',').map(str::trim).collect()
        };
        if cols.len() < 2 {
            continue;
        }
        let pn = cols[0];
        let lower_pn = pn.to_ascii_lowercase();
        if lower_pn == "part"
            || lower_pn == "part_number"
            || lower_pn == "sku"
            || pn.contains("料号")
        {
            continue;
        }
        rows.push(QuoteItemRow {
            part_number: pn.to_owned(),
            unit_price: cols.get(1).copied().unwrap_or("待确认").to_owned(),
            moq: cols.get(2).copied().unwrap_or("待确认").to_owned(),
            lead_time: cols.get(3).copied().unwrap_or("待确认").to_owned(),
            source_line: idx + 1,
        });
    }
    rows
}

/// Deterministically compares two supplier quotes by part-number union with exact line provenance.
pub fn compare_two_quotes(quote_a: &str, quote_b: &str) -> QuoteComparisonReport {
    let rows_a: BTreeMap<String, QuoteItemRow> = parse_quote_rows(quote_a)
        .into_iter()
        .map(|r| (r.part_number.clone(), r))
        .collect();
    let rows_b: BTreeMap<String, QuoteItemRow> = parse_quote_rows(quote_b)
        .into_iter()
        .map(|r| (r.part_number.clone(), r))
        .collect();

    let union_pns: BTreeSet<String> = rows_a.keys().chain(rows_b.keys()).cloned().collect();
    let mut md = String::from(
        "| 料号 | 报价 A (单价 / MOQ / 交期 · 行号) | 报价 B (单价 / MOQ / 交期 · 行号) |\n| --- | --- | --- |\n",
    );
    let mut citations = 0usize;

    for pn in &union_pns {
        let cell_a = match rows_a.get(pn) {
            Some(r) => {
                citations += 1;
                format!(
                    "{} / {} / {} (A:L{})",
                    r.unit_price, r.moq, r.lead_time, r.source_line
                )
            }
            None => "未提供 (待确认)".to_owned(),
        };
        let cell_b = match rows_b.get(pn) {
            Some(r) => {
                citations += 1;
                format!(
                    "{} / {} / {} (B:L{})",
                    r.unit_price, r.moq, r.lead_time, r.source_line
                )
            }
            None => "未提供 (待确认)".to_owned(),
        };
        md.push_str(&format!("| {pn} | {cell_a} | {cell_b} |\n"));
    }

    QuoteComparisonReport {
        union_part_numbers: union_pns.into_iter().collect(),
        markdown_table: md,
        citations_verified: citations,
    }
}

/// `OutcomeGate` Verifier (`quote-bom-coverage`): inspects `run.plugin_scoped_state["expected_bom_parts"]`
/// and ensures every part number from the input quotes appears in the delivered comparison artifact!
pub struct QuoteBomCoverageVerifier;

impl OutcomeVerifier for QuoteBomCoverageVerifier {
    fn verifier_id(&self) -> &str {
        "quote-bom-coverage"
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let Some(artifact) = candidate else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing quote comparison table deliverable".into()],
                failure_signature: "quote-missing-artifact".into(),
                suggested_next_step: "Invoke compare_quotes_bom tool and output full table.".into(),
            });
        };

        let expected_parts: Vec<String> = run
            .plugin_scoped_state
            .get("expected_bom_parts")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let missing: Vec<String> = expected_parts
            .into_iter()
            .filter(|pn| !artifact.content.contains(pn.as_str()))
            .collect();

        if !missing.is_empty() {
            let sig = format!("missing-bom:{}", missing.join(","));
            return Ok(OutcomeVerdict::Repairable {
                failed_items: missing
                    .iter()
                    .map(|p| format!("missing part number '{p}' in comparison deliverable"))
                    .collect(),
                failure_signature: sig,
                suggested_next_step: format!(
                    "Include missing part numbers {:?} with exact quote line citations.",
                    missing
                ),
            });
        }

        if artifact.verified_citations_count == 0 {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["zero verified quote line citations".into()],
                failure_signature: "quote-zero-citations".into(),
                suggested_next_step: "Attach A:L<n> / B:L<n> line citations for quoted items.".into(),
            });
        }

        Ok(OutcomeVerdict::Passed {
            evidence_summary: format!(
                "100% BOM part coverage verified ({} line citations)",
                artifact.verified_citations_count
            ),
        })
    }
}

/// First-party Quote Comparison workflow plugin mounting onto `mocon-kernel`.
#[derive(Clone, Default)]
pub struct QuoteComparisonWorkflowPlugin;

impl MoconPlugin for QuoteComparisonWorkflowPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-quote-compare".to_owned(),
            title: "BOM Quote Comparison & Coverage Gate".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.quote.compare", 1, BTreeMap::new())?;
        scope.register_tool(
            "compare_quotes_bom",
            "Deterministically compare two supplier quotes separated by '===QUOTE_B===' with line citations",
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        Ok(())
    }
}

/// Applies a candidate search-and-replace or unified `-` / `+` hunk patch onto an isolated snapshot
/// without mutating the user's live working tree until approved.
pub fn verify_and_apply_isolated_patch(base_source: &str, patch_diff: &str) -> Result<String> {
    ensure!(
        patch_diff.contains("@@") || (patch_diff.contains("---") && patch_diff.contains("+++")),
        "invalid unified diff: missing diff header or '@@' hunk marker"
    );

    let mut hunks: Vec<(Vec<String>, Vec<String>, bool)> = Vec::new();
    let mut cur_old = Vec::new();
    let mut cur_new = Vec::new();
    let mut cur_modified = false;
    let mut in_hunk = false;

    for line in patch_diff.lines() {
        if line.starts_with("@@") {
            if in_hunk && (!cur_old.is_empty() || !cur_new.is_empty()) {
                hunks.push((
                    std::mem::take(&mut cur_old),
                    std::mem::take(&mut cur_new),
                    cur_modified,
                ));
            }
            cur_modified = false;
            in_hunk = true;
            continue;
        }
        if !in_hunk || line.starts_with("---") || line.starts_with("+++") || line.starts_with('\\')
        {
            continue;
        }
        if let Some(rem) = line.strip_prefix('-') {
            cur_old.push(rem.to_owned());
            cur_modified = true;
        } else if let Some(add) = line.strip_prefix('+') {
            cur_new.push(add.to_owned());
            cur_modified = true;
        } else if let Some(ctx) = line.strip_prefix(' ') {
            cur_old.push(ctx.to_owned());
            cur_new.push(ctx.to_owned());
        }
    }
    if in_hunk && (!cur_old.is_empty() || !cur_new.is_empty()) {
        hunks.push((cur_old, cur_new, cur_modified));
    }

    ensure!(
        hunks.iter().any(|(_, _, m)| *m),
        "unified diff contains zero modified lines"
    );

    let mut working = base_source.replace("\r\n", "\n");
    for (old_lines, new_lines, modified) in hunks {
        if !modified {
            continue;
        }
        let target_block = old_lines.join("\n");
        let replacement_block = new_lines.join("\n");
        if !target_block.is_empty() {
            ensure!(
                working.contains(&target_block),
                "patch hunk target lines do not match base snapshot"
            );
            working = working.replacen(&target_block, &replacement_block, 1);
        } else if working.is_empty() {
            working = replacement_block;
        } else {
            working = format!("{working}\n{replacement_block}");
        }
    }
    Ok(working)
}

/// Deterministic receipt emitted by an isolated scratch patch + sandboxed test execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsolatedPatchTestReceipt {
    pub target_rel_path: String,
    pub base_sha256: String,
    pub patched_sha256: String,
    pub patched_preview: String,
    pub test_command_executed: bool,
    pub exit_code: i32,
    pub stdout_excerpt: String,
    pub stderr_excerpt: String,
    pub passed: bool,
}

/// Applies `patch_diff` to `base_source` inside an ephemeral scratch directory under `scratch_root`,
/// optionally runs a scrubbed-environment sandboxed test command (`test_program` + `test_args`) with
/// a strict wall-clock `timeout`, and cleans up the scratch directory before returning the receipt.
pub fn execute_isolated_patch_and_test(
    scratch_root: &std::path::Path,
    target_rel_path: &str,
    base_source: &str,
    patch_diff: &str,
    test_program: Option<&str>,
    test_args: &[String],
    timeout: std::time::Duration,
) -> Result<IsolatedPatchTestReceipt> {
    use std::io::Read as _;
    use std::process::{Command, Stdio};

    let clean_rel = target_rel_path.trim().trim_start_matches(['/', '\\']);
    ensure!(
        !clean_rel.is_empty()
            && !clean_rel.contains("..")
            && !std::path::Path::new(clean_rel).is_absolute(),
        "unsafe target_rel_path '{target_rel_path}'"
    );

    let patched = verify_and_apply_isolated_patch(base_source, patch_diff)?;
    let base_sha256 = sha256_hex(base_source.as_bytes());
    let patched_sha256 = sha256_hex(patched.as_bytes());

    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let workdir = scratch_root.join(format!("patch-sbx-{}-{nonce}", &patched_sha256[..10]));
    std::fs::create_dir_all(&workdir)?;

    let run_res = (|| -> Result<(bool, i32, String, String)> {
        let target_file = workdir.join(clean_rel);
        if let Some(parent) = target_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&target_file, patched.as_bytes())?;

        let Some(prog) = test_program.map(str::trim).filter(|s| !s.is_empty()) else {
            return Ok((false, 0, String::new(), String::new()));
        };

        let mut cmd = Command::new(prog);
        cmd.args(test_args)
            .current_dir(&workdir)
            .env_clear()
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        for key in ["PATH", "SystemRoot", "PATHEXT", "HOME", "TEMP", "TMP"] {
            if let Ok(val) = std::env::var(key) {
                cmd.env(key, val);
            }
        }

        let mut child = cmd.spawn()?;
        let mut out_handle = child.stdout.take();
        let mut err_handle = child.stderr.take();
        let out_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut h) = out_handle {
                let _ = h.take(8192).read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        });
        let err_thread = std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(ref mut h) = err_handle {
                let _ = h.take(8192).read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        });

        let started = std::time::Instant::now();
        let exit_code = loop {
            if let Some(status) = child.try_wait()? {
                break status.code().unwrap_or(-1);
            }
            if started.elapsed() >= timeout {
                let _ = child.kill();
                let _ = child.wait();
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Ok((
                    true,
                    124,
                    String::new(),
                    format!("sandboxed test timed out after {}ms", timeout.as_millis()),
                ));
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        };

        let stdout_str = out_thread.join().unwrap_or_default();
        let stderr_str = err_thread.join().unwrap_or_default();
        Ok((true, exit_code, stdout_str, stderr_str))
    })();

    let _ = std::fs::remove_dir_all(&workdir);
    let (executed, exit_code, stdout_excerpt, stderr_excerpt) = run_res?;

    Ok(IsolatedPatchTestReceipt {
        target_rel_path: clean_rel.to_owned(),
        base_sha256,
        patched_sha256,
        patched_preview: patched,
        test_command_executed: executed,
        exit_code,
        stdout_excerpt,
        stderr_excerpt,
        passed: exit_code == 0,
    })
}

/// `OutcomeGate` Verifier (`code-patch-applicable`): checks that a candidate Git diff cleanly applies
/// to `run.plugin_scoped_state["base_file_snapshot"]` AND (when `require_sandbox_test_pass` or
/// `sandbox_test_receipt` is set) that the isolated sandbox test exited with code `0`.
pub struct CodePatchApplicableVerifier;

impl OutcomeVerifier for CodePatchApplicableVerifier {
    fn verifier_id(&self) -> &str {
        "code-patch-applicable"
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let Some(artifact) = candidate else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing unified diff deliverable".into()],
                failure_signature: "patch-missing".into(),
                suggested_next_step: "Submit unified Git diff containing --- / +++ / @@ hunks."
                    .into(),
            });
        };

        let base_snapshot = run
            .plugin_scoped_state
            .get("base_file_snapshot")
            .and_then(Value::as_str)
            .unwrap_or("");

        let patched = match verify_and_apply_isolated_patch(base_snapshot, &artifact.content) {
            Ok(p) => p,
            Err(err) => {
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: vec![err.to_string()],
                    failure_signature: format!("patch-apply-failed:{err}"),
                    suggested_next_step:
                        "Re-read exact base snapshot lines and emit matching '-' / '+' hunk."
                            .into(),
                });
            }
        };
        let patched_sha256 = sha256_hex(patched.as_bytes());

        let require_test = run
            .plugin_scoped_state
            .get("require_sandbox_test_pass")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let receipt_opt = run.plugin_scoped_state.get("sandbox_test_receipt");

        if require_test && receipt_opt.is_none() {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing isolated sandbox test execution receipt".into()],
                failure_signature: "patch-missing-sandbox-test".into(),
                suggested_next_step:
                    "Execute isolated patch sandbox test (`workflows.verify_patch_and_test`) before finishing turn."
                        .into(),
            });
        }

        if let Some(rec) = receipt_opt {
            let exit_code = rec.get("exit_code").and_then(Value::as_i64).unwrap_or(-1);
            let rec_sha = rec
                .get("patched_sha256")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !rec_sha.is_empty() && !rec_sha.eq_ignore_ascii_case(&patched_sha256) {
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: vec![
                        "sandbox test receipt SHA-256 does not match latest diff candidate".into(),
                    ],
                    failure_signature: "patch-stale-test-receipt".into(),
                    suggested_next_step:
                        "Re-run isolated sandbox test against the updated unified diff.".into(),
                });
            }
            if exit_code != 0 {
                let stderr = rec
                    .get("stderr_excerpt")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                return Ok(OutcomeVerdict::Repairable {
                    failed_items: vec![format!(
                        "isolated sandbox test failed with exit_code={exit_code}: {stderr}"
                    )],
                    failure_signature: format!("patch-test-exit-{exit_code}"),
                    suggested_next_step:
                        "Inspect sandbox test failure output, fix patch logic, and re-verify.".into(),
                });
            }
        }

        Ok(OutcomeVerdict::Passed {
            evidence_summary: format!(
                "cleanly applied in isolated sandbox (patched_sha256={}, test_verified={})",
                &patched_sha256[..12],
                receipt_opt.is_some()
            ),
        })
    }
}

/// First-party Isolated Code Patch workflow plugin mounting onto `mocon-kernel`.
#[derive(Clone, Default)]
pub struct CodePatchWorkflowPlugin;

impl MoconPlugin for CodePatchWorkflowPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-code-patch".to_owned(),
            title: "Isolated Git Patch & Sandbox Verifier".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::from(["sandbox:isolated-copy".to_owned()]),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.code.patch", 1, BTreeMap::new())?;
        scope.register_tool(
            "verify_code_patch",
            "Verify whether a unified diff applies cleanly to an isolated source snapshot",
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        Ok(())
    }
}

/// Registered incoming automation webhook trigger (`POST /v1/webhooks/{hook_id}`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebhookEndpointConfig {
    pub hook_id: String,
    pub title: String,
    pub secret_sha256_hex: String,
    pub target_prompt_template: String,
    pub nas_query: Option<String>,
    pub goal_mode: bool,
}

/// Thread-safe automation & incoming webhook trigger registry plugin.
#[derive(Clone, Default)]
pub struct WebhookAutomationPlugin {
    hooks: Arc<RwLock<BTreeMap<String, WebhookEndpointConfig>>>,
}

impl WebhookAutomationPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_webhook(
        &self,
        hook_id: impl Into<String>,
        title: impl Into<String>,
        raw_secret: &str,
        target_prompt_template: impl Into<String>,
        nas_query: Option<String>,
        goal_mode: bool,
    ) -> Result<WebhookEndpointConfig> {
        let hook_id = hook_id.into();
        ensure!(!hook_id.trim().is_empty(), "hook_id cannot be empty");
        ensure!(
            raw_secret.len() >= 8,
            "webhook secret must be at least 8 characters"
        );
        let cfg = WebhookEndpointConfig {
            hook_id: hook_id.clone(),
            title: title.into(),
            secret_sha256_hex: sha256_hex(raw_secret.as_bytes()),
            target_prompt_template: target_prompt_template.into(),
            nas_query,
            goal_mode,
        };
        let mut guard = self
            .hooks
            .write()
            .map_err(|_| anyhow::anyhow!("webhook registry lock poisoned"))?;
        guard.insert(hook_id, cfg.clone());
        Ok(cfg)
    }

    pub fn verify_and_resolve(&self, hook_id: &str, provided_secret: &str) -> Result<WebhookEndpointConfig> {
        let guard = self
            .hooks
            .read()
            .map_err(|_| anyhow::anyhow!("webhook registry lock poisoned"))?;
        let Some(cfg) = guard.get(hook_id) else {
            bail!("webhook '{hook_id}' not found");
        };
        let candidate_hash = sha256_hex(provided_secret.trim().as_bytes());
        if !bool::from(
            cfg.secret_sha256_hex
                .as_bytes()
                .ct_eq(candidate_hash.as_bytes()),
        ) {
            bail!("invalid webhook bearer secret");
        }
        Ok(cfg.clone())
    }

    pub fn upsert_config(&self, cfg: WebhookEndpointConfig) -> Result<()> {
        let mut guard = self
            .hooks
            .write()
            .map_err(|_| anyhow::anyhow!("webhook registry lock poisoned"))?;
        guard.insert(cfg.hook_id.clone(), cfg);
        Ok(())
    }

    pub fn list_webhooks(&self) -> Vec<WebhookEndpointConfig> {
        self.hooks
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }
}

impl MoconPlugin for WebhookAutomationPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-webhook-automation".to_owned(),
            title: "Incoming Webhook & Scheduled Automation Triggers".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::from(["net:ingress:webhook".to_owned()]),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.automation.webhook", 1, BTreeMap::new())?;
        Ok(())
    }
}

/// VALEN lightweight linear classifier head (`tool-route.json` compatible) scoring
/// `(prompt, prev_turn)` unigram and CJK/word bigram features with numerically-stable softmax.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValenClassifierHead {
    pub model_id: String,
    pub labels: Vec<String>,
    pub biases: Vec<f32>,
    /// Maps normalized feature token -> per-label weight vector (`len == labels.len()`).
    pub feature_weights: BTreeMap<String, Vec<f32>>,
    pub confidence_threshold: f32,
}

/// Softmax prediction output produced by [`ValenClassifierHead::classify`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValenPrediction {
    pub label: String,
    pub confidence: f32,
    pub probabilities: BTreeMap<String, f32>,
    pub matched_features: Vec<String>,
}

impl Default for ValenClassifierHead {
    fn default() -> Self {
        Self::calibrated_default()
    }
}

impl ValenClassifierHead {
    /// Default pre-calibrated multilingual (`EN` + `ZH`) VALEN linear head covering Mocon's core intents.
    pub fn calibrated_default() -> Self {
        // Label order:
        // 0: quote-comparison
        // 1: code-patch
        // 2: private-nas-rag
        // 3: frontier-reasoning
        // 4: general-chat
        let labels = vec![
            "quote-comparison".to_owned(),
            "code-patch".to_owned(),
            "private-nas-rag".to_owned(),
            "frontier-reasoning".to_owned(),
            "general-chat".to_owned(),
        ];
        let biases = vec![-0.35, -0.35, -0.35, -0.45, 0.25];
        let mut w: BTreeMap<String, Vec<f32>> = BTreeMap::new();
        let mut add = |feat: &str, scores: [f32; 5]| {
            w.insert(feat.to_owned(), scores.to_vec());
        };

        // 0: Quote / BOM / supplier procurement features
        for tok in [
            "bom", "moq", "sku", "quote", "quotes", "supplier", "vendor", "leadtime", "pricing",
            "报价", "供应商", "料号", "单价", "起订", "交期", "询价", "比价",
        ] {
            add(tok, [1.85, -0.3, -0.1, -0.2, -0.5]);
        }

        // 1: Code patch / diff / hotfix features
        for tok in [
            "patch", "diff", "hunk", "refactor", "bugfix", "hotfix", "compile", "rust",
            "补丁", "修复", "重构", "代码", "编译",
        ] {
            add(tok, [-0.3, 1.85, -0.2, 0.1, -0.5]);
        }

        // 2: Private Homelab / NAS / ZIM / vault RAG features
        for tok in [
            "nas", "zfs", "raid", "raid6", "smart", "zim", "kiwix", "homelab", "vault", "internal",
            "confidential", "内网", "阵列", "硬盘", "归档", "机密", "离线", "家庭库", "知识库",
        ] {
            add(tok, [-0.2, -0.2, 1.9, -0.4, -0.5]);
        }

        // 3: Deep architecture / formal proof / frontier synthesis features
        for tok in [
            "theorem", "proof", "formal", "architecture", "tradeoff", "frontier", "deep",
            "定理", "证明", "推演", "深度推理", "架构权衡",
        ] {
            add(tok, [-0.2, 0.1, -0.3, 1.95, -0.4]);
        }

        // Contextual follow-up amplification (`prev:` features from previous turn)
        add("prev:supplier", [1.1, 0.0, 0.0, 0.0, -0.2]);
        add("prev:报价", [1.1, 0.0, 0.0, 0.0, -0.2]);
        add("prev:patch", [0.0, 1.1, 0.0, 0.0, -0.2]);
        add("prev:nas", [0.0, 0.0, 1.1, 0.0, -0.2]);

        Self {
            model_id: "valen-mocon-v1".to_owned(),
            labels,
            biases,
            feature_weights: w,
            confidence_threshold: 0.58,
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(!self.labels.is_empty(), "VALEN head labels cannot be empty");
        ensure!(
            self.biases.len() == self.labels.len(),
            "VALEN head biases len ({}) != labels len ({})",
            self.biases.len(),
            self.labels.len()
        );
        for (feat, vec) in &self.feature_weights {
            ensure!(
                vec.len() == self.labels.len(),
                "VALEN feature '{}' weight len ({}) != labels len ({})",
                feat,
                vec.len(),
                self.labels.len()
            );
        }
        Ok(())
    }

    pub fn extract_features(prompt: &str, prev_turn: Option<&str>) -> BTreeSet<String> {
        let mut feats = tokenize_valen_features(prompt, "");
        if let Some(prev) = prev_turn
            && !prev.trim().is_empty()
        {
            for pf in tokenize_valen_features(prev, "prev:") {
                feats.insert(pf);
            }
        }
        feats
    }

    /// Evaluates linear logits + softmax over extracted prompt & previous-turn features.
    pub fn classify(&self, prompt: &str, prev_turn: Option<&str>) -> ValenPrediction {
        let n = self.labels.len();
        if n == 0 {
            return ValenPrediction {
                label: "general-chat".to_owned(),
                confidence: 1.0,
                probabilities: BTreeMap::new(),
                matched_features: Vec::new(),
            };
        }
        let mut logits: Vec<f32> = if self.biases.len() == n {
            self.biases.clone()
        } else {
            vec![0.0; n]
        };
        let feats = Self::extract_features(prompt, prev_turn);
        let mut matched = Vec::new();
        for f in feats {
            if let Some(w) = self.feature_weights.get(&f)
                && w.len() == n
            {
                for (idx, &delta) in w.iter().enumerate() {
                    logits[idx] += delta;
                }
                matched.push(f);
            }
        }

        let max_logit = logits
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        let exps: Vec<f32> = logits.iter().map(|&z| (z - max_logit).exp()).collect();
        let sum_exp: f32 = exps.iter().sum::<f32>().max(1e-9);

        let mut probs = BTreeMap::new();
        let mut best_idx = 0usize;
        let mut best_p = -1.0f32;
        for (idx, label) in self.labels.iter().enumerate() {
            let p = exps[idx] / sum_exp;
            probs.insert(label.clone(), p);
            if p > best_p {
                best_p = p;
                best_idx = idx;
            }
        }

        ValenPrediction {
            label: self.labels[best_idx].clone(),
            confidence: best_p,
            probabilities: probs,
            matched_features: matched,
        }
    }
}

fn tokenize_valen_features(text: &str, prefix: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for token in text
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|s| !s.is_empty())
    {
        let lower = token.to_lowercase();
        out.insert(format!("{prefix}{lower}"));
        let chars: Vec<char> = lower.chars().collect();
        if chars.iter().any(|c| !c.is_ascii()) {
            for win in chars.windows(2) {
                let bg: String = win.iter().collect();
                out.insert(format!("{prefix}{bg}"));
            }
            for win in chars.windows(3) {
                let tg: String = win.iter().collect();
                out.insert(format!("{prefix}{tg}"));
            }
        }
    }
    out
}

/// 3-Way Hybrid Intent Router (`HookPoint::AgentIntentResolve`):
/// 1. Deterministic Slash Commands (`/quote`, `/patch`, `/strict`, `/nas`, `/frontier`)
/// 2. High-precision deterministic keyword triggers
/// 3. VALEN Linear Classifier Head (`ValenClassifierHead` softmax confidence gate)
#[derive(Clone, Default)]
pub struct IntentRouterPlugin {
    valen_head: Arc<RwLock<ValenClassifierHead>>,
}

impl IntentRouterPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_valen_head(&self, head: ValenClassifierHead) -> Result<()> {
        head.validate()?;
        let mut guard = self
            .valen_head
            .write()
            .map_err(|_| anyhow::anyhow!("VALEN head lock poisoned"))?;
        *guard = head;
        Ok(())
    }

    pub fn valen_head(&self) -> ValenClassifierHead {
        self.valen_head
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn classify_valen(&self, prompt: &str, prev_turn: Option<&str>) -> ValenPrediction {
        self.valen_head
            .read()
            .map(|g| g.classify(prompt, prev_turn))
            .unwrap_or_else(|_| ValenClassifierHead::default().classify(prompt, prev_turn))
    }
}

struct IntentResolveInterceptor {
    valen_head: Arc<RwLock<ValenClassifierHead>>,
}

fn apply_intent_effects(next: &mut serde_json::Map<String, Value>, intent: &str) -> bool {
    match intent {
        "quote-comparison" => {
            next.entry("verifier_id".to_owned())
                .or_insert_with(|| Value::String("quote-bom-coverage".to_owned()));
            next.insert("enable_tools".to_owned(), Value::Bool(true));
            next.insert(
                "resolved_intent".to_owned(),
                Value::String("quote-comparison".to_owned()),
            );
            true
        }
        "code-patch" => {
            next.entry("verifier_id".to_owned())
                .or_insert_with(|| Value::String("code-patch-applicable".to_owned()));
            next.insert("enable_tools".to_owned(), Value::Bool(true));
            next.insert(
                "resolved_intent".to_owned(),
                Value::String("code-patch".to_owned()),
            );
            true
        }
        "private-nas-rag" => {
            next.insert("privacy_strict".to_owned(), Value::Bool(true));
            next.entry("verifier_id".to_owned())
                .or_insert_with(|| Value::String("strict-cited-artifact".to_owned()));
            next.insert(
                "resolved_intent".to_owned(),
                Value::String("private-nas-rag".to_owned()),
            );
            true
        }
        "frontier-reasoning" => {
            next.insert(
                "profile_override".to_owned(),
                Value::String("max-frontier".to_owned()),
            );
            next.insert(
                "resolved_intent".to_owned(),
                Value::String("frontier-reasoning".to_owned()),
            );
            true
        }
        "drj-research" => {
            next.entry("verifier_id".to_owned())
                .or_insert_with(|| Value::String("drj-verifiable-research".to_owned()));
            next.insert("enable_tools".to_owned(), Value::Bool(true));
            next.insert(
                "resolved_intent".to_owned(),
                Value::String("drj-research".to_owned()),
            );
            true
        }
        _ => false,
    }
}

impl HookInterceptor for IntentResolveInterceptor {
    fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let Some(obj) = payload.as_object() else {
            return Ok(HookDecision::Continue);
        };
        let prompt = obj
            .get("prompt")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim();
        let prev_turn = obj.get("prev_turn").and_then(Value::as_str);
        let lower = prompt.to_ascii_lowercase();

        let mut next = obj.clone();
        let mut modified = false;

        if lower.starts_with("/quote")
            || prompt.contains("报价对比")
            || prompt.contains("BOM对比")
        {
            modified = apply_intent_effects(&mut next, "quote-comparison");
            next.insert(
                "intent_source".to_owned(),
                Value::String("deterministic-rule".to_owned()),
            );
        } else if lower.starts_with("/patch")
            || prompt.contains("补丁校验")
            || lower.contains("unified diff")
        {
            modified = apply_intent_effects(&mut next, "code-patch");
            next.insert(
                "intent_source".to_owned(),
                Value::String("deterministic-rule".to_owned()),
            );
        } else if lower.starts_with("/strict")
            || lower.starts_with("/nas")
            || prompt.contains("私有知识库")
        {
            modified = apply_intent_effects(&mut next, "private-nas-rag");
            next.insert(
                "intent_source".to_owned(),
                Value::String("deterministic-rule".to_owned()),
            );
        } else if lower.starts_with("/frontier") {
            modified = apply_intent_effects(&mut next, "frontier-reasoning");
            next.insert(
                "intent_source".to_owned(),
                Value::String("deterministic-rule".to_owned()),
            );
        } else if lower.starts_with("/research")
            || lower.starts_with("/drj")
            || prompt.contains("深度调研")
            || prompt.contains("多源取证")
        {
            modified = apply_intent_effects(&mut next, "drj-research");
            next.insert(
                "intent_source".to_owned(),
                Value::String("deterministic-rule".to_owned()),
            );
        } else if !prompt.is_empty()
            && let Ok(head) = self.valen_head.read()
        {
            let pred = head.classify(prompt, prev_turn);
            if pred.label != "general-chat" && pred.confidence >= head.confidence_threshold {
                modified = apply_intent_effects(&mut next, &pred.label);
                if modified {
                    next.insert(
                        "intent_source".to_owned(),
                        Value::String("valen-linear-head".to_owned()),
                    );
                    next.insert("valen_confidence".to_owned(), json!(pred.confidence));
                    next.insert(
                        "valen_matched_features".to_owned(),
                        json!(pred.matched_features),
                    );
                }
            }
        }

        if modified {
            Ok(HookDecision::Modify {
                payload: Value::Object(next),
            })
        } else {
            Ok(HookDecision::Continue)
        }
    }
}

impl MoconPlugin for IntentRouterPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-intent-router".to_owned(),
            title: "3-Way Slash-Command, Deterministic & VALEN Intent Router".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.intent.router", 1, BTreeMap::new())?;
        scope.register_hook(
            HookPoint::AgentIntentResolve,
            100,
            Arc::new(IntentResolveInterceptor {
                valen_head: self.valen_head.clone(),
            }),
        );
        Ok(())
    }
}

/// Persisted 7x24 recurring automation job configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledJobConfig {
    pub job_id: String,
    pub title: String,
    pub interval_secs: u64,
    pub prompt: String,
    pub nas_query: Option<String>,
    pub verifier_id: Option<String>,
    pub goal_mode: bool,
    pub enabled: bool,
    pub last_run_epoch_secs: Option<u64>,
    pub next_run_epoch_secs: u64,
    pub last_run_id: Option<String>,
}

/// Thread-safe recurring automation scheduler plugin mounting onto `mocon-kernel`.
#[derive(Clone, Default)]
pub struct ScheduledAutomationPlugin {
    jobs: Arc<RwLock<BTreeMap<String, ScheduledJobConfig>>>,
}

impl ScheduledAutomationPlugin {
    pub fn new() -> Self {
        Self::default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_job(
        &self,
        job_id: impl Into<String>,
        title: impl Into<String>,
        interval_secs: u64,
        prompt: impl Into<String>,
        nas_query: Option<String>,
        verifier_id: Option<String>,
        goal_mode: bool,
        run_immediately: bool,
        now_epoch_secs: u64,
    ) -> Result<ScheduledJobConfig> {
        let job_id = job_id.into();
        ensure!(!job_id.trim().is_empty(), "job_id cannot be empty");
        let clamped_interval = interval_secs.max(5);
        let cfg = ScheduledJobConfig {
            job_id: job_id.clone(),
            title: title.into(),
            interval_secs: clamped_interval,
            prompt: prompt.into(),
            nas_query,
            verifier_id,
            goal_mode,
            enabled: true,
            last_run_epoch_secs: None,
            next_run_epoch_secs: if run_immediately {
                now_epoch_secs
            } else {
                now_epoch_secs.saturating_add(clamped_interval)
            },
            last_run_id: None,
        };
        let mut guard = self
            .jobs
            .write()
            .map_err(|_| anyhow::anyhow!("scheduler lock poisoned"))?;
        guard.insert(job_id, cfg.clone());
        Ok(cfg)
    }

    pub fn restore_job(&self, cfg: ScheduledJobConfig) -> Result<()> {
        let mut guard = self
            .jobs
            .write()
            .map_err(|_| anyhow::anyhow!("scheduler lock poisoned"))?;
        guard.insert(cfg.job_id.clone(), cfg);
        Ok(())
    }

    pub fn list_jobs(&self) -> Vec<ScheduledJobConfig> {
        self.jobs
            .read()
            .map(|g| g.values().cloned().collect())
            .unwrap_or_default()
    }

    /// Atomically claims all enabled jobs whose `next_run_epoch_secs <= now_epoch_secs`,
    /// advancing their `next_run_epoch_secs` so concurrent ticks never double-dispatch.
    pub fn claim_due_jobs(&self, now_epoch_secs: u64) -> Result<Vec<ScheduledJobConfig>> {
        let mut guard = self
            .jobs
            .write()
            .map_err(|_| anyhow::anyhow!("scheduler lock poisoned"))?;
        let mut due = Vec::new();
        for job in guard.values_mut() {
            if job.enabled && job.next_run_epoch_secs <= now_epoch_secs {
                job.last_run_epoch_secs = Some(now_epoch_secs);
                job.next_run_epoch_secs = now_epoch_secs.saturating_add(job.interval_secs);
                due.push(job.clone());
            }
        }
        Ok(due)
    }

    pub fn record_job_run(&self, job_id: &str, run_id: String) -> Result<Option<ScheduledJobConfig>> {
        let mut guard = self
            .jobs
            .write()
            .map_err(|_| anyhow::anyhow!("scheduler lock poisoned"))?;
        if let Some(job) = guard.get_mut(job_id) {
            job.last_run_id = Some(run_id);
            return Ok(Some(job.clone()));
        }
        Ok(None)
    }
}

impl MoconPlugin for ScheduledAutomationPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-scheduled-automation".to_owned(),
            title: "7x24 Unattended Scheduled Automation Runner".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.automation.scheduler", 1, BTreeMap::new())?;
        Ok(())
    }
}

/// Line-locked SHA-256 citation digest generated by [`digest_drj_sources`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrjSourceEvidence {
    pub source_id: String,
    pub source_url_or_title: String,
    pub sha256_prefix: String,
    pub line_start: usize,
    pub line_end: usize,
    pub excerpt: String,
}

/// Structured multi-source research evidence bundle for DRJ (`Deep Research Journal` / Web Query).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrjEvidenceDigest {
    pub query: String,
    pub sources: Vec<DrjSourceEvidence>,
    pub expected_sha256_anchors: Vec<String>,
    pub markdown_digest: String,
}

/// Locks multi-source web/document snippets (separated by `===SOURCE===`) into SHA-256 line-addressed
/// DRJ citation anchors (`[drj://source-N Lstart-Lend sha256:<12hex>]`).
pub fn digest_drj_sources(query: &str, raw_sources: &str) -> DrjEvidenceDigest {
    let q_terms: Vec<String> = query
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();

    let mut sources = Vec::new();
    let mut anchors = Vec::new();
    let mut md_blocks = Vec::new();

    for (idx, chunk) in raw_sources
        .split("===SOURCE===")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        let source_id = format!("source-{}", idx + 1);
        let full_sha = sha256_hex(chunk.as_bytes());
        let sha_prefix = full_sha[..12].to_owned();
        let all_lines: Vec<&str> = chunk.lines().collect();
        let title_or_url = all_lines
            .first()
            .copied()
            .unwrap_or(&source_id)
            .trim_start_matches("URL:")
            .trim_start_matches("TITLE:")
            .trim()
            .to_owned();

        let mut best_line_idx = 0usize;
        let mut best_score = 0usize;
        for (l_idx, line) in all_lines.iter().enumerate() {
            let lower = line.to_lowercase();
            let hits = q_terms.iter().filter(|t| lower.contains(t.as_str())).count();
            if hits > best_score {
                best_score = hits;
                best_line_idx = l_idx;
            }
        }
        let start = best_line_idx.saturating_sub(1);
        let end = (best_line_idx + 1).min(all_lines.len().saturating_sub(1));
        let excerpt = if all_lines.is_empty() {
            String::new()
        } else {
            all_lines[start..=end].join("\n")
        };
        let line_start = start + 1;
        let line_end = end + 1;

        let anchor = format!("sha256:{sha_prefix}");
        anchors.push(anchor.clone());
        md_blocks.push(format!(
            "### {} ({})\n`[drj://{} L{}-L{} {}]`\n> {}",
            source_id,
            title_or_url,
            source_id,
            line_start,
            line_end,
            anchor,
            excerpt.replace('\n', "\n> ")
        ));
        sources.push(DrjSourceEvidence {
            source_id,
            source_url_or_title: title_or_url,
            sha256_prefix: sha_prefix,
            line_start,
            line_end,
            excerpt,
        });
    }

    DrjEvidenceDigest {
        query: query.to_owned(),
        sources,
        expected_sha256_anchors: anchors,
        markdown_digest: md_blocks.join("\n\n"),
    }
}

/// `OutcomeGate` Verifier (`drj-verifiable-research`): ensures every multi-source research deliverable
/// cites verified `sha256:<12hex>` DRJ anchors (and covers all `expected_drj_anchors` in scoped state if set).
pub struct DrjEvidenceCitationVerifier;

impl OutcomeVerifier for DrjEvidenceCitationVerifier {
    fn verifier_id(&self) -> &str {
        "drj-verifiable-research"
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let Some(artifact) = candidate else {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["missing DRJ research report deliverable".into()],
                failure_signature: "drj-missing-artifact".into(),
                suggested_next_step: "Invoke drj_research_digest and synthesize cited findings.".into(),
            });
        };

        let expected_anchors: Vec<String> = run
            .plugin_scoped_state
            .get("expected_drj_anchors")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        let missing: Vec<String> = expected_anchors
            .into_iter()
            .filter(|a| !artifact.content.contains(a.as_str()))
            .collect();
        if !missing.is_empty() {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: missing
                    .iter()
                    .map(|a| format!("research report missing verified source anchor '{a}'"))
                    .collect(),
                failure_signature: format!("drj-missing-anchors:{}", missing.join(",")),
                suggested_next_step: format!(
                    "Cite missing verified DRJ source hashes {:?} in the research synthesis.",
                    missing
                ),
            });
        }

        if !artifact.content.contains("sha256:") || artifact.verified_citations_count == 0 {
            return Ok(OutcomeVerdict::Repairable {
                failed_items: vec!["DRJ research report lacks verifiable sha256: citation anchors".into()],
                failure_signature: "drj-zero-sha256-anchors".into(),
                suggested_next_step: "Include `[drj://source-N Lx-Ly sha256:...]` citations.".into(),
            });
        }

        Ok(OutcomeVerdict::Passed {
            evidence_summary: format!(
                "DRJ verifiable research gate passed ({} source citations)",
                artifact.verified_citations_count
            ),
        })
    }
}

/// First-party DRJ Verifiable Web & Document Research workflow plugin (`workflow-drj-research`).
#[derive(Clone, Default)]
pub struct DrjResearchWorkflowPlugin;

impl MoconPlugin for DrjResearchWorkflowPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "workflow-drj-research".to_owned(),
            title: "DRJ Verifiable Multi-Source Web & Evidence Research".to_owned(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability("workflow.research.drj", 1, BTreeMap::new())?;
        scope.register_tool(
            "drj_research_digest",
            "Lock multi-source research snippets (query ===QUERY=== source1 ===SOURCE=== source2) into verifiable SHA-256 line citations",
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        Ok(())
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
    use mocon_harness::{AcceptancePolicy, HarnessEngine};

    #[test]
    fn quote_bom_verifier_catches_missing_sku_and_passes_complete_comparison() -> Result<()> {
        let quote_a = "料号\t单价\t起订量\t交期\nSKU-101\t$12.00\t100\t7d\nSKU-102\t$8.50\t500\t14d";
        let quote_b = "料号\t单价\t起订量\t交期\nSKU-101\t$11.40\t200\t10d\nSKU-103\t$19.00\t50\t5d";
        let report = compare_two_quotes(quote_a, quote_b);
        assert_eq!(
            report.union_part_numbers,
            vec!["SKU-101", "SKU-102", "SKU-103"]
        );

        let mut engine = HarnessEngine::new();
        engine.register_verifier(Arc::new(QuoteBomCoverageVerifier));
        let run = engine.create_run(
            "Compare Supplier A & B",
            "dev-hub",
            BTreeSet::new(),
            8,
            AcceptancePolicy {
                verifier_id: Some("quote-bom-coverage".into()),
                goal_mode: Some(Default::default()),
            },
            1_000,
        );
        engine.commit_step(
            &run.run_id,
            "dev-hub",
            1,
            "seed-bom",
            "Loaded input BOM union",
            json!({}),
            BTreeMap::from([(
                "expected_bom_parts".into(),
                serde_json::to_value(&report.union_part_numbers)?,
            )]),
            1_002,
        )?;

        // Partial draft missing SKU-103 -> Repairable -> Goal Mode advances round 2!
        let partial = DeliverableArtifact::new_text("quote.md", "text/markdown", "SKU-101 and SKU-102", 2);
        let (after_r1, v1) =
            engine.evaluate_turn_outcome(&run.run_id, "dev-hub", 1, Some(partial), 1_005)?;
        assert!(matches!(v1, OutcomeVerdict::Repairable { .. }));
        assert_eq!(after_r1.current_round, 2);

        // Complete table with all 3 SKUs & verified line citations -> Passed!
        let full = DeliverableArtifact::new_text(
            "quote.md",
            "text/markdown",
            &report.markdown_table,
            report.citations_verified,
        );
        let (done, v2) =
            engine.evaluate_turn_outcome(&run.run_id, "dev-hub", 1, Some(full), 1_010)?;
        assert!(matches!(v2, OutcomeVerdict::Passed { .. }));
        assert_eq!(
            done.state,
            mocon_harness::RunLifecycle::Completed
        );
        Ok(())
    }

    #[test]
    fn isolated_code_patch_applies_cleanly_without_mutating_original() -> Result<()> {
        let base = "fn answer() -> i32 {\n    41\n}\n";
        let diff = "--- a/lib.rs\n+++ b/lib.rs\n@@ -1,3 +1,3 @@\n-    41\n+    42\n";
        let patched = verify_and_apply_isolated_patch(base, diff)?;
        assert!(patched.contains("42"));
        assert!(base.contains("41"));
        Ok(())
    }

    #[test]
    fn valen_linear_classifier_head_routes_natural_language_and_custom_weights() -> Result<()> {
        let router = IntentRouterPlugin::new();
        let pred = router.classify_valen(
            "Compare supplier SKU pricing, MOQ and leadtime across both BOM tables",
            None,
        );
        assert_eq!(pred.label, "quote-comparison");
        assert!(pred.confidence > 0.75);

        let kernel = mocon_kernel::Kernel::new();
        mocon_sdk::mount_plugin(&kernel, &router)?;
        let res = kernel.dispatch_hook(
            HookPoint::AgentIntentResolve,
            json!({ "prompt": "Check our internal NAS RAID6 SMART vault policy" }),
        )?;
        match res {
            HookDecision::Modify { payload } => {
                assert_eq!(payload["resolved_intent"], "private-nas-rag");
                assert_eq!(payload["intent_source"], "valen-linear-head");
                assert_eq!(payload["privacy_strict"], true);
            }
            other => panic!("expected VALEN Modify decision, got {other:?}"),
        }
        Ok(())
    }
}
