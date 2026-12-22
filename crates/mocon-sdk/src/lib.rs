//! Unified developer plugin SDK for Mocon ("No Privileged Core · Everything is a Plugin").
//!
//! First-party system modules and third-party community plugins share the exact same
//! [`MoconPlugin`] lifecycle and extension slot traits.

use anyhow::Result;
use mocon_billing::{QuotaWindow, RoutingPolicyEvaluator};
use mocon_kernel::{Kernel, PluginManifest, PluginScope};
use mocon_protocol::{RagQuery, VerifiedCitation};
use serde_json::{Value, json};
use std::sync::Arc;

pub use mocon_billing::RoutingPolicyEvaluator as SdkRoutingPolicyEvaluator;
pub use mocon_kernel::{HookInterceptor, HookPoint, PluginTier, ToolRegistration};
pub use mocon_protocol::{
    ComputeLocation, ComputeNodeDescriptor, DiscoveredModel, DynamicCapabilityGrant, EngineKind,
    HookDecision, ModelCapabilities, RiskLevel, RoutingProfile, UiContribution,
};

/// Base lifecycle trait implemented by every native or bridged Mocon plugin.
pub trait MoconPlugin: Send + Sync {
    fn manifest(&self) -> PluginManifest;
    fn register(&self, scope: &mut PluginScope<'_>) -> Result<()>;
}

/// Extension helper to mount any [`MoconPlugin`] onto a [`Kernel`].
pub fn mount_plugin<P: MoconPlugin>(kernel: &Kernel, plugin: &P) -> Result<()> {
    kernel.mount_with(plugin.manifest(), |scope| plugin.register(scope))
}

/// Extension Slot 1: `ProviderProtocolSlot` — Dynamic non-standard model/multimodal/embedding protocol
/// translator allowing community plugins to adapt custom wire formats to Mocon's internal OpenAI-normalized bus.
pub trait ProviderProtocolPlugin: MoconPlugin {
    fn protocol_id(&self) -> &str;
    fn translate_request(&self, internal_openai_request: &Value) -> Result<Value>;
    fn translate_response(&self, upstream_raw_response: &Value) -> Result<Value>;
}

/// Extension Slot 2: `QuotaAdapterSlot` — Out-of-process or native subscription allowance prober
/// isolating vendor-specific quota checks from the core gateway.
pub trait QuotaAdapterPlugin: MoconPlugin {
    fn provider_kind(&self) -> &str;
    fn fetch_quota_window(&self, account_ref: &str) -> Result<QuotaWindow>;
}

/// Extension Slot 3: `RoutingPolicySlot` — Pluggable candidate scoring & filtering policy
/// (e.g. off-peak Homelab batch scheduling, carbon/electricity-cost aware routing).
pub trait RoutingPolicyPlugin: MoconPlugin {
    fn evaluator(&self) -> Arc<dyn RoutingPolicyEvaluator>;
}

/// Extension Slot 5: `RagSourceSlot` — Verifiable private document & knowledge retrieval
/// (e.g. Homelab NAS shared folders, Kiwix ZIM archives, Git repositories).
pub trait RagSourcePlugin: MoconPlugin {
    fn collection_id(&self) -> &str;
    fn search(&self, query: &RagQuery) -> Result<Vec<VerifiedCitation>>;
    /// Cryptographically verifies that `citation` still matches the exact lines and SHA-256 digest.
    fn verify_citation(&self, citation: &VerifiedCitation) -> Result<bool>;
}

/// Extension Slot 6: `SecurityAndHitlSlot` — Outbound multi-channel HITL / approval push bridge
/// (Slack, Feishu, Telegram, Mobile Push, or Enterprise Webhook) paired with signed callback verification.
pub trait ExternalHitlChannelPlugin: MoconPlugin {
    fn channel_id(&self) -> &str;
    fn format_outbound_notification(&self, event_kind: &str, payload: &Value) -> Result<Value>;
}

/// Extension Slot 7: `TransportAdapterSlot` — External mesh / tunnel endpoint discovery
/// (e.g. Tailscale, ZeroTier, WireGuard, Cloudflare Tunnel, FRP).
pub trait TransportAdapterPlugin: MoconPlugin {
    fn adapter_name(&self) -> &str;
    fn discover_https_endpoints(&self) -> Result<Vec<String>>;
}

/// Canonical WebAssembly Component Model WIT (`mocon:plugin@0.1.0`) specification
/// covering Mocon's zero-privilege host capability bus and all 8 Extension Slots.
pub fn export_wit_world_spec() -> &'static str {
    r#"package mocon:plugin@0.1.0;

/// Host-provided scoped capability & KV storage interface (zero ambient authority).
interface host-context {
    record capability-grant {
        capability-id: string,
        version: u32,
        metadata-json: string,
    }
    kv-get: func(key: string) -> option<string>;
    kv-set: func(key: string, value-json: string) -> result<_, string>;
    emit-ui-contribution: func(slot: string, title: string, schema-json: string);
}

/// Slot 1: Dynamic model & multimodal wire protocol translator.
interface provider-protocol-slot {
    protocol-id: func() -> string;
    translate-request: func(openai-normalized-json: string) -> result<string, string>;
    translate-response: func(upstream-raw-json: string) -> result<string, string>;
}

/// Slot 2: Periodic subscription allowance & reset-window prober.
interface quota-adapter-slot {
    record quota-window {
        used-units: u64,
        limit-units: u64,
        reset-at-epoch-secs: u64,
    }
    provider-kind: func() -> string;
    fetch-quota-window: func(account-ref: string) -> result<quota-window, string>;
}

/// Slot 3: Custom candidate scoring & veto policy for Magpie 3-tier waterfall routing.
interface routing-policy-slot {
    policy-id: func() -> string;
    evaluate-candidate: func(member-json: string, route-req-json: string) -> result<s64, string>;
}

/// Slot 4: Single-string NL tool-bridge & deterministic workflow execution.
interface tool-workflow-slot {
    invoke-text-tool: func(tool-name: string, natural-input: string) -> result<string, string>;
}

/// Slot 5: Deterministic OutcomeGate deliverable verifier (`Passed` / `Repairable` / `NeedsHuman` / `Unrecoverable`).
interface outcome-verifier-slot {
    verifier-id: func() -> string;
    verify-deliverable: func(artifact-json: string, scoped-state-json: string) -> result<string, string>;
}

/// Slot 6: Verifiable SHA-256 line-cited RAG & hybrid memory source.
interface rag-source-slot {
    collection-id: func() -> string;
    search: func(query-json: string) -> result<string, string>;
}

/// Slot 7: DLP egress scrubbing & multi-channel HITL approval formatting.
interface security-hitl-slot {
    intercept-hook: func(hook-point: string, payload-json: string) -> result<string, string>;
}

/// Slot 8: Cross-NAT / Mesh HTTPS endpoint discovery (`TransportAdapterSlot`).
interface transport-adapter-slot {
    adapter-name: func() -> string;
    discover-https-endpoints: func() -> result<list<string>, string>;
}

world mocon-sandboxed-plugin {
    import host-context;
    export tool-workflow-slot;
    export outcome-verifier-slot;
    export security-hitl-slot;
}
"#
}

