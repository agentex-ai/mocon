//! Headless Coding-Agent Harness CLI (`mocon --harness-run`).
//!
//! Designed for Harbor / Terminal-Bench / SWE-bench evaluations and local autonomous coding runs.
//! Reuses `model-gateway` (including Anthropic Prompt Caching, multi-protocol translation, and
//! usage accounting) together with `mocon-harness::coding` workspace tools, parallel read-only
//! dispatch, active trajectory compaction, and stagnation detection.

use anyhow::{Context, Result, bail, ensure};
use futures_util::future::join_all;
use mocon_harness::coding::{
    AdaptiveStrategy, CodingHarnessConfig, CodingWorkspace, ModelTier, SonicDecisionVerdict,
    StagnationAction, StagnationTracker, coding_tool_definitions, compact_trajectory,
    is_readonly_tool,
};
use model_gateway::{
    Config as GatewayConfig, Gateway, ModelOutputLength, ToolCall, read_chat_completion,
    response_body,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const STREAM_PROGRESS_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HarnessReport {
    pub status: String,
    pub model: String,
    pub initial_tier: ModelTier,
    pub effective_tier: ModelTier,
    pub tier_downgraded: bool,
    pub workspace: String,
    pub rounds: usize,
    pub tool_calls: usize,
    pub compactions: usize,
    pub verification_passed: Option<bool>,
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub elapsed_ms: u64,
    pub final_answer: String,
    pub messages: Vec<Value>,
}

struct CliArgs {
    prompt: String,
    workspace: PathBuf,
    model: Option<String>,
    provider_url: Option<String>,
    protocol: Option<String>,
    api_key_env: Option<String>,
    tier: Option<ModelTier>,
    advisor_url: Option<String>,
    verify_cmd: Option<String>,
    max_rounds: usize,
    max_tools: usize,
    trajectory_path: Option<PathBuf>,
    json_stdout: bool,
}

fn usage() -> &'static str {
    "用法：mocon --harness-run (--prompt <文本|-> | --prompt-file <路径>) [--workspace <目录>] [--model <模型>] [--provider-url <URL>] [--protocol openai-chat|openai-responses|anthropic-messages|gemini] [--api-key-env <ENV>] [--tier frontier|standard|compact] [--advisor-url <SonicDecisionNanoURL>] [--verify-cmd <验收命令>] [--max-rounds <N>] [--max-tools <N>] [--trajectory <输出JSON>] [--json]"
}

