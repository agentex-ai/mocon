use super::{McpServer, valid_name};
use crate::plugins::{Workflow, WorkflowKind, plugin_file, valid_plugin_id, web_search};
use anyhow::{Result, ensure};
use model_gateway::Gateway;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
    hash::{Hash, Hasher},
    path::Path,
    pin::Pin,
    sync::Arc,
    time::Duration,
};

pub(super) const EXTENSION: &str = "io.github.agentex-ai/host-capabilities";
pub(super) const DENIED: i32 = -32041;
pub(super) const TIMEOUT: i32 = -32042;
pub(super) const UNAVAILABLE: i32 = -32043;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    version: u8,
    grants: Vec<Grant>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    caller: String,
    peer: String,
    tool: String,
    kind: String,
    bounds: Option<Bounds>,
}

#[derive(Clone, Hash, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_cost_microusd: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u64>,
}

#[derive(Clone, Hash)]
pub(super) struct Broker {
    peers: Vec<Peer>,
}

#[derive(Clone, Hash)]
struct Peer {
    id: String,
    kind: String,
    tool: String,
    target: Target,
    bounds: Option<Bounds>,
}

#[derive(Clone, Hash)]
enum Target {
    Mcp(McpServer),
    Browser(Arc<web_query::Renderer>),
    Model,
    WebSearch,
    Search(McpServer),
}

pub(in crate::plugins) fn attach(
    root: &Path,
    workflows: &mut [Workflow],
    renderer: Option<&Arc<web_query::Renderer>>,
) -> Result<()> {
    let Some(path) = root.parent().map(|root| root.join("mcp-grants.toml")) else {
        return Ok(());
    };
    if !path.try_exists()? {
        return Ok(());
    }
    let input = plugin_file(&path, 16 * 1024)?;
    let settings: Settings = toml::from_str(std::str::from_utf8(&input)?)?;
    ensure!(
        settings.version == 1 && settings.grants.len() <= 64,
        "MCP 能力授权版本或数量无效"
    );
    let installed: BTreeMap<_, _> = workflows
        .iter()
        .filter_map(|workflow| Some((workflow.id.clone(), workflow.mcp_server.clone()?)))
        .collect();
    let web_search = workflows
        .iter()
        .find(|workflow| workflow.kind == WorkflowKind::WebLookup)
        .map(|workflow| {
            workflow
                .web_search
                .clone()
                .map_or(Target::WebSearch, Target::Search)
        });
    let mut grants: BTreeMap<String, Vec<Peer>> = BTreeMap::new();
    let mut unique = BTreeSet::new();
    for grant in settings.grants {
        ensure!(
            valid_plugin_id(&grant.caller)
                && valid_plugin_id(&grant.peer)
                && grant.caller != grant.peer
                && (valid_name(&grant.tool)
                    || grant.peer == "mocon-model"
                        && grant.tool.split_once('/').is_some_and(|(plugin, model)| {
                            valid_plugin_id(plugin) && valid_name(model)
                        }))
                && matches!(
                    grant.kind.as_str(),
                    "search" | "browser" | "browser-session" | "reader" | "model" | "crawl"
                )
                && grant.bounds.as_ref().is_none_or(
                    |bounds| bounds.max_cost_microusd.is_some() || bounds.max_tokens.is_some()
                ),
            "MCP 能力授权无效"
        );
        ensure!(
            unique.insert((grant.caller.clone(), grant.peer.clone(), grant.tool.clone())),
            "MCP 能力授权重复"
        );
        let target = match grant.peer.as_str() {
            "mocon-web-render" => {
                ensure!(
                    grant.kind == "browser" && grant.tool == "render",
                    "MCP 网页渲染授权无效"
                );
                renderer.cloned().map(Target::Browser)
            }
            "mocon-model" => {
                ensure!(grant.kind == "model", "MCP 模型路由授权无效");
                Some(Target::Model)
            }
            "mocon-web-search" => {
                ensure!(
                    grant.kind == "search" && grant.tool == "search",
                    "MCP 网页搜索授权无效"
                );
                web_search.clone()
            }
            _ => installed
                .get(&grant.peer)
                .filter(|server| server.tools().contains(&grant.tool))
                .cloned()
                .map(Target::Mcp),
        };
        if let Some(target) = target {
            let peers = grants.entry(grant.caller).or_default();
            ensure!(peers.len() < 8, "一个 MCP 工作流最多可调用八项已授权能力");
            peers.push(Peer {
                id: format!("{}/{}", grant.peer, grant.tool),
                tool: grant.tool,
                kind: grant.kind,
                target,
                bounds: grant.bounds,
            });
        }
    }
    for workflow in workflows {
        if let Some(server) = &mut workflow.mcp_server
            && let Some(peers) = grants.remove(&workflow.id)
        {
            server.set_broker(Arc::new(Broker { peers }));
        }
    }
    Ok(())
}