/// Canonical OpenRPC 1.3.2 JSON-RPC 2.0 specification for Tier-2 Out-of-Process Plugin Daemons
/// (Python, TypeScript, Go, Rust `stdio` / UDS / WSS plugin hosts).
pub fn export_openrpc_schema() -> Value {
    json!({
        "openrpc": "1.3.2",
        "info": {
            "title": "Mocon Tier-2 Zero-Privilege Plugin Daemon ABI",
            "version": "0.1.0",
            "description": "JSON-RPC 2.0 contract between mocon-kernel::JsonRpcDaemonHost and out-of-process plugins."
        },
        "methods": [
            {
                "name": "mocon.plugin.describe",
                "summary": "Returns plugin manifest, requested permissions, capabilities, tools, and UI contributions.",
                "params": [],
                "result": {
                    "name": "PluginDescriptor",
                    "schema": {
                        "type": "object",
                        "required": ["id", "title", "version"],
                        "properties": {
                            "id": { "type": "string" },
                            "title": { "type": "string" },
                            "version": { "type": "string" },
                            "permissions": { "type": "array", "items": { "type": "string" } },
                            "capabilities": { "type": "array", "items": { "type": "string" } },
                            "tools": { "type": "array" },
                            "ui_contributions": { "type": "array" }
                        }
                    }
                }
            },
            {
                "name": "mocon.tool.invoke",
                "summary": "Executes a registered tool (supports single-string NL tool-bridge arguments).",
                "params": [
                    { "name": "tool", "required": true, "schema": { "type": "string" } },
                    { "name": "arguments", "required": true, "schema": { "type": "object" } }
                ],
                "result": { "name": "ToolOutput", "schema": { "type": ["string", "object"] } }
            },
            {
                "name": "mocon.quota.poll",
                "summary": "Polls periodic subscription allowance window (`QuotaAdapterSlot`).",
                "params": [
                    { "name": "member_id", "required": true, "schema": { "type": "string" } }
                ],
                "result": {
                    "name": "QuotaWindowSnapshot",
                    "schema": {
                        "type": "object",
                        "required": ["used_units", "limit_units", "reset_at_epoch_secs", "healthy"],
                        "properties": {
                            "used_units": { "type": "integer" },
                            "limit_units": { "type": "integer" },
                            "reset_at_epoch_secs": { "type": "integer" },
                            "healthy": { "type": "boolean" }
                        }
                    }
                }
            },
            {
                "name": "mocon.hook.intercept",
                "summary": "Intercepts a typed lifecycle hook (`Allow`, `Modify`, `Deny`, or `RequireApproval`).",
                "params": [
                    { "name": "hook_point", "required": true, "schema": { "type": "string" } },
                    { "name": "payload", "required": true, "schema": { "type": "object" } }
                ],
                "result": { "name": "HookDecision", "schema": { "type": "object" } }
            },
            {
                "name": "mocon.verifier.evaluate",
                "summary": "Evaluates candidate deliverable for Harness OutcomeGate (`Passed` / `Repairable` / `NeedsHuman` / `Unrecoverable`).",
                "params": [
                    { "name": "artifact", "required": true, "schema": { "type": "object" } },
                    { "name": "scoped_state", "required": false, "schema": { "type": "object" } }
                ],
                "result": { "name": "OutcomeVerdict", "schema": { "type": "object" } }
            }
        ]
    })
}

