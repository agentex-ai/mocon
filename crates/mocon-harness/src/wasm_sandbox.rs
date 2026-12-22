//! Tier 1 Fuel- & Memory-Bounded WebAssembly Multi-Slot Sandbox (`wasmi 0.46`).
//!
//! 100% ABI-compatible with Mocon's `text-tool` `.wasm` / `.wat` packages
//! (`memory`, `buffer() -> i32`, `run(input_len: i32) -> i32`), while extending Tier-1
//! sandboxing with isolated host KV imports (`mocon_host::kv_get`, `mocon_host::kv_set`)
//! and multi-slot plugin adapters:
//! - [`WasmTextToolPlugin`] (`ToolAndWorkflowSlot`)
//! - [`WasmOutcomeVerifierPlugin`] (`OutcomeVerifierSlot`)
//! - [`WasmHookInterceptorPlugin`] (`SecurityAndHitlSlot` / kernel [`HookPoint`])
//! - [`WasmProtocolTranslatorPlugin`] (`ProviderProtocolSlot`)

use crate::{DeliverableArtifact, OutcomeVerdict, OutcomeVerifier, PortableRun};
use anyhow::{Context, Result, bail, ensure};
use mocon_kernel::{HookInterceptor, HookPoint, PluginManifest, PluginScope, PluginTier};
use mocon_protocol::{HookDecision, RiskLevel, UiContribution};
use mocon_sdk::{MoconPlugin, ProviderProtocolPlugin};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, RwLock},
};
use wasmi::{Caller, Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

/// Resource limits enforced on every sandboxed WASM invocation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct WasmSandboxLimits {
    pub max_io_bytes: usize,
    pub max_memory_bytes: usize,
    pub fuel_budget: u64,
}

impl Default for WasmSandboxLimits {
    fn default() -> Self {
        Self {
            max_io_bytes: 32 * 1024,
            max_memory_bytes: 2 * 1024 * 1024,
            fuel_budget: 4_000_000,
        }
    }
}

/// Execution telemetry returned alongside a WASM invocation output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WasmExecutionReceipt {
    pub output: String,
    pub fuel_consumed: u64,
}

/// Isolated key-value namespace exposed to a sandboxed WASM plugin via `mocon_host::kv_get` / `kv_set`.
pub trait WasmKvBackend: Send + Sync {
    fn kv_get(&self, key: &str) -> Result<Option<String>>;
    fn kv_set(&self, key: &str, value: &str) -> Result<()>;
}

/// Thread-safe in-memory [`WasmKvBackend`] useful for ephemeral sandboxes and unit tests.
#[derive(Clone, Default)]
pub struct InMemoryWasmKvBackend {
    entries: Arc<RwLock<BTreeMap<String, String>>>,
}

impl InMemoryWasmKvBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl WasmKvBackend for InMemoryWasmKvBackend {
    fn kv_get(&self, key: &str) -> Result<Option<String>> {
        let guard = self
            .entries
            .read()
            .map_err(|_| anyhow::anyhow!("in-memory WASM KV lock poisoned"))?;
        Ok(guard.get(key).cloned())
    }

    fn kv_set(&self, key: &str, value: &str) -> Result<()> {
        let mut guard = self
            .entries
            .write()
            .map_err(|_| anyhow::anyhow!("in-memory WASM KV lock poisoned"))?;
        guard.insert(key.to_owned(), value.to_owned());
        Ok(())
    }
}

/// Compiles either WebAssembly text format (`.wat`) or raw `\0asm` binary bytes into canonical `.wasm` bytes.
pub fn compile_wasm_or_wat(wasm_or_wat: &[u8]) -> Result<Vec<u8>> {
    let bytes = wat::parse_bytes(wasm_or_wat).context("failed to parse WASM or WAT module")?;
    Ok(bytes.into_owned())
}

struct WasmHostContext {
    store_limits: StoreLimits,
    max_io_bytes: usize,
    kv: Option<Arc<dyn WasmKvBackend>>,
}