impl Broker {
    pub(super) fn hash_routes(&self, gateway: &Gateway, hash: &mut impl Hasher) {
        for peer in &self.peers {
            if matches!(peer.target, Target::Model) {
                gateway.route_scope(&peer.tool).hash(hash);
            }
        }
    }

    pub(super) fn handle<'a>(
        &'a self,
        gateway: Option<&'a Gateway>,
        method: &'a str,
        params: &'a Value,
    ) -> Pin<Box<dyn Future<Output = Result<Value, i32>> + Send + 'a>> {
        Box::pin(self.handle_request(gateway, method, params))
    }

    async fn handle_request(
        &self,
        gateway: Option<&Gateway>,
        method: &str,
        params: &Value,
    ) -> Result<Value, i32> {
        let offered = |peer: &&Peer| match &peer.target {
            Target::Model => gateway.is_some_and(|gateway| gateway.can_chat(&peer.tool, false)),
            Target::WebSearch => web_query::search_available(),
            Target::Search(server) => web_search::available(Some(server)),
            _ => true,
        };
        if method == "agentex/capabilities/list"
            && params.as_object().is_some_and(|args| args.is_empty())
        {
            return Ok(
                json!({"capabilities":self.peers.iter().filter(offered).map(|peer| {
                let mut entry = json!({"id":peer.id,"kind":peer.kind});
                if let Some(bounds) = &peer.bounds {
                    entry["bounds"] = json!(bounds);
                }
                entry
            }).collect::<Vec<_>>()}),
            );
        }
        if method != "agentex/capabilities/call" {
            return Err(DENIED);
        }
        let id = params["id"].as_str().ok_or(DENIED)?;
        let peer = self.peers.iter().find(|peer| peer.id == id).ok_or(DENIED)?;
        if !offered(&peer) {
            return Err(UNAVAILABLE);
        }
        let args = &params["arguments"];
        if !valid_arguments(&peer.kind, args) {
            return Err(DENIED);
        }
        let budget = if peer.kind == "browser-session" {
            // Keep the host bound aligned with the explicitly validated
            // browser timeout, with a small allowance for transport cleanup.
            let requested = args
                .get("timeout_ms")
                .and_then(Value::as_u64)
                .map(|milliseconds| milliseconds.div_ceil(1_000) + 2)
                .unwrap_or(18);
            Duration::from_secs(requested.min(302))
        } else {
            Duration::from_secs(
                if matches!(peer.kind.as_str(), "browser" | "reader" | "crawl")
                    || matches!(peer.target, Target::Model)
                {
                    18
                } else {
                    6
                },
            )
        };
        let operation = async {
            match &peer.target {
                Target::Mcp(server) => {
                    let mcp_timeout = if peer.kind == "browser-session" {
                        budget
                    } else {
                        Duration::from_secs(20)
                    };
                    let mut session = server.connect(mcp_timeout).await?;
                    session
                        .call_prepared(&peer.tool, args, mcp_timeout, false)
                        .await
                }
                Target::Browser(renderer) => {
                    let (data, _) =
                        web_query::lookup(json!({"url":args["url"],"render":true}), Some(renderer))
                            .await?;
                    Ok(data)
                }
                Target::Model => {
                    crate::run::synthesize_public_evidence(
                        gateway.expect("checked above"),
                        &peer.tool,
                        args,
                    )
                    .await
                }
                Target::WebSearch | Target::Search(_) => {
                    let server = match &peer.target {
                        Target::Search(server) => Some(server),
                        _ => None,
                    };
                    let (mut data, _) = web_search::lookup(
                        server,
                        json!({"query":args["query"]}),
                        None,
                        false,
                        false,
                    )
                    .await?;
                    if let Some(results) = data["results"].as_array_mut() {
                        results.truncate(args["limit"].as_u64().unwrap_or(0) as usize);
                    }
                    Ok(data)
                }
            }
        };
        let result = tokio::time::timeout(budget, operation)
            .await
            .map_err(|_| TIMEOUT)?
            .map_err(|_| UNAVAILABLE)?;
        let result_limit = if peer.kind == "browser-session" {
            4 * 1024 * 1024
        } else {
            48 * 1024
        };
        if !result.is_object()
            || serde_json::to_vec(&result).map_or(true, |bytes| bytes.len() > result_limit)
        {
            return Err(UNAVAILABLE);
        }
        Ok(result)
    }
}