fn parse_args(args: impl Iterator<Item = OsString>) -> Result<CliArgs> {
    let mut args = args.peekable();
    let mut prompt: Option<String> = None;
    let mut workspace = std::env::current_dir().context("无法获取当前工作目录")?;
    let mut model = std::env::var("MOCON_HARNESS_MODEL").ok();
    let mut provider_url = std::env::var("MOCON_HARNESS_BASE_URL").ok();
    let mut protocol = std::env::var("MOCON_HARNESS_PROTOCOL").ok();
    let mut api_key_env = std::env::var("MOCON_HARNESS_API_KEY_ENV").ok();
    let mut tier = std::env::var("MOCON_HARNESS_TIER")
        .ok()
        .and_then(|raw| ModelTier::parse(&raw));
    let mut advisor_url = std::env::var("MOCON_SONIC_DECISION_URL").ok();
    let mut verify_cmd = std::env::var("MOCON_HARNESS_VERIFY_CMD").ok();
    let mut max_rounds: usize = 96;
    let mut max_tools: usize = 240;
    let mut trajectory_path: Option<PathBuf> = None;
    let mut json_stdout = false;

    while let Some(flag) = args.next() {
        let flag = flag.to_string_lossy();
        match flag.as_ref() {
            "--prompt" | "-p" => {
                let raw = args.next().with_context(usage)?;
                let text = raw.to_string_lossy();
                if text == "-" {
                    let mut buf = String::new();
                    std::io::stdin()
                        .read_to_string(&mut buf)
                        .context("无法从标准输入读取任务提示")?;
                    prompt = Some(buf);
                } else {
                    prompt = Some(text.into_owned());
                }
            }
            "--prompt-file" => {
                let path = PathBuf::from(args.next().with_context(usage)?);
                let text = fs::read_to_string(&path)
                    .with_context(|| format!("无法读取提示文件：{}", path.display()))?;
                prompt = Some(text);
            }
            "--workspace" | "-w" => {
                workspace = PathBuf::from(args.next().with_context(usage)?);
            }
            "--model" | "-m" => {
                model = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--provider-url" => {
                provider_url = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--protocol" => {
                protocol = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--api-key-env" => {
                api_key_env = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--tier" => {
                let raw = args.next().with_context(usage)?;
                tier = Some(
                    ModelTier::parse(&raw.to_string_lossy())
                        .context("--tier 须为 frontier | standard | compact")?,
                );
            }
            "--advisor-url" => {
                advisor_url = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--verify-cmd" => {
                verify_cmd = Some(args.next().with_context(usage)?.to_string_lossy().into_owned());
            }
            "--max-rounds" => {
                let raw = args.next().with_context(usage)?;
                max_rounds = raw
                    .to_string_lossy()
                    .parse::<usize>()
                    .context("--max-rounds 须为正整数")?
                    .clamp(1, 256);
            }
            "--max-tools" => {
                let raw = args.next().with_context(usage)?;
                max_tools = raw
                    .to_string_lossy()
                    .parse::<usize>()
                    .context("--max-tools 须为正整数")?
                    .clamp(1, 512);
            }
            "--trajectory" => {
                trajectory_path = Some(PathBuf::from(args.next().with_context(usage)?));
            }
            "--json" => {
                json_stdout = true;
            }
            other => bail!("未知参数 {other}\n{}", usage()),
        }
    }

    let prompt = prompt
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .with_context(usage)?;

    Ok(CliArgs {
        prompt,
        workspace,
        model,
        provider_url,
        protocol,
        api_key_env,
        tier,
        advisor_url,
        verify_cmd,
        max_rounds,
        max_tools,
        trajectory_path,
        json_stdout,
    })
}

fn build_gateway_and_model(cli: &CliArgs, data_root: Option<&Path>) -> Result<(Gateway, String)> {
    // 1. Explicit provider URL or standard Harbor env vars -> zero-config in-memory Gateway.
    let inferred = if cli.provider_url.is_some() {
        Some((
            cli.provider_url.clone().unwrap(),
            cli.protocol.clone().unwrap_or_else(|| "openai-chat".into()),
            cli.api_key_env.clone(),
            cli.model.clone().unwrap_or_else(|| "default".into()),
        ))
    } else if std::env::var("ANTHROPIC_API_KEY").is_ok()
        && cli
            .protocol
            .as_deref()
            .is_none_or(|p| p == "anthropic-messages")
        && cli
            .model
            .as_deref()
            .is_none_or(|m| m.starts_with("claude"))
    {
        Some((
            std::env::var("ANTHROPIC_BASE_URL")
                .unwrap_or_else(|_| "https://api.anthropic.com/v1".into()),
            "anthropic-messages".into(),
            Some(cli.api_key_env.clone().unwrap_or_else(|| "ANTHROPIC_API_KEY".into())),
            cli.model
                .clone()
                .unwrap_or_else(|| "claude-sonnet-4-6".into()),
        ))
    } else if std::env::var("OPENAI_API_KEY").is_ok() || std::env::var("OPENAI_BASE_URL").is_ok() {
        Some((
            std::env::var("OPENAI_BASE_URL")
                .unwrap_or_else(|_| "https://api.openai.com/v1".into()),
            cli.protocol.clone().unwrap_or_else(|| "openai-chat".into()),
            cli.api_key_env.clone().or_else(|| {
                std::env::var("OPENAI_API_KEY")
                    .ok()
                    .map(|_| "OPENAI_API_KEY".into())
            }),
            cli.model.clone().unwrap_or_else(|| "gpt-4.1".into()),
        ))
    } else {
        None
    };

    if let Some((base_url, protocol, api_key_env, model_name)) = inferred {
        let mut toml_src = format!(
            "default_route = \"harness\"\n\n[providers.harness]\nbase_url = {:?}\nprotocol = {:?}\n",
            base_url, protocol
        );
        if let Some(env_name) = api_key_env {
            toml_src.push_str(&format!("api_key_env = {:?}\n", env_name));
        }
        toml_src.push_str(&format!(
            "\n[routes]\nharness = [{{ provider = \"harness\", model = {:?}, tools = true }}]\n",
            model_name
        ));
        let config = GatewayConfig::parse(&toml_src)?.without_usage();
        let gateway = Gateway::new(config)?;
        return Ok((gateway, "harness".into()));
    }

    // 2. Fallback to Mocon's configured models.toml + installed model plugins + Keyring credentials.
    let root = data_root.context("未配置 API 环境变量（OPENAI_API_KEY / ANTHROPIC_API_KEY / --provider-url），也找不到 Mocon 数据目录")?;
    let installed = crate::plugins::load(&root.join("plugins"));
    let (_, loaded) = crate::plugins::read_models(root, &installed.models);
    let gateway = loaded?.context("未找到可用的模型路由配置（models.toml 或模型接入插件）")?;
    let model = cli
        .model
        .clone()
        .unwrap_or_else(|| gateway.default_route().to_owned());
    Ok((gateway, model))
}