/// Executes a named entrypoint (`export_fn`, falling back to `"run"`) inside a fuel- & memory-capped WASM store
/// with optional `mocon_host::kv_get` and `mocon_host::kv_set` host imports.
pub fn execute_wasm_entrypoint_with_kv(
    wasm_or_wat: &[u8],
    export_fn: &str,
    input: &str,
    limits: WasmSandboxLimits,
    kv: Option<Arc<dyn WasmKvBackend>>,
) -> Result<WasmExecutionReceipt> {
    ensure!(
        input.len() <= limits.max_io_bytes,
        "WASM input ({} bytes) exceeds limit ({} bytes)",
        input.len(),
        limits.max_io_bytes
    );

    let wasm_bytes = compile_wasm_or_wat(wasm_or_wat)?;

    let mut config = Config::default();
    config.consume_fuel(true);
    let engine = Engine::new(&config);
    let module = Module::new(&engine, &wasm_bytes).context("invalid WASM module binary")?;

    let host_ctx = WasmHostContext {
        store_limits: StoreLimitsBuilder::new()
            .memory_size(limits.max_memory_bytes)
            .memories(1)
            .tables(1)
            .table_elements(256)
            .instances(1)
            .build(),
        max_io_bytes: limits.max_io_bytes,
        kv,
    };

    let mut store = Store::new(&engine, host_ctx);
    store.limiter(|ctx| &mut ctx.store_limits);
    store.set_fuel(limits.fuel_budget)?;

    let mut linker = Linker::<WasmHostContext>::new(&engine);
    linker.func_wrap(
        "mocon_host",
        "kv_get",
        |mut caller: Caller<'_, WasmHostContext>,
         key_ptr: i32,
         key_len: i32,
         out_ptr: i32,
         out_cap: i32|
         -> i32 {
            if key_ptr < 0 || key_len < 0 || out_ptr < 0 || out_cap < 0 {
                return -2;
            }
            let max_io = caller.data().max_io_bytes;
            let key_len_usize = key_len as usize;
            if key_len_usize > max_io {
                return -2;
            }
            let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else {
                return -2;
            };
            let mut key_buf = vec![0u8; key_len_usize];
            if mem.read(&caller, key_ptr as usize, &mut key_buf).is_err() {
                return -2;
            }
            let Ok(key_str) = std::str::from_utf8(&key_buf) else {
                return -2;
            };
            let Some(kv_backend) = caller.data().kv.clone() else {
                return -1;
            };
            let Ok(Some(val)) = kv_backend.kv_get(key_str) else {
                return -1;
            };
            let val_bytes = val.as_bytes();
            if val_bytes.len() > out_cap as usize {
                return -2;
            }
            if mem.write(&mut caller, out_ptr as usize, val_bytes).is_err() {
                return -2;
            }
            val_bytes.len() as i32
        },
    )?;

    linker.func_wrap(
        "mocon_host",
        "kv_set",
        |caller: Caller<'_, WasmHostContext>,
         key_ptr: i32,
         key_len: i32,
         val_ptr: i32,
         val_len: i32|
         -> i32 {
            if key_ptr < 0 || key_len < 0 || val_ptr < 0 || val_len < 0 {
                return -1;
            }
            let max_io = caller.data().max_io_bytes;
            if (key_len as usize) > max_io || (val_len as usize) > max_io {
                return -1;
            }
            let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else {
                return -1;
            };
            let mut key_buf = vec![0u8; key_len as usize];
            let mut val_buf = vec![0u8; val_len as usize];
            if mem.read(&caller, key_ptr as usize, &mut key_buf).is_err()
                || mem.read(&caller, val_ptr as usize, &mut val_buf).is_err()
            {
                return -1;
            }
            let (Ok(key_str), Ok(val_str)) =
                (std::str::from_utf8(&key_buf), std::str::from_utf8(&val_buf))
            else {
                return -1;
            };
            let Some(kv_backend) = caller.data().kv.clone() else {
                return -1;
            };
            if kv_backend.kv_set(key_str, val_str).is_ok() {
                0
            } else {
                -1
            }
        },
    )?;

    let instance = linker
        .instantiate(&mut store, &module)?
        .start(&mut store)?;

    let memory = instance
        .get_memory(&store, "memory")
        .context("WASM plugin missing exported 'memory'")?;
    let buffer_fn = instance
        .get_typed_func::<(), i32>(&store, "buffer")
        .context("WASM plugin missing 'buffer() -> i32'")?;
    let target_fn = match instance.get_typed_func::<i32, i32>(&store, export_fn) {
        Ok(f) => f,
        Err(_) if export_fn != "run" => instance
            .get_typed_func::<i32, i32>(&store, "run")
            .with_context(|| {
                format!("WASM plugin missing '{export_fn}(i32) -> i32' (and fallback 'run')")
            })?,
        Err(err) => return Err(err).context("WASM plugin missing 'run(i32) -> i32'"),
    };

    let offset = usize::try_from(buffer_fn.call(&mut store, ())?)
        .context("WASM plugin returned negative buffer offset")?;
    memory
        .write(&mut store, offset, input.as_bytes())
        .context("WASM input write out of memory bounds")?;

    let out_len = target_fn
        .call(&mut store, input.len() as i32)
        .context("WASM execution trapped or exhausted CPU fuel budget")?;
    ensure!(out_len >= 0, "WASM plugin rejected input (returned {out_len})");
    let out_len = out_len as usize;
    ensure!(
        out_len <= limits.max_io_bytes,
        "WASM plugin output ({out_len} bytes) exceeds limit ({} bytes)",
        limits.max_io_bytes
    );

    let mut out_buf = vec![0u8; out_len];
    memory
        .read(&store, offset, &mut out_buf)
        .context("WASM output read out of memory bounds")?;
    let output = String::from_utf8(out_buf).context("WASM plugin output must be valid UTF-8")?;

    let remaining_fuel = store.get_fuel().unwrap_or(0);
    let fuel_consumed = limits.fuel_budget.saturating_sub(remaining_fuel);

    Ok(WasmExecutionReceipt {
        output,
        fuel_consumed,
    })
}

