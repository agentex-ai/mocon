//! Headless Coding-Agent Harness CLI wrapper (`mocon --harness-run`).
//!
//! Delegates to `mocon_harness::cli` while providing fallback access to desktop Mocon's
//! configured `models.toml`, installed model plugins, and Keyring credentials.

use anyhow::{Context, Result};
use std::{ffi::OsString, path::Path};

#[allow(unused_imports)]
pub use mocon_harness::cli::{
    HarnessReport, HarnessRunOptions, run_coding_harness, run_coding_harness_with_options,
    run_coding_harness_with_verify,
};

pub fn launch(args: impl Iterator<Item = OsString>, data_root: Option<&Path>) -> Result<()> {
    let loader = || {
        let root = data_root.context(
            "未配置模型连接参数（--provider-url / OPENAI_API_KEY / ANTHROPIC_API_KEY），也找不到 Mocon 数据目录",
        )?;
        let installed = crate::plugins::load(&root.join("plugins"));
        let (_, loaded) = crate::plugins::read_models(root, &installed.models);
        loaded?.context("未找到可用的模型路由配置（models.toml 或模型接入插件）")
    };
    mocon_harness::cli::launch_with_fallback(args, Some(&loader))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, routing::post};
    use mocon_harness::coding::CodingHarnessConfig;
    use model_gateway::{Config as GatewayConfig, Gateway};
    use serde_json::{Value, json};
    use std::{
        fs,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
    };
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn coding_harness_solves_workspace_bug_with_parallel_reads_and_shell_verification() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("math.txt"),
            "result = 2 - 2\n",
        )
        .unwrap();

        let step = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    |State(step): State<Arc<AtomicUsize>>, Json(_body): Json<Value>| async move {
                        let current = step.fetch_add(1, Ordering::SeqCst);
                        let sse = match current {
                            0 => {
                                // Parallel read-only batch: list_dir + read_file
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","type":"function","function":{"name":"list_dir","arguments":"{}"}}]}}]});
                                let d2 = json!({"choices":[{"delta":{"tool_calls":[{"index":1,"id":"c2","type":"function","function":{"name":"read_file","arguments":"{\"path\":\"math.txt\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":100,"completion_tokens":20,"total_tokens":120}});
                                format!("data: {d1}\n\ndata: {d2}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            1 => {
                                // Mutating edit_file
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c3","type":"function","function":{"name":"edit_file","arguments":"{\"path\":\"math.txt\",\"old_text\":\"2 - 2\",\"new_text\":\"2 + 2\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":140,"completion_tokens":25,"total_tokens":165}});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            2 => {
                                // Shell verification
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c4","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo verified\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":180,"completion_tokens":15,"total_tokens":195}});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            _ => {
                                let d1 = json!({"choices":[{"delta":{"content":"Fixed math.txt and verified."}}]});
                                let fin = json!({"choices":[{"finish_reason":"stop"}],"usage":{"prompt_tokens":200,"completion_tokens":10,"total_tokens":210}});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                        };
                        ([("content-type", "text/event-stream")], sse)
                    },
                ),
            )
            .with_state(step);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let report = run_coding_harness(
            &gateway,
            "mock",
            "Fix math.txt so it adds instead of subtracts.",
            CodingHarnessConfig::new(dir.path().to_path_buf()),
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "completed");
        assert_eq!(report.rounds, 4);
        assert_eq!(report.tool_calls, 4);
        assert_eq!(report.total_tokens, 690);
        assert_eq!(report.final_answer, "Fixed math.txt and verified.");
        assert_eq!(
            fs::read_to_string(dir.path().join("math.txt")).unwrap(),
            "result = 2 + 2\n"
        );
    }

    #[tokio::test]
    async fn post_edit_verification_guard_nudges_once_when_shell_was_skipped() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("val.txt"), "old\n").unwrap();

        let step = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    |State(step): State<Arc<AtomicUsize>>, Json(_body): Json<Value>| async move {
                        let current = step.fetch_add(1, Ordering::SeqCst);
                        let sse = match current {
                            0 => {
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"e1","type":"function","function":{"name":"edit_file","arguments":"{\"path\":\"val.txt\",\"old_text\":\"old\",\"new_text\":\"new\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            1 => {
                                // Model tries to stop immediately without running exec_shell -> should be nudged!
                                let d1 = json!({"choices":[{"delta":{"content":"Done without testing."}}]});
                                let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            2 => {
                                // Model responds to nudge by running exec_shell
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s1","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo checked\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            _ => {
                                let d1 = json!({"choices":[{"delta":{"content":"Verified after shell check."}}]});
                                let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                        };
                        ([("content-type", "text/event-stream")], sse)
                    },
                ),
            )
            .with_state(step);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let report = run_coding_harness(
            &gateway,
            "mock",
            "Update val.txt",
            CodingHarnessConfig::new(dir.path().to_path_buf()),
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "completed");
        assert_eq!(report.rounds, 4);
        assert_eq!(report.final_answer, "Verified after shell check.");
        assert!(report.messages.iter().any(|m| {
            m["content"]
                .as_str()
                .is_some_and(|t| t.contains("[Harness Verification]"))
        }));
    }

    #[tokio::test]
    async fn verify_cmd_goal_mode_repairs_failure_and_completes_on_pass() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("flag.txt"), "bad").unwrap();

        let step = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    |State(step): State<Arc<AtomicUsize>>, Json(_body): Json<Value>| async move {
                        let current = step.fetch_add(1, Ordering::SeqCst);
                        let sse = match current {
                            0 => {
                                // Model tries to finish before flag.txt is fixed -> OutcomeGate fails!
                                let d1 = json!({"choices":[{"delta":{"content":"Attempt 1 done."}}]});
                                let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            1 => {
                                // Model fixes flag.txt after seeing OutcomeGate failure
                                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"w1","type":"function","function":{"name":"write_file","arguments":"{\"path\":\"flag.txt\",\"content\":\"good\"}"}}]}}]});
                                let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                            _ => {
                                let d1 = json!({"choices":[{"delta":{"content":"Repaired and passed gate."}}]});
                                let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                            }
                        };
                        ([("content-type", "text/event-stream")], sse)
                    },
                ),
            )
            .with_state(step);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let verify_cmd = if cfg!(windows) {
            "if ((Get-Content flag.txt -Raw).Trim() -ne 'good') { exit 1 }"
        } else {
            "test \"$(cat flag.txt)\" = good"
        };
        let report = run_coding_harness_with_verify(
            &gateway,
            "mock",
            "Make flag.txt contain good",
            CodingHarnessConfig::new(dir.path().to_path_buf()),
            Some(verify_cmd),
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "completed");
        assert_eq!(report.verification_passed, Some(true));
        assert_eq!(report.final_answer, "Repaired and passed gate.");
        assert_eq!(fs::read_to_string(dir.path().join("flag.txt")).unwrap(), "good");
    }

    #[tokio::test]
    async fn independent_critic_catches_premature_completion_and_triggers_revision() {
        let dir = tempfile::tempdir().unwrap();
        let step = Arc::new(AtomicUsize::new(0));
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    |State(step): State<Arc<AtomicUsize>>, Json(body): Json<Value>| async move {
                        let current = step.fetch_add(1, Ordering::SeqCst);
                        let is_critic = body.get("tools").is_none();
                        let sse = if is_critic {
                            let d1 = json!({"choices":[{"delta":{"content":"```json\n{\"verdict\":\"revise\",\"missing\":[\"Create extra.txt as requested\"]}\n```"}}]});
                            let fin = json!({"choices":[{"finish_reason":"stop"}],"usage":{"prompt_tokens":50,"completion_tokens":15,"total_tokens":65}});
                            format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                        } else {
                            match current {
                                0 => {
                                    let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s1","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo step1\"}"}}]}}]});
                                    let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                1 => {
                                    let d1 = json!({"choices":[{"delta":{"content":"Done prematurely."}}]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                3 => {
                                    let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"w1","type":"function","function":{"name":"write_file","arguments":"{\"path\":\"extra.txt\",\"content\":\"ok\"}"}}]}}]});
                                    let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                4 => {
                                    let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s2","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo verified\"}"}}]}}]});
                                    let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                _ => {
                                    let d1 = json!({"choices":[{"delta":{"content":"Created extra.txt and verified."}}]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                            }
                        };
                        ([("content-type", "text/event-stream")], sse)
                    },
                ),
            )
            .with_state(step);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let mut cfg = CodingHarnessConfig::new(dir.path().to_path_buf());
        let report = run_coding_harness_with_options(
            &gateway,
            "mock",
            "Create extra.txt with ok",
            &mut cfg,
            HarnessRunOptions {
                enable_critic: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "completed");
        assert_eq!(report.critic_verdict.as_deref(), Some("revise"));
        assert_eq!(report.critic_revisions, 1);
        assert_eq!(report.final_answer, "Created extra.txt and verified.");
        assert_eq!(fs::read_to_string(dir.path().join("extra.txt")).unwrap(), "ok");
        assert!(report.messages.iter().any(|m| {
            m["content"]
                .as_str()
                .is_some_and(|t| t.contains("[Independent Verification Audit]"))
        }));
    }

    #[tokio::test]
    async fn reasoning_sandwich_routes_plan_model_and_effort_to_round_one_and_critic() {
        let dir = tempfile::tempdir().unwrap();
        let seen = Arc::new(tokio::sync::Mutex::new(Vec::<(String, Option<String>, bool)>::new()));
        let seen_clone = seen.clone();
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    move |Json(body): Json<Value>| {
                        let seen = seen_clone.clone();
                        async move {
                            let model = body["model"].as_str().unwrap_or_default().to_owned();
                            let effort = body["reasoning_effort"].as_str().map(str::to_owned);
                            let has_tools = body.get("tools").is_some();
                            let idx = {
                                let mut guard = seen.lock().await;
                                let n = guard.len();
                                guard.push((model, effort, has_tools));
                                n
                            };
                            let sse = match idx {
                                0 => {
                                    let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s1","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo ok\"}"}}]}}]});
                                    let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                1 => {
                                    let d1 = json!({"choices":[{"delta":{"content":"All done."}}]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                _ => {
                                    let d1 = json!({"choices":[{"delta":{"content":"{\"verdict\":\"pass\",\"missing\":[]}"}}]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                            };
                            ([("content-type", "text/event-stream")], sse)
                        }
                    },
                ),
            );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"fast\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nfast = [{{ provider = \"mock\", model = \"fast-coder\", tools = true }}]\nplan = [{{ provider = \"mock\", model = \"plan-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let mut cfg = CodingHarnessConfig::new(dir.path().to_path_buf());
        let report = run_coding_harness_with_options(
            &gateway,
            "fast",
            "Run echo ok",
            &mut cfg,
            HarnessRunOptions {
                plan_model: Some("plan"),
                reasoning_effort: Some("high"),
                enable_critic: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();

        server.abort();

        let recorded = seen.lock().await;
        assert_eq!(recorded.len(), 3);
        // Round 1: plan model + high effort + tools
        assert_eq!(recorded[0], ("plan-coder".into(), Some("high".into()), true));
        // Round 2: fast execution model + default effort + tools
        assert_eq!(recorded[1], ("fast-coder".into(), None, true));
        // Independent Critic: plan model + high effort + clean context (no tools)
        assert_eq!(recorded[2], ("plan-coder".into(), Some("high".into()), false));
        assert_eq!(report.plan_model.as_deref(), Some("plan-coder"));
        assert_eq!(report.reasoning_effort.as_deref(), Some("high"));
        assert_eq!(report.critic_verdict.as_deref(), Some("pass"));
        assert_eq!(report.critic_revisions, 0);
    }

    #[tokio::test]
    async fn stdio_sidecar_catches_premature_stop_and_bypasses_critic_on_confident_pass() {
        let dir = tempfile::tempdir().unwrap();
        let sidecar_script = dir.path().join("mock_sidecar.py");
        fs::write(
            &sidecar_script,
            "import json, sys\nfor line in sys.stdin:\n    req = json.loads(line)\n    text = req.get('text', '')\n    if 'TODO' in text:\n        out = {'label': 'incomplete_or_deflecting', 'confidence': 0.93, 'should_continue': True, 'needs_escalation': False, 'reason': 'draft still has TODO'}\n    else:\n        out = {'label': 'complete_and_verified', 'confidence': 0.94, 'should_continue': False, 'needs_escalation': False}\n    sys.stdout.write(json.dumps(out) + '\\n')\n    sys.stdout.flush()\n",
        )
        .unwrap();

        let step = Arc::new(AtomicUsize::new(0));
        let critic_calls = Arc::new(AtomicUsize::new(0));
        let critic_calls_clone = critic_calls.clone();
        let app = Router::new()
            .route(
                "/v1/chat/completions",
                post(
                    move |State(step): State<Arc<AtomicUsize>>, Json(body): Json<Value>| {
                        let critic_calls = critic_calls_clone.clone();
                        async move {
                            if body.get("tools").is_none() {
                                critic_calls.fetch_add(1, Ordering::SeqCst);
                            }
                            let current = step.fetch_add(1, Ordering::SeqCst);
                            let sse = match current {
                                0 => {
                                    let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s1","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo init\"}"}}]}}]});
                                    let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                1 => {
                                    let d1 = json!({"choices":[{"delta":{"content":"TODO: still need to finish"}} ]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                                _ => {
                                    let d1 = json!({"choices":[{"delta":{"content":"All verified and complete."}}]});
                                    let fin = json!({"choices":[{"finish_reason":"stop"}]});
                                    format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n")
                                }
                            };
                            ([("content-type", "text/event-stream")], sse)
                        }
                    },
                ),
            )
            .with_state(step);

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let sidecar_cmd = format!("python \"{}\"", sidecar_script.display());
        let mut cfg = CodingHarnessConfig::new(dir.path().to_path_buf());
        let report = run_coding_harness_with_options(
            &gateway,
            "mock",
            "Verify workspace",
            &mut cfg,
            HarnessRunOptions {
                advisor_cmd: Some(&sidecar_cmd),
                enable_critic: true,
                ..Default::default()
            },
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "completed");
        assert_eq!(report.rounds, 3);
        assert_eq!(report.final_answer, "All verified and complete.");
        // First stop was caught by stdio sidecar, second stop bypassed System-2 LLM Critic!
        assert!(report.messages.iter().any(|m| {
            m["content"]
                .as_str()
                .is_some_and(|t| t.contains("[SonicDecision-Nano Check]"))
        }));
        assert_eq!(report.critic_verdict.as_deref(), Some("sidecar_pass"));
        assert_eq!(critic_calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn time_budget_warns_and_exits_cleanly_before_hard_kill() {
        let dir = tempfile::tempdir().unwrap();
        let app = Router::new().route(
            "/v1/chat/completions",
            post(|Json(_body): Json<Value>| async move {
                let d1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"s1","type":"function","function":{"name":"exec_shell","arguments":"{\"command\":\"echo tick\"}"}}]}}]});
                let fin = json!({"choices":[{"finish_reason":"tool_calls"}]});
                let sse = format!("data: {d1}\n\ndata: {fin}\n\ndata: [DONE]\n\n");
                tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                ([("content-type", "text/event-stream")], sse)
            }),
        );

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let toml_src = format!(
            "default_route = \"mock\"\n[providers.mock]\nbase_url = \"http://{addr}/v1\"\n[routes]\nmock = [{{ provider = \"mock\", model = \"mock-coder\", tools = true }}]\n"
        );
        let gateway = Gateway::new(GatewayConfig::parse(&toml_src).unwrap().without_usage()).unwrap();
        let mut cfg = CodingHarnessConfig::new(dir.path().to_path_buf());
        let report = run_coding_harness_with_options(
            &gateway,
            "mock",
            "Loop until time budget",
            &mut cfg,
            HarnessRunOptions {
                timeout_secs: Some(1),
                enable_critic: false,
                ..Default::default()
            },
        )
        .await
        .unwrap();

        server.abort();

        assert_eq!(report.status, "time_budget_reached");
        assert!(report.rounds >= 1 && report.rounds <= 3);
        assert!(report.messages.iter().any(|m| {
            m["content"]
                .as_str()
                .is_some_and(|t| t.contains("[Harness Time Budget Warning]"))
        }));
    }
}