/// Calls an optional local SonicDecision-Nano HTTP endpoint with a strict 50ms timeout.
/// Silently returns `None` on timeout or error so System-1 never blocks or degrades System-2.
async fn query_sonic_advisor(
    client: &reqwest::Client,
    advisor_url: Option<&str>,
    check_kind: &str,
    text: &str,
) -> Option<SonicDecisionVerdict> {
    let url = advisor_url.filter(|u| !u.trim().is_empty())?;
    let payload = json!({
        "task": check_kind,
        "text": text,
    });
    let resp = tokio::time::timeout(
        Duration::from_millis(50),
        client.post(url).json(&payload).send(),
    )
    .await
    .ok()?
    .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: Value = tokio::time::timeout(Duration::from_millis(50), resp.json())
        .await
        .ok()?
        .ok()?;
    SonicDecisionVerdict::from_json(&body)
}

#[allow(dead_code)]
pub async fn run_coding_harness(
    gateway: &Gateway,
    model: &str,
    prompt: &str,
    config: CodingHarnessConfig,
) -> Result<HarnessReport> {
    run_coding_harness_with_verify(gateway, model, prompt, config, None).await
}

#[allow(dead_code)]
pub async fn run_coding_harness_with_verify(
    gateway: &Gateway,
    model: &str,
    prompt: &str,
    mut config: CodingHarnessConfig,
    verify_cmd: Option<&str>,
) -> Result<HarnessReport> {
    run_coding_harness_with_options(gateway, model, prompt, &mut config, verify_cmd, None, None).await
}