/// Executes a stateless Mocon `text-tool` WASM binary inside a memory- and fuel-capped store.
pub fn execute_wasm_text_tool(
    wasm_bytes: &[u8],
    input: &str,
    limits: WasmSandboxLimits,
) -> Result<WasmExecutionReceipt> {
    execute_wasm_entrypoint_with_kv(wasm_bytes, "run", input, limits, None)
}

/// Mounts any `.wasm` / `.wat` `text-tool` package onto [`mocon_kernel::Kernel`] as a Tier-1 plugin.
#[derive(Clone)]
pub struct WasmTextToolPlugin {
    id: String,
    title: String,
    description: String,
    wasm_bytes: Vec<u8>,
    limits: WasmSandboxLimits,
    kv: Option<Arc<dyn WasmKvBackend>>,
    ui_contribution: Option<UiContribution>,
}

impl WasmTextToolPlugin {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        description: impl Into<String>,
        wasm_or_wat: Vec<u8>,
    ) -> Self {
        let wasm_bytes = compile_wasm_or_wat(&wasm_or_wat).unwrap_or(wasm_or_wat);
        Self {
            id: id.into(),
            title: title.into(),
            description: description.into(),
            wasm_bytes,
            limits: WasmSandboxLimits::default(),
            kv: None,
            ui_contribution: None,
        }
    }

    pub fn with_kv(mut self, kv: Arc<dyn WasmKvBackend>) -> Self {
        self.kv = Some(kv);
        self
    }

    pub fn with_limits(mut self, limits: WasmSandboxLimits) -> Self {
        self.limits = limits;
        self
    }

    pub fn with_ui_contribution(mut self, ui: UiContribution) -> Self {
        self.ui_contribution = Some(ui);
        self
    }

    pub fn invoke(&self, text: &str) -> Result<WasmExecutionReceipt> {
        execute_wasm_entrypoint_with_kv(&self.wasm_bytes, "run", text, self.limits, self.kv.clone())
    }
}

