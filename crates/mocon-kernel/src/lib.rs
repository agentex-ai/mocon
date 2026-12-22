//! DSH / Cordis-inspired zero-privilege microkernel for Mocon.
//!
//! Everything in Mocon (compute providers, billing policies, private RAG sources,
//! DLP scrubbers, workflows, transport adapters, and UI cards) mounts as a plugin
//! whose registrations act as scoped effects that automatically unwind on unload.

pub mod rpc_daemon;
pub use rpc_daemon::{
    DaemonDescribeResult, DaemonToolDecl, DaemonUiDecl, JsonRpcDaemonHost, ProcessSandboxPolicy,
};

use anyhow::{Result, bail, ensure};
use mocon_protocol::{DynamicCapabilityGrant, HookDecision, UiContribution};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, RwLock},
};
use tokio::sync::broadcast;

/// Four-tier plugin runtime ABI supporting zero-code skills, WASM sandboxes,
/// out-of-process JSON-RPC daemons (DSH/MCP), and zero-overhead native Rust plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PluginTier {
    Declarative,
    WasmComponent,
    JsonRpcDaemon,
    NativeRust,
}

/// Validated metadata manifest for any mounted Mocon plugin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginManifest {
    pub id: String,
    pub title: String,
    pub version: String,
    pub tier: PluginTier,
    #[serde(default)]
    pub permissions: BTreeSet<String>,
}

impl PluginManifest {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=48).contains(&self.id.len())
                && self
                    .id
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "plugin id '{}' must be 1..=48 lowercase ASCII letters, digits, or hyphens",
            self.id
        );
        ensure!(!self.title.trim().is_empty(), "plugin title cannot be empty");
        ensure!(
            !self.version.trim().is_empty(),
            "plugin version cannot be empty"
        );
        Ok(())
    }
}

/// Typed extension hook points across Gateway, Agent Harness, Security, and Cluster planes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HookPoint {
    SecurityPreAuthorize,
    AgentIntentResolve,
    AgentContextAssemble,
    GatewayPreRoute,
    SecurityPreEgress,
    GatewayPostResponse,
    AgentPreTool,
    AgentOutcomeGate,
    ClusterPreHandoff,
}

/// Synchronous payload interceptor registered onto a [`HookPoint`].
pub trait HookInterceptor: Send + Sync {
    fn intercept(&self, point: HookPoint, payload: &Value) -> Result<HookDecision<Value>>;
}

/// Tool invocation descriptor exposed by a plugin (supports single-string NL `tool-bridge`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolRegistration {
    pub name: String,
    pub plugin_id: String,
    pub description: String,
    pub single_string_bridge: bool,
    pub input_schema: Value,
}

struct RegisteredHook {
    plugin_id: String,
    priority: i32,
    handler: Arc<dyn HookInterceptor>,
}

#[derive(Default)]
struct KernelState {
    plugins: BTreeMap<String, PluginManifest>,
    capabilities: BTreeMap<String, DynamicCapabilityGrant>,
    tools: BTreeMap<String, ToolRegistration>,
    ui_contributions: Vec<UiContribution>,
    hooks: BTreeMap<HookPoint, Vec<RegisteredHook>>,
}

/// Event emitted on the microkernel bus whenever plugin topology or capabilities change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum KernelEvent {
    PluginMounted { plugin_id: String },
    PluginUnmounted { plugin_id: String },
    CapabilityRegistered { capability_id: String, plugin_id: String },
}

/// Scoped registration handle passed to a plugin during [`Kernel::mount_with`].
/// Every effect registered here is tagged with the owning `plugin_id` for clean unwinding.
pub struct PluginScope<'a> {
    plugin_id: String,
    state: &'a mut KernelState,
    pending_events: Vec<KernelEvent>,
}

impl<'a> PluginScope<'a> {
    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn register_capability(
        &mut self,
        capability_id: impl Into<String>,
        version: u32,
        metadata: BTreeMap<String, Value>,
    ) -> Result<()> {
        let capability_id = capability_id.into();
        ensure!(
            !self.state.capabilities.contains_key(&capability_id),
            "capability '{}' is already registered",
            capability_id
        );
        self.state.capabilities.insert(
            capability_id.clone(),
            DynamicCapabilityGrant {
                capability_id: capability_id.clone(),
                provider_plugin_id: self.plugin_id.clone(),
                version,
                metadata,
            },
        );
        self.pending_events.push(KernelEvent::CapabilityRegistered {
            capability_id,
            plugin_id: self.plugin_id.clone(),
        });
        Ok(())
    }