fn valid_arguments(kind: &str, args: &Value) -> bool {
    let Some(args) = args.as_object() else {
        return false;
    };
    let text = |name, maximum| {
        args.get(name)
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty() && text.len() <= maximum)
    };
    match kind {
        "search" => {
            args.len() == 3
                && text("query", 2_000).is_some()
                && text("locale", 5).is_some()
                && args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .is_some_and(|n| (1..=10).contains(&n))
        }
        "browser" | "reader" => {
            args.len() == 1
                && text("url", 2_048).is_some_and(|url| web_query::public_url(url).is_ok())
        }
        "browser-session" => {
            let allowed = [
                "action",
                "session_id",
                "browser_target_id",
                "target_node_id",
                "url",
                "profile_id",
                "engine",
                "command",
                "timeout_ms",
            ];
            let reference = |name| {
                args.get(name).is_none_or(|value| {
                    value.as_str().is_some_and(|value| {
                        !value.trim().is_empty()
                            && value == value.trim()
                            && value.len() <= 128
                            && !value.bytes().any(|byte| matches!(byte, b'\r' | b'\n'))
                    })
                })
            };
            let action = text("action", 16);
            let action = action.as_deref();
            let session_id = args.get("session_id").and_then(Value::as_str);
            let browser_target_id = args.get("browser_target_id").and_then(Value::as_str);
            let scoped = session_id.or(browser_target_id).is_some();
            let stateful = matches!(
                action,
                Some(
                    "get"
                        | "snapshot"
                        | "screenshot"
                        | "monitor"
                        | "execute"
                        | "close"
                        | "handoff"
                        | "takeover"
                        | "transfer"
                )
            );
            let command_ok = args.get("command").is_none_or(|command| {
                command.is_object()
                    && serde_json::to_vec(command).is_ok_and(|bytes| bytes.len() <= 16 * 1024)
            });
            let navigate_ok = action != Some("navigate")
                || args
                    .get("url")
                    .and_then(Value::as_str)
                    .is_some_and(|url| !url.trim().is_empty());
            let execute_ok =
                action != Some("execute") || args.get("command").is_some_and(Value::is_object);
            let command_scope_ok = args.get("command").is_none_or(|_| {
                matches!(
                    action,
                    Some("execute" | "handoff" | "takeover" | "transfer")
                )
            });
            let profile_scope_ok = args
                .get("profile_id")
                .is_none_or(|_| action == Some("create"));
            let node_scope_ok = args
                .get("target_node_id")
                .is_none_or(|_| matches!(action, Some("handoff" | "takeover" | "transfer")));
            let engine_scope_ok = args.get("engine").is_none_or(|_| {
                matches!(action, Some("create" | "navigate"))
                    && !(action == Some("navigate") && scoped)
            });
            args.keys().all(|key| allowed.contains(&key.as_str()))
                && matches!(
                    action,
                    Some(
                        "list"
                            | "get"
                            | "create"
                            | "navigate"
                            | "snapshot"
                            | "screenshot"
                            | "monitor"
                            | "execute"
                            | "close"
                            | "handoff"
                            | "takeover"
                            | "transfer"
                    )
                )
                && reference("session_id")
                && reference("browser_target_id")
                && reference("target_node_id")
                && reference("profile_id")
                && args
                    .get("session_id")
                    .zip(args.get("browser_target_id"))
                    .is_none_or(|(session, target)| session == target)
                && args.get("url").is_none_or(|value| {
                    value
                        .as_str()
                        .is_some_and(|url| web_query::public_url(url).is_ok())
                })
                && args.get("engine").is_none_or(|value| {
                    matches!(
                        value.as_str(),
                        Some("lightpanda" | "chromium_managed" | "chromium_relay")
                    )
                })
                && args.get("timeout_ms").is_none_or(|value| {
                    value
                        .as_u64()
                        .is_some_and(|timeout| (1_000..=300_000).contains(&timeout))
                })
                && command_ok
                && navigate_ok
                && execute_ok
                && command_scope_ok
                && profile_scope_ok
                && node_scope_ok
                && engine_scope_ok
                && (!stateful || scoped)
        }
        "crawl" => {
            let base = text("url", 2_048).is_some_and(|url| web_query::public_url(url).is_ok())
                && text("request_id", 32).is_some_and(|id| {
                    id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
                });
            base && match text("action", 6) {
                Some("start") => {
                    args.len() == 5
                        && args
                            .get("max_pages")
                            .and_then(Value::as_u64)
                            .is_some_and(|pages| (1..=10).contains(&pages))
                        && args
                            .get("max_depth")
                            .and_then(Value::as_u64)
                            .is_some_and(|depth| depth <= 4)
                }
                Some("status" | "cancel") => {
                    args.len() == 3
                        || args.len() == 4
                            && text("provider_job_id", 128).is_some_and(|id| {
                                id.bytes().all(|byte| {
                                    byte.is_ascii_alphanumeric() || b"-_.".contains(&byte)
                                })
                            })
                }
                _ => false,
            }
        }
        "model" => {
            args.len() == 2
                && text("query", 2_000).is_some()
                && args
                    .get("evidence")
                    .and_then(Value::as_array)
                    .is_some_and(|excerpts| {
                        (1..=8).contains(&excerpts.len())
                            && excerpts.iter().enumerate().all(|(i, excerpt)| {
                                excerpt.as_object().is_some_and(|item| item.len() == 3)
                                    && excerpt["index"].as_u64() == Some(i as u64 + 1)
                                    && excerpt["text"]
                                        .as_str()
                                        .is_some_and(|text| (1..=1_200).contains(&text.len()))
                                    && excerpt["citation_url"]
                                        .as_str()
                                        .is_some_and(|url| web_query::public_url(url).is_ok())
                            })
                    })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_session_arguments_keep_host_boundaries() {
        assert!(valid_arguments(
            "browser-session",
            &json!({
                "action":"create",
                "profile_id":"private",
                "engine":"chromium_managed",
                "timeout_ms":30_000
            })
        ));
        assert!(valid_arguments(
            "browser-session",
            &json!({
                "action":"execute",
                "session_id":"tab-1",
                "command":{"type":"click","params":{"selector":"#continue"}}
            })
        ));
        assert!(valid_arguments(
            "browser-session",
            &json!({
                "action":"navigate",
                "url":"https://example.org",
                "engine":"chromium_relay",
                "timeout_ms":300_000
            })
        ));
        assert!(!valid_arguments(
            "browser-session",
            &json!({"action":"get","session_id":"tab-1","unknown":"value"})
        ));
        assert!(!valid_arguments(
            "browser-session",
            &json!({
                "action":"navigate",
                "session_id":"tab-1",
                "url":"https://example.org",
                "engine":"chromium_relay"
            })
        ));
        assert!(!valid_arguments(
            "browser-session",
            &json!({"action":"close"})
        ));
    }
}