impl MoconPlugin for WasmTextToolPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: self.id.clone(),
            title: self.title.clone(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::WasmComponent,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability(format!("wasm.tool.{}", self.id), 1, BTreeMap::new())?;
        scope.register_tool(
            self.id.replace('-', "_"),
            &self.description,
            true,
            json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"]
            }),
        )?;
        if let Some(ui) = &self.ui_contribution {
            scope.register_ui_contribution(ui.slot.clone(), ui.title.clone(), ui.schema.clone());
        }
        Ok(())
    }
}

/// Tier-1 WASM `OutcomeVerifierSlot` plugin evaluating 3A [`PortableRun`] deliverables inside `wasmi`.
#[derive(Clone)]
pub struct WasmOutcomeVerifierPlugin {
    id: String,
    title: String,
    wasm_bytes: Vec<u8>,
    limits: WasmSandboxLimits,
    kv: Option<Arc<dyn WasmKvBackend>>,
}

impl WasmOutcomeVerifierPlugin {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        wasm_or_wat: &[u8],
        kv: Option<Arc<dyn WasmKvBackend>>,
    ) -> Result<Self> {
        Ok(Self {
            id: id.into(),
            title: title.into(),
            wasm_bytes: compile_wasm_or_wat(wasm_or_wat)?,
            limits: WasmSandboxLimits::default(),
            kv,
        })
    }
}

impl MoconPlugin for WasmOutcomeVerifierPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: self.id.clone(),
            title: self.title.clone(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::WasmComponent,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability(format!("wasm.verifier.{}", self.id), 1, BTreeMap::new())?;
        Ok(())
    }
}

impl OutcomeVerifier for WasmOutcomeVerifierPlugin {
    fn verifier_id(&self) -> &str {
        &self.id
    }

    fn evaluate(
        &self,
        run: &PortableRun,
        candidate: Option<&DeliverableArtifact>,
    ) -> Result<OutcomeVerdict> {
        let input = serde_json::to_string(&json!({
            "run_id": run.run_id,
            "title": run.title,
            "current_round": run.current_round,
            "candidate": candidate,
            "scoped_state": run.plugin_scoped_state,
        }))?;
        let receipt = execute_wasm_entrypoint_with_kv(
            &self.wasm_bytes,
            "verify_deliverable",
            &input,
            self.limits,
            self.kv.clone(),
        )?;
        parse_wasm_outcome_verdict(&receipt.output)
    }
}

fn parse_wasm_outcome_verdict(raw: &str) -> Result<OutcomeVerdict> {
    if let Ok(verdict) = serde_json::from_str::<OutcomeVerdict>(raw) {
        return Ok(verdict);
    }
    let val: Value = serde_json::from_str(raw)
        .with_context(|| format!("WASM OutcomeVerifier returned non-JSON verdict: {raw}"))?;
    if val.get("passed").and_then(Value::as_bool) == Some(true) {
        let summary = val
            .get("evidence_summary")
            .or_else(|| val.get("summary"))
            .and_then(Value::as_str)
            .unwrap_or("WASM verifier passed")
            .to_owned();
        return Ok(OutcomeVerdict::Passed {
            evidence_summary: summary,
        });
    }
    if val.get("passed").and_then(Value::as_bool) == Some(false) {
        let reason = val
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("WASM verifier rejected deliverable")
            .to_owned();
        let sig = val
            .get("failure_signature")
            .and_then(Value::as_str)
            .unwrap_or(&reason)
            .to_owned();
        let next = val
            .get("suggested_next_step")
            .and_then(Value::as_str)
            .unwrap_or("Address WASM verifier failure and resubmit deliverable.")
            .to_owned();
        return Ok(OutcomeVerdict::Repairable {
            failed_items: vec![reason],
            failure_signature: sig,
            suggested_next_step: next,
        });
    }
    bail!("unrecognized WASM OutcomeVerdict payload: {raw}")
}