/// TypeScript `.d.ts` SDK definitions for authoring Mocon Tier-2 JSON-RPC / WASM plugins.
pub fn export_typescript_sdk_dts() -> &'static str {
    r#"// Auto-generated Mocon Multi-Language Plugin SDK TypeScript Definitions (v0.1.0)
export type HookDecision<T = unknown> =
  | { decision: "allow" }
  | { decision: "modify"; payload: T }
  | { decision: "deny"; reason: string }
  | { decision: "require-approval"; action: string; risk_level: "low" | "medium" | "high" | "critical"; prompt: string };

export interface QuotaWindowSnapshot {
  member_id?: string;
  used_units: number;
  limit_units: number;
  reset_at_epoch_secs: number;
  healthy: boolean;
}

export interface MoconToolSpec {
  name: string;
  description: string;
  single_string_bridge?: boolean;
  input_schema: Record<string, unknown>;
}

export interface MoconPluginDescription {
  id: string;
  title: string;
  version: string;
  permissions?: string[];
  capabilities?: string[];
  tools?: MoconToolSpec[];
}

export interface MoconRpcPluginHandlers {
  describe(): MoconPluginDescription | Promise<MoconPluginDescription>;
  invokeTool?(tool: string, args: Record<string, unknown>): unknown | Promise<unknown>;
  pollQuota?(memberId: string): QuotaWindowSnapshot | Promise<QuotaWindowSnapshot>;
  interceptHook?(hookPoint: string, payload: Record<string, unknown>): HookDecision | Promise<HookDecision>;
}
"#
}

/// Zero-dependency Python 3 stdio JSON-RPC helper SDK for authoring Mocon Tier-2 plugins in <15 lines.
pub fn export_python_sdk_stub() -> &'static str {
    r#""""Auto-generated Mocon Tier-2 Zero-Privilege Python Plugin SDK (v0.1.0)."""
import json
import sys
from typing import Any, Callable, Dict, List, Optional


class MoconPluginServer:
    def __init__(self, plugin_id: str, title: str, version: str = "0.1.0", permissions: Optional[List[str]] = None) -> None:
        self.plugin_id = plugin_id
        self.title = title
        self.version = version
        self.permissions = permissions or []
        self._tools: Dict[str, Dict[str, Any]] = {}
        self._quota_handler: Optional[Callable[[str], Dict[str, Any]]] = None

    def tool(self, name: str, description: str, single_string_bridge: bool = True) -> Callable:
        def decorator(fn: Callable[[Dict[str, Any]], Any]) -> Callable:
            self._tools[name] = {"fn": fn, "description": description, "single_string_bridge": single_string_bridge}
            return fn
        return decorator

    def quota_poller(self, fn: Callable[[str], Dict[str, Any]]) -> Callable:
        self._quota_handler = fn
        return fn

    def serve_stdio(self) -> None:
        for raw in sys.stdin:
            line = raw.strip()
            if not line:
                continue
            req = json.loads(line)
            req_id = req.get("id")
            method = req.get("method", "")
            params = req.get("params") or {}
            try:
                if method == "mocon.plugin.describe":
                    res: Any = {
                        "id": self.plugin_id,
                        "title": self.title,
                        "version": self.version,
                        "permissions": self.permissions,
                        "tools": [
                            {
                                "name": k,
                                "description": v["description"],
                                "single_string_bridge": v["single_string_bridge"],
                                "input_schema": {"type": "object", "properties": {"text": {"type": "string"}}},
                            }
                            for k, v in self._tools.items()
                        ],
                    }
                elif method == "mocon.tool.invoke":
                    t_name = params.get("tool", "")
                    res = self._tools[t_name]["fn"](params.get("arguments") or {})
                elif method == "mocon.quota.poll" and self._quota_handler:
                    res = self._quota_handler(params.get("member_id", "default"))
                else:
                    raise ValueError(f"Unsupported RPC method: {method}")
                out = {"jsonrpc": "2.0", "id": req_id, "result": res}
            except Exception as exc:
                out = {"jsonrpc": "2.0", "id": req_id, "error": {"code": -32000, "message": str(exc)}}
            sys.stdout.write(json.dumps(out) + "\n")
            sys.stdout.flush()