pub async fn run_coding_harness_with_options(
    gateway: &Gateway,
    model: &str,
    prompt: &str,
    config: &mut CodingHarnessConfig,
    verify_cmd: Option<&str>,
    explicit_tier: Option<ModelTier>,
    advisor_url: Option<&str>,
) -> Result<HarnessReport> {
    let started = Instant::now();
    // Resolve underlying target model name (if routed via alias) for accurate tier inference.
    let resolved_model_name = gateway
        .routes()
        .get(model)
        .and_then(|targets| targets.first())
        .map(|target| target.model.as_str())
        .unwrap_or(model);
    let initial_tier = explicit_tier.unwrap_or_else(|| ModelTier::infer(resolved_model_name));
    let mut adaptive = AdaptiveStrategy::new(initial_tier);
    let strategy = adaptive.current();
    config.max_tool_output_bytes = strategy.max_tool_output_bytes;
    config.compaction_threshold_bytes = strategy.compaction_threshold_bytes;
    config.max_consecutive_stagnation = strategy.max_consecutive_stagnation;

    let workspace = CodingWorkspace::new(config.clone())?;
    let tools = coding_tool_definitions();
    let preflight = workspace.preflight_snapshot();
    let initial_user_prompt = format!("{preflight}\n[Task]\n{prompt}");
    let mut messages = vec![
        json!({"role": "system", "content": strategy.system_prompt()}),
        json!({"role": "user", "content": initial_user_prompt}),
    ];
    let mut tracker = StagnationTracker::new(strategy.max_consecutive_stagnation);
    let mut rounds = 0usize;
    let mut tool_calls = 0usize;
    let mut compactions = 0usize;
    let mut input_tokens = 0u64;
    let mut cached_input_tokens = 0u64;
    let mut output_tokens = 0u64;
    let mut total_tokens = 0u64;
    let mut final_answer = String::new();
    let mut status = "completed".to_owned();
    let mut edited_since_last_shell = false;
    let mut verification_nudges_used = 0u32;
    let mut advisor_nudged = false;
    let mut verification_passed: Option<bool> = None;
    let advisor_client = reqwest::Client::builder().no_proxy().build().ok();

    while rounds < config.max_rounds {
        rounds += 1;
        compactions += compact_trajectory(
            &mut messages,
            adaptive.current().compaction_threshold_bytes,
        );

        let body = json!({
            "model": model,
            "messages": messages,
            "tools": tools,
            "max_tokens": 8192,
            "stream": true,
        });
        let mut completion = None;
        let mut last_err = None;
        let mut hit_output_length = false;
        for attempt in 0..5u32 {
            if attempt > 0 {
                // Backoff 3s, 6s, 12s, 24s to survive transient 502/429 and gateway cooldowns.
                let backoff = Duration::from_secs(3u64 << (attempt - 1).min(3));
                tokio::time::sleep(backoff).await;
            }
            let routed = match gateway
                .request_chat(body.clone(), false, None, |_| async { Ok(()) })
                .await
            {
                Ok(r) => r,
                Err(err) => {
                    let retryable = err.status == 429 || err.status >= 500 || err.status == 0;
                    last_err = Some(anyhow::anyhow!("{} (HTTP {})", err.message, err.status));
                    if retryable && attempt < 4 {
                        continue;
                    }
                    break;
                }
            };

            let response = routed.response;
            let protocol = routed.protocol;
            if !response.status().is_success() {
                let code = response.status();
                let detail = response_body(response, 8 * 1024)
                    .await
                    .ok()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
                    .unwrap_or_default();
                let retryable = code.as_u16() == 429 || code.is_server_error();
                last_err = Some(anyhow::anyhow!("模型返回 HTTP {code}: {detail}"));
                if retryable && attempt < 4 {
                    continue;
                }
                break;
            }

            match read_chat_completion(
                response,
                protocol,
                routed.usage,
                STREAM_PROGRESS_TIMEOUT,
                |_chunk| async { Ok(()) },
            )
            .await
            {
                Ok(done) => {
                    completion = Some(done);
                    break;
                }
                Err(err) if err.is::<ModelOutputLength>() => {
                    hit_output_length = true;
                    break;
                }
                Err(err) => {
                    last_err = Some(err);
                    if attempt < 4 {
                        continue;
                    }
                }
            }
        }
        if hit_output_length {
            if rounds < config.max_rounds {
                messages.push(json!({
                    "role": "user",
                    "content": "[Harness Output Limit] Your previous response was truncated at the max_tokens limit (finish_reason=length). Keep each response concise: write large files in smaller modules/chunks or use targeted `edit_file` changes."
                }));
                continue;
            }
            status = "max_rounds_reached".into();
            break;
        }
        let completion = match completion {
            Some(done) => done,
            None => {
                // Preserve partial trajectory & token accounting instead of dropping it on API error.
                status = "api_error".into();
                final_answer = last_err
                    .map(|e| format!("{e:#}"))
                    .unwrap_or_else(|| "模型调用失败".into());
                break;
            }
        };

        if let Some(usage) = completion.usage {
            if let Some(i) = usage.prompt_tokens {
                input_tokens = input_tokens.saturating_add(i);
            }
            if let Some(c) = usage.cached_tokens {
                cached_input_tokens = cached_input_tokens.saturating_add(c);
            }
            if let Some(o) = usage.completion_tokens {
                output_tokens = output_tokens.saturating_add(o);
            }
            if let Some(t) = usage.total_tokens {
                total_tokens = total_tokens.saturating_add(t);
            } else if let (Some(i), Some(o)) = (usage.prompt_tokens, usage.completion_tokens) {
                total_tokens = total_tokens.saturating_add(i.saturating_add(o));
            }
        }

        if completion.calls.is_empty() {
            let candidate_answer = completion.text.trim().to_owned();
            // Deterministic Goal-Mode OutcomeGate when `--verify-cmd` is configured.
            if let Some(cmd) = verify_cmd.filter(|c| !c.trim().is_empty()) {
                let outcome = workspace
                    .execute_tool("exec_shell", &json!({"command": cmd}))
                    .await;
                if outcome.ok {
                    verification_passed = Some(true);
                    final_answer = candidate_answer;
                    messages.push(json!({"role": "assistant", "content": final_answer}));
                    break;
                }
                verification_passed = Some(false);
                messages.push(json!({"role": "assistant", "content": candidate_answer}));
                if rounds < config.max_rounds {
                    messages.push(json!({
                        "role": "user",
                        "content": format!(
                            "[OutcomeGate Verification Failed]\nCommand `{cmd}` failed:\n{}\nFix the failure and verify before finishing.",
                            outcome.output
                        )
                    }));
                    edited_since_last_shell = false;
                    continue;
                }
                status = "verification_failed".into();
                final_answer = outcome.output;
                break;
            }
            // Post-edit verification guard: scales nudges with effective model tier.
            if edited_since_last_shell
                && verification_nudges_used < adaptive.current().max_verification_nudges
                && rounds < config.max_rounds
            {
                verification_nudges_used += 1;
                messages.push(json!({"role": "assistant", "content": candidate_answer}));
                messages.push(json!({
                    "role": "user",
                    "content": "[Harness Verification] You modified files since your last shell check. Run the relevant test or build command with `exec_shell` to verify your changes, then provide your final summary."
                }));
                continue;
            }
            // Optional System-1 SonicDecision-Nano check for premature/deflecting completion.
            if !advisor_nudged
                && rounds < config.max_rounds
                && let Some(client) = &advisor_client
                && let Some(verdict) =
                    query_sonic_advisor(client, advisor_url, "completion_check", &candidate_answer)
                        .await
                && verdict.should_continue
                && verdict.confidence >= 0.80
            {
                advisor_nudged = true;
                let detail = verdict
                    .reason
                    .unwrap_or_else(|| format!("classified as '{}'", verdict.label));
                messages.push(json!({"role": "assistant", "content": candidate_answer}));
                messages.push(json!({
                    "role": "user",
                    "content": format!(
                        "[SonicDecision-Nano Check] Your response looks incomplete ({detail}). Complete the required workspace changes and verify with `exec_shell` before finishing."
                    )
                }));
                continue;
            }
            final_answer = candidate_answer;
            messages.push(json!({"role": "assistant", "content": final_answer}));
            break;
        }

        let ordered_calls: Vec<ToolCall> = completion.calls.into_values().collect();
        ensure!(
            tool_calls + ordered_calls.len() <= config.max_tool_calls,
            "reached max_tool_calls limit ({})",
            config.max_tool_calls
        );

        let mut assistant_msg = json!({
            "role": "assistant",
            "content": completion.text,
            "tool_calls": ordered_calls.iter().map(ToolCall::as_message).collect::<Vec<_>>(),
        });
        if !completion.reasoning.is_empty() {
            assistant_msg["reasoning_content"] = json!(completion.reasoning);
        }
        messages.push(assistant_msg);

        // Execute consecutive read-only tool calls in parallel; mutating tools strictly serially.
        let mut idx = 0usize;
        let mut halted = false;
        while idx < ordered_calls.len() {
            if is_readonly_tool(&ordered_calls[idx].name) {
                let start = idx;
                while idx < ordered_calls.len() && is_readonly_tool(&ordered_calls[idx].name) {
                    idx += 1;
                }
                let slice = &ordered_calls[start..idx];
                let futures = slice.iter().map(|call| {
                    let ws = workspace.clone();
                    let name = call.name.clone();
                    let raw_args = call.arguments.clone();
                    async move {
                        let parsed = serde_json::from_str::<Value>(&raw_args);
                        match parsed {
                            Ok(val) => ws.execute_tool(&name, &val).await,
                            Err(err) => mocon_harness::coding::ToolOutcome {
                                ok: false,
                                output: format!("Invalid JSON arguments for {name}: {err}"),
                                exit_code: None,
                                truncated: false,
                            },
                        }
                    }
                });
                let outcomes = join_all(futures).await;
                for (call, outcome) in slice.iter().zip(outcomes) {
                    tool_calls += 1;
                    let mut content = outcome.output.clone();
                    if let Some(guardrail_note) = adaptive.observe_tool_outcome(&call.name, &outcome) {
                        content.push_str(&guardrail_note);
                    }
                    match tracker.record(&call.name, &call.arguments, &outcome) {
                        StagnationAction::Continue => {}
                        StagnationAction::Nudge(hint) => content.push_str(&hint),
                        StagnationAction::Halt(reason) => {
                            content.push_str(&format!("\n\n[Harness Halt] {reason}"));
                            status = "stagnation_halted".into();
                            final_answer = reason;
                            halted = true;
                        }
                    }
                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": call.id,
                        "content": content,
                    }));
                }
            } else {
                let call = &ordered_calls[idx];
                idx += 1;
                tool_calls += 1;
                let outcome = match serde_json::from_str::<Value>(&call.arguments) {
                    Ok(val) => workspace.execute_tool(&call.name, &val).await,
                    Err(err) => mocon_harness::coding::ToolOutcome {
                        ok: false,
                        output: format!("Invalid JSON arguments for {}: {err}", call.name),
                        exit_code: None,
                        truncated: false,
                    },
                };
                if call.name == "exec_shell" {
                    edited_since_last_shell = false;
                } else if outcome.ok && matches!(call.name.as_str(), "edit_file" | "write_file") {
                    edited_since_last_shell = true;
                }
                let mut content = outcome.output.clone();
                if let Some(guardrail_note) = adaptive.observe_tool_outcome(&call.name, &outcome) {
                    content.push_str(&guardrail_note);
                }
                match tracker.record(&call.name, &call.arguments, &outcome) {
                    StagnationAction::Continue => {}
                    StagnationAction::Nudge(hint) => content.push_str(&hint),
                    StagnationAction::Halt(reason) => {
                        content.push_str(&format!("\n\n[Harness Halt] {reason}"));
                        status = "stagnation_halted".into();
                        final_answer = reason;
                        halted = true;
                    }
                }
                messages.push(json!({
                    "role": "tool",
                    "tool_call_id": call.id,
                    "content": content,
                }));
            }
            if halted {
                break;
            }
        }
        if halted {
            break;
        }
        let remaining_rounds = config.max_rounds.saturating_sub(rounds);
        if config.max_rounds >= 6 && (1..=3).contains(&remaining_rounds) {
            if let Some(last_msg) = messages.last_mut()
                && let Some(text) = last_msg["content"].as_str()
            {
                last_msg["content"] = json!(format!(
                    "{text}\n\n[Harness Budget Warning] Only {remaining_rounds} round(s) remaining. Finalize edits, run verification, and deliver your final summary."
                ));
            }
        }
        if rounds == config.max_rounds {
            status = "max_rounds_reached".into();
        }
    }

    Ok(HarnessReport {
        status,
        model: resolved_model_name.to_owned(),
        initial_tier: adaptive.initial_tier(),
        effective_tier: adaptive.current().tier,
        tier_downgraded: adaptive.downgraded(),
        workspace: workspace.root().to_string_lossy().into_owned(),
        rounds,
        tool_calls,
        compactions,
        verification_passed,
        input_tokens,
        cached_input_tokens,
        output_tokens,
        total_tokens,
        elapsed_ms: started.elapsed().as_millis() as u64,
        final_answer,
        messages,
    })
}

pub fn launch(args: impl Iterator<Item = OsString>, data_root: Option<&Path>) -> Result<()> {
    let cli = parse_args(args)?;
    let (gateway, model) = build_gateway_and_model(&cli, data_root)?;
    let mut config = CodingHarnessConfig::new(cli.workspace.clone());
    config.max_rounds = cli.max_rounds;
    config.max_tool_calls = cli.max_tools;

    let report = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run_coding_harness_with_options(
            &gateway,
            &model,
            &cli.prompt,
            &mut config,
            cli.verify_cmd.as_deref(),
            cli.tier,
            cli.advisor_url.as_deref(),
        ))?;

    if let Some(path) = &cli.trajectory_path {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_vec_pretty(&report)?)?;
    }

    if cli.json_stdout {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", report.final_answer);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, extract::State, routing::post};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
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
}