/// Tier-1 WASM `SecurityAndHitlSlot` / Hook Interceptor plugin attached to a kernel [`HookPoint`].
#[derive(Clone)]
pub struct WasmHookInterceptorPlugin {
    id: String,
    title: String,
    hook_point: HookPoint,
    priority: i32,
    wasm_bytes: Vec<u8>,
    limits: WasmSandboxLimits,
    kv: Option<Arc<dyn WasmKvBackend>>,
}

impl WasmHookInterceptorPlugin {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        hook_point: HookPoint,
        priority: i32,
        wasm_or_wat: &[u8],
        kv: Option<Arc<dyn WasmKvBackend>>,
    ) -> Result<Self> {
        Ok(Self {
            id: id.into(),
            title: title.into(),
            hook_point,
            priority,
            wasm_bytes: compile_wasm_or_wat(wasm_or_wat)?,
            limits: WasmSandboxLimits::default(),
            kv,
        })
    }
}

impl HookInterceptor for WasmHookInterceptorPlugin {
    fn intercept(&self, point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
        let input = serde_json::to_string(&json!({
            "hook_point": point,
            "payload": payload,
        }))?;
        let receipt = execute_wasm_entrypoint_with_kv(
            &self.wasm_bytes,
            "intercept_hook",
            &input,
            self.limits,
            self.kv.clone(),
        )?;
        parse_wasm_hook_decision(&receipt.output)
    }
}

fn parse_wasm_hook_decision(raw: &str) -> Result<HookDecision<Value>> {
    if let Ok(decision) = serde_json::from_str::<HookDecision<Value>>(raw) {
        return Ok(decision);
    }
    let val: Value = serde_json::from_str(raw)
        .with_context(|| format!("WASM HookInterceptor returned invalid JSON: {raw}"))?;
    match val.get("action").and_then(Value::as_str).unwrap_or("continue") {
        "continue" => Ok(HookDecision::Continue),
        "block" | "deny" => Ok(HookDecision::Deny {
            reason: val
                .get("reason")
                .and_then(Value::as_str)
                .unwrap_or("denied by WASM hook")
                .to_owned(),
        }),
        "modify" => Ok(HookDecision::Modify {
            payload: val
                .get("payload")
                .or_else(|| val.get("value"))
                .cloned()
                .unwrap_or(Value::Null),
        }),
        "require-approval" => Ok(HookDecision::RequireApproval {
            prompt: val
                .get("prompt")
                .and_then(Value::as_str)
                .unwrap_or("WASM policy requires human approval")
                .to_owned(),
            risk_level: RiskLevel::High,
        }),
        other => bail!("unknown WASM hook action '{other}'"),
    }
}

impl MoconPlugin for WasmHookInterceptorPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: self.id.clone(),
            title: self.title.clone(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::WasmComponent,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability(format!("wasm.hook.{}", self.id), 1, BTreeMap::new())?;
        scope.register_hook(self.hook_point, self.priority, Arc::new(self.clone()));
        Ok(())
    }
}

/// Tier-1 WASM `ProviderProtocolSlot` plugin translating custom wire formats inside `wasmi`.
#[derive(Clone)]
pub struct WasmProtocolTranslatorPlugin {
    id: String,
    title: String,
    protocol_id: String,
    wasm_bytes: Vec<u8>,
    limits: WasmSandboxLimits,
    kv: Option<Arc<dyn WasmKvBackend>>,
}

impl WasmProtocolTranslatorPlugin {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        protocol_id: impl Into<String>,
        wasm_or_wat: &[u8],
        kv: Option<Arc<dyn WasmKvBackend>>,
    ) -> Result<Self> {
        Ok(Self {
            id: id.into(),
            title: title.into(),
            protocol_id: protocol_id.into(),
            wasm_bytes: compile_wasm_or_wat(wasm_or_wat)?,
            limits: WasmSandboxLimits::default(),
            kv,
        })
    }
}