"#
}

/// Zero-dependency Go (`golang` stdlib only) stdio / socket JSON-RPC 2.0 SDK for authoring
/// Mocon Tier-2 plugins (`tools`, `QuotaAdapterSlot`, `HookInterceptor`, and `OutcomeVerifierSlot`).
pub fn export_go_sdk_stub() -> &'static str {
    r#"// Auto-generated Mocon Tier-2 Zero-Privilege Go Plugin SDK (v0.1.0)
package moconsdk

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
)

type ToolSpec struct {
	Name               string         `json:"name"`
	Description        string         `json:"description"`
	SingleStringBridge bool           `json:"single_string_bridge"`
	InputSchema        map[string]any `json:"input_schema"`
}

type PluginDescriptor struct {
	ID                  string     `json:"id"`
	Title               string     `json:"title"`
	Version             string     `json:"version"`
	Permissions         []string   `json:"permissions,omitempty"`
	Capabilities        []string   `json:"capabilities,omitempty"`
	Tools               []ToolSpec `json:"tools,omitempty"`
	QuotaAdapterMembers []string   `json:"quota_adapter_members,omitempty"`
	HookPoints          []string   `json:"hook_points,omitempty"`
	VerifierIDs         []string   `json:"verifier_ids,omitempty"`
}

type rpcReq struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id"`
	Method  string          `json:"method"`
	Params  map[string]any  `json:"params"`
}

type PluginServer struct {
	Desc      PluginDescriptor
	OnTool    func(tool string, args map[string]any) (any, error)
	OnQuota   func(memberID string) (map[string]any, error)
	OnHook    func(hookPoint string, payload map[string]any) (map[string]any, error)
	OnVerify  func(artifact map[string]any, state map[string]any) (map[string]any, error)
}

func (s *PluginServer) ServeStream(r io.Reader, w io.Writer) error {
	scanner := bufio.NewScanner(r)
	scanner.Buffer(make([]byte, 64*1024), 4*1024*1024)
	enc := json.NewEncoder(w)
	for scanner.Scan() {
		var req rpcReq
		if err := json.Unmarshal(scanner.Bytes(), &req); err != nil {
			continue
		}
		var res any
		var callErr error
		switch req.Method {
		case "mocon.plugin.describe":
			res = s.Desc
		case "mocon.tool.invoke":
			if s.OnTool != nil {
				t, _ := req.Params["tool"].(string)
				a, _ := req.Params["arguments"].(map[string]any)
				res, callErr = s.OnTool(t, a)
			}
		case "mocon.quota.poll":
			if s.OnQuota != nil {
				m, _ := req.Params["member_id"].(string)
				res, callErr = s.OnQuota(m)
			}
		case "mocon.hook.intercept":
			if s.OnHook != nil {
				hp, _ := req.Params["hook_point"].(string)
				pl, _ := req.Params["payload"].(map[string]any)
				res, callErr = s.OnHook(hp, pl)
			}
		case "mocon.verifier.evaluate":
			if s.OnVerify != nil {
				art, _ := req.Params["artifact"].(map[string]any)
				st, _ := req.Params["scoped_state"].(map[string]any)
				res, callErr = s.OnVerify(art, st)
			}
		default:
			callErr = fmt.Errorf("unsupported RPC method: %s", req.Method)
		}
		if callErr != nil {
			_ = enc.Encode(map[string]any{
				"jsonrpc": "2.0",
				"id":      req.ID,
				"error":   map[string]any{"code": -32000, "message": callErr.Error()},
			})
		} else {
			_ = enc.Encode(map[string]any{"jsonrpc": "2.0", "id": req.ID, "result": res})
		}
	}
	return scanner.Err()
}

func (s *PluginServer) ServeStdio() error {
	return s.ServeStream(os.Stdin, os.Stdout)
}
"#
}