    pub fn register_tool(
        &mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        single_string_bridge: bool,
        input_schema: Value,
    ) -> Result<()> {
        let name = name.into();
        ensure!(
            !self.state.tools.contains_key(&name),
            "tool '{}' is already registered",
            name
        );
        self.state.tools.insert(
            name.clone(),
            ToolRegistration {
                name,
                plugin_id: self.plugin_id.clone(),
                description: description.into(),
                single_string_bridge,
                input_schema,
            },
        );
        Ok(())
    }

    pub fn register_hook(
        &mut self,
        point: HookPoint,
        priority: i32,
        handler: Arc<dyn HookInterceptor>,
    ) {
        let entries = self.state.hooks.entry(point).or_default();
        entries.push(RegisteredHook {
            plugin_id: self.plugin_id.clone(),
            priority,
            handler,
        });
        entries.sort_by(|a, b| b.priority.cmp(&a.priority));
    }

    pub fn register_ui_contribution(
        &mut self,
        slot: impl Into<String>,
        title: impl Into<String>,
        schema: Value,
    ) {
        self.state.ui_contributions.push(UiContribution {
            plugin_id: self.plugin_id.clone(),
            slot: slot.into(),
            title: title.into(),
            schema,
        });
    }
}

/// Zero-privilege Mocon microkernel managing plugin lifecycles, scoped effects, and hook chains.
#[derive(Clone)]
pub struct Kernel {
    inner: Arc<RwLock<KernelState>>,
    events: broadcast::Sender<KernelEvent>,
}

impl Default for Kernel {
    fn default() -> Self {
        Self::new()
    }
}

impl Kernel {
    pub fn new() -> Self {
        let (events, _) = broadcast::channel(256);
        Self {
            inner: Arc::new(RwLock::new(KernelState::default())),
            events,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<KernelEvent> {
        self.events.subscribe()
    }

    /// Attaches a scoped [`HookInterceptor`] to an already-mounted `plugin_id` so it automatically
    /// unwinds when `plugin_id` is unmounted.
    pub fn attach_scoped_hook(
        &self,
        plugin_id: &str,
        point: HookPoint,
        priority: i32,
        handler: Arc<dyn HookInterceptor>,
    ) -> Result<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| anyhow::anyhow!("kernel lock poisoned"))?;
        ensure!(
            guard.plugins.contains_key(plugin_id),
            "cannot attach scoped hook to unmounted plugin '{}'",
            plugin_id
        );
        let entries = guard.hooks.entry(point).or_default();
        entries.push(RegisteredHook {
            plugin_id: plugin_id.to_owned(),
            priority,
            handler,
        });
        entries.sort_by(|a, b| b.priority.cmp(&a.priority));
        Ok(())
    }

    /// Mounts a plugin atomically. If `init` returns an error, all partial registrations are rolled back.
    pub fn mount_with<F>(&self, manifest: PluginManifest, init: F) -> Result<()>
    where
        F: FnOnce(&mut PluginScope<'_>) -> Result<()>,
    {
        manifest.validate()?;
        let plugin_id = manifest.id.clone();
        let mut guard = self
            .inner
            .write()
            .map_err(|_| anyhow::anyhow!("kernel lock poisoned"))?;
        if guard.plugins.contains_key(&plugin_id) {
            bail!("plugin '{}' is already mounted", plugin_id);
        }

        let mut scope = PluginScope {
            plugin_id: plugin_id.clone(),
            state: &mut guard,
            pending_events: Vec::new(),
        };
        if let Err(err) = init(&mut scope) {
            Self::purge_plugin_effects(&mut guard, &plugin_id);
            return Err(err);
        }
        let mut emitted = scope.pending_events;
        guard.plugins.insert(plugin_id.clone(), manifest);
        drop(guard);

        emitted.insert(0, KernelEvent::PluginMounted { plugin_id });
        for ev in emitted {
            let _ = self.events.send(ev);
        }
        Ok(())
    }

    /// Unmounts a plugin and automatically unwinds every capability, tool, hook, and UI contribution it registered.
    pub fn unmount(&self, plugin_id: &str) -> Result<bool> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| anyhow::anyhow!("kernel lock poisoned"))?;
        if guard.plugins.remove(plugin_id).is_none() {
            return Ok(false);
        }
        Self::purge_plugin_effects(&mut guard, plugin_id);
        drop(guard);