impl MoconPlugin for WasmProtocolTranslatorPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: self.id.clone(),
            title: self.title.clone(),
            version: "0.1.0".to_owned(),
            tier: PluginTier::WasmComponent,
            permissions: BTreeSet::new(),
        }
    }

    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()> {
        scope.register_capability(
            format!("gateway.protocol.{}", self.protocol_id),
            1,
            BTreeMap::new(),
        )?;
        Ok(())
    }
}

impl ProviderProtocolPlugin for WasmProtocolTranslatorPlugin {
    fn protocol_id(&self) -> &str {
        &self.protocol_id
    }

    fn translate_request(&self, custom_request: &Value) -> Result<Value> {
        let input = serde_json::to_string(custom_request)?;
        let receipt = execute_wasm_entrypoint_with_kv(
            &self.wasm_bytes,
            "translate_request",
            &input,
            self.limits,
            self.kv.clone(),
        )?;
        Ok(serde_json::from_str(&receipt.output)
            .context("WASM translate_request output must be valid JSON")?)
    }

    fn translate_response(&self, openai_response: &Value) -> Result<Value> {
        let input = serde_json::to_string(openai_response)?;
        let receipt = execute_wasm_entrypoint_with_kv(
            &self.wasm_bytes,
            "translate_response",
            &input,
            self.limits,
            self.kv.clone(),
        )?;
        Ok(serde_json::from_str(&receipt.output)
            .context("WASM translate_response output must be valid JSON")?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_host_kv_roundtrip_and_outcome_verifier_work() -> Result<()> {
        // Guest stores counter in `mocon_host::kv_set("hits", "1")`, reads it back via `kv_get`,
        // and returns `{"passed":true,"summary":"kv=1"}` from `verify_deliverable`.
        let wat_src = br#"
        (module
            (import "mocon_host" "kv_get" (func $kv_get (param i32 i32 i32 i32) (result i32)))
            (import "mocon_host" "kv_set" (func $kv_set (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "hits")
            (data (i32.const 32) "ok")
            (data (i32.const 64) "{\"passed\":true,\"summary\":\"wasm-kv-verified\"}")
            (func (export "buffer") (result i32)
                i32.const 512)
            (func (export "verify_deliverable") (param $in_len i32) (result i32)
                (local $rc i32)
                (local.set $rc (call $kv_set (i32.const 16) (i32.const 4) (i32.const 32) (i32.const 2)))
                (if (i32.ne (local.get $rc) (i32.const 0)) (then (return (i32.const -1))))
                (local.set $rc (call $kv_get (i32.const 16) (i32.const 4) (i32.const 256) (i32.const 16)))
                (if (i32.ne (local.get $rc) (i32.const 2)) (then (return (i32.const -1))))
                (memory.copy (i32.const 512) (i32.const 64) (i32.const 44))
                i32.const 44)
        )
        "#;

        let kv = Arc::new(InMemoryWasmKvBackend::new());
        let verifier = WasmOutcomeVerifierPlugin::new(
            "wasm-kv-gate",
            "WASM KV Gate",
            wat_src,
            Some(kv.clone()),
        )?;

        let mut engine = crate::HarnessEngine::new();
        engine.register_verifier(Arc::new(verifier));
        let run = engine.create_run(
            "Verify WASM Gate",
            "dev-01",
            BTreeSet::new(),
            5,
            crate::AcceptancePolicy {
                verifier_id: Some("wasm-kv-gate".to_owned()),
                goal_mode: None,
            },
            1000,
        );
        let art = DeliverableArtifact::new_text("out.md", "text/markdown", "hello", 1);
        let (done_run, verdict) =
            engine.evaluate_turn_outcome(&run.run_id, "dev-01", 1, Some(art), 1005)?;
        assert_eq!(done_run.state, crate::RunLifecycle::Completed);
        assert_eq!(
            verdict,
            OutcomeVerdict::Passed {
                evidence_summary: "wasm-kv-verified".to_owned()
            }
        );
        assert_eq!(kv.kv_get("hits")?.as_deref(), Some("ok"));
        Ok(())
    }
}