        let _ = self.events.send(KernelEvent::PluginUnmounted {
            plugin_id: plugin_id.to_owned(),
        });
        Ok(true)
    }

    fn purge_plugin_effects(state: &mut KernelState, plugin_id: &str) {
        state
            .capabilities
            .retain(|_, cap| cap.provider_plugin_id != plugin_id);
        state.tools.retain(|_, tool| tool.plugin_id != plugin_id);
        state
            .ui_contributions
            .retain(|ui| ui.plugin_id != plugin_id);
        for hooks in state.hooks.values_mut() {
            hooks.retain(|h| h.plugin_id != plugin_id);
        }
    }

    /// Runs all interceptors attached to `point` in descending priority order.
    /// Mutations compose sequentially; `Deny` or `RequireApproval` short-circuits immediately.
    pub fn dispatch_hook(&self, point: HookPoint, initial: Value) -> Result<HookDecision<Value>> {
        let handlers: Vec<Arc<dyn HookInterceptor>> = {
            let guard = self
                .inner
                .read()
                .map_err(|_| anyhow::anyhow!("kernel lock poisoned"))?;
            guard
                .hooks
                .get(&point)
                .map(|list| list.iter().map(|h| Arc::clone(&h.handler)).collect())
                .unwrap_or_default()
        };

        let mut current = initial;
        let mut modified = false;
        for handler in handlers {
            match handler.intercept(point, &current)? {
                HookDecision::Continue => {}
                HookDecision::Modify { payload } => {
                    current = payload;
                    modified = true;
                }
                stop @ (HookDecision::Deny { .. } | HookDecision::RequireApproval { .. }) => {
                    return Ok(stop);
                }
            }
        }
        if modified {
            Ok(HookDecision::Modify { payload: current })
        } else {
            Ok(HookDecision::Continue)
        }
    }

    pub fn mounted_plugins(&self) -> Vec<PluginManifest> {
        self.inner
            .read()
            .map(|g| g.plugins.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn capabilities(&self) -> Vec<DynamicCapabilityGrant> {
        self.inner
            .read()
            .map(|g| g.capabilities.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn tools(&self) -> Vec<ToolRegistration> {
        self.inner
            .read()
            .map(|g| g.tools.values().cloned().collect())
            .unwrap_or_default()
    }

    pub fn ui_contributions(&self, slot_filter: Option<&str>) -> Vec<UiContribution> {
        self.inner
            .read()
            .map(|g| {
                g.ui_contributions
                    .iter()
                    .filter(|c| slot_filter.is_none_or(|s| c.slot == s))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct RedactHook;
    impl HookInterceptor for RedactHook {
        fn intercept(&self, _point: HookPoint, payload: &Value) -> Result<HookDecision<Value>> {
            let mut next = payload.clone();
            if let Some(text) = next.get("prompt").and_then(Value::as_str)
                && text.contains("sk-secret")
            {
                next["prompt"] = Value::String(text.replace("sk-secret", "<MOCON_SECRET_1>"));
                return Ok(HookDecision::Modify { payload: next });
            }
            Ok(HookDecision::Continue)
        }
    }

    #[test]
    fn scoped_effects_unwind_cleanly_on_unmount() -> Result<()> {
        let kernel = Kernel::new();
        let manifest = PluginManifest {
            id: "homelab-rag".into(),
            title: "Homelab Private RAG".into(),
            version: "0.1.0".into(),
            tier: PluginTier::NativeRust,
            permissions: BTreeSet::new(),
        };
        kernel.mount_with(manifest, |scope| {
            scope.register_capability("rag.homelab.private", 1, BTreeMap::new())?;
            scope.register_tool(
                "search_nas_docs",
                "Search private NAS documents",
                true,
                json!({"type": "object", "properties": {"text": {"type": "string"}}}),
            )?;
            scope.register_hook(HookPoint::SecurityPreEgress, 100, Arc::new(RedactHook));
            scope.register_ui_contribution("console.pool", "NAS Index Health", json!({"docs": 42}));
            Ok(())
        })?;

        assert_eq!(kernel.capabilities().len(), 1);
        assert_eq!(kernel.tools().len(), 1);
        assert_eq!(kernel.ui_contributions(Some("console.pool")).len(), 1);

        let decision = kernel.dispatch_hook(
            HookPoint::SecurityPreEgress,
            json!({"prompt": "my key is sk-secret"}),
        )?;
        assert_eq!(
            decision,
            HookDecision::Modify {
                payload: json!({"prompt": "my key is <MOCON_SECRET_1>"})
            }
        );

        assert!(kernel.unmount("homelab-rag")?);
        assert!(kernel.capabilities().is_empty());
        assert!(kernel.tools().is_empty());
        assert!(kernel.ui_contributions(None).is_empty());
        assert_eq!(
            kernel.dispatch_hook(
                HookPoint::SecurityPreEgress,
                json!({"prompt": "my key is sk-secret"})
            )?,
            HookDecision::Continue
        );
        Ok(())
    }
}
