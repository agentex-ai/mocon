//! DSH-inspired Terminal Cockpit & DevOps CLI (`mocon-tui`) for Homelab / SSH users.
//!
//! Communicates exclusively over `mocon-daemon`'s JSON-RPC 2.0 (`/rpc`) control bus.

use anyhow::{Context, Result, bail};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use mocon_fabric::{
    LocalBootstrapCredential, auto_discover_lan_byoc_endpoints, write_local_bootstrap_file,
};
use mocon_mobile_ffi::MobileByocClient;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, BufReader};

const JADE: &str = "\x1b[38;2;123;224;167m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const WARN: &str = "\x1b[33m";
const RESET: &str = "\x1b[0m";

struct RpcClient {
    base_url: String,
    endpoint: String,
    http: Client,
}

impl RpcClient {
    fn is_ipc_url(u: &str) -> bool {
        u.starts_with("pipe://") || u.starts_with(r"\\.\pipe\") || u.starts_with("unix://")
    }

    fn new(base_url: &str) -> Self {
        let http = Client::builder()
            .no_proxy()
            .user_agent("mocon-tui/0.1")
            .build()
            .expect("valid reqwest client");
        Self {
            base_url: base_url.to_owned(),
            endpoint: format!("{}/rpc", base_url.trim_end_matches('/')),
            http,
        }
    }

    fn from_pinned_mobile(base_url: &str, http: Client) -> Self {
        Self {
            base_url: base_url.to_owned(),
            endpoint: format!("{}/rpc", base_url.trim_end_matches('/')),
            http,
        }
    }

    async fn call(&self, method: &str, params: Value) -> Result<Value> {
        let req = JsonRpcRequest::new(json!(1), method, Some(params));
        if Self::is_ipc_url(&self.base_url) {
            let req_val = serde_json::to_value(&req)?;
            let raw_json =
                mocon_fabric::ipc_raw_http_json(&self.base_url, "POST", "/rpc", Some(&req_val))
                    .await
                    .with_context(|| {
                        format!(
                            "unable to reach Agentex IPC daemon at {} (start `mocon-daemon` first)",
                            self.base_url
                        )
                    })?;
            let parsed: JsonRpcResponse = serde_json::from_value(raw_json)?;
            if let Some(err) = parsed.error {
                bail!("RPC error ({}): {}", err.code, err.message);
            }
            return Ok(parsed.result.unwrap_or(Value::Null));
        }
        let resp = self
            .http
            .post(&self.endpoint)
            .json(&req)
            .send()
            .await
            .with_context(|| {
                format!(
                    "unable to reach mocon-daemon at {} (start `mocon-daemon` first)",
                    self.endpoint
                )
            })?;
        let parsed: JsonRpcResponse = resp.json().await?;
        if let Some(err) = parsed.error {
            bail!("RPC error ({}): {}", err.code, err.message);
        }
        Ok(parsed.result.unwrap_or(Value::Null))
    }
}

fn fmt_usd(micros: u64) -> String {
    format!("${:.2}", (micros as f64) / 1_000_000.0)
}

fn ascii_gauge(used: u64, total: u64, width: usize) -> String {
    if total == 0 || width == 0 {
        return format!("[{}]  0%", "░".repeat(width.max(1)));
    }
    let clamped = used.min(total);
    let pct = ((clamped * 100) / total).min(100);
    let filled = (((clamped as u128) * (width as u128)) / (total as u128)) as usize;
    let empty = width.saturating_sub(filled);
    format!("[{}{}] {:>3}%", "█".repeat(filled), "░".repeat(empty), pct)
}

fn render_pool_top_frame(state: &Value) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(4096);
    let gw = state["gateway_url"]
        .as_str()
        .unwrap_or(r"pipe://\\.\pipe\agentex-hub");
    let profile = state["profile"].as_str().unwrap_or("saver-waterfall");
    let ledger = &state["ledger"];
    let saved_local = ledger["saved_by_local_compute_micros"].as_u64().unwrap_or(0);
    let saved_sub = ledger["saved_by_subscription_pool_micros"].as_u64().unwrap_or(0);
    let saved_cache = ledger["saved_by_prompt_cache_micros"].as_u64().unwrap_or(0);
    let total_saved = saved_local + saved_sub + saved_cache;
    let actual_byok = ledger["actual_byok_spend_micros"].as_u64().unwrap_or(0);
    let audit_ok = state["audit_chain"]["valid"].as_bool().unwrap_or(true);
    let audit_badge = if audit_ok {
        format!("{JADE}AUDIT:SHA256-OK{RESET}")
    } else {
        format!("{WARN}AUDIT:BROKEN{RESET}")
    };

    let _ = writeln!(
        out,
        "{JADE}{BOLD}╔══════════════════════════════════════════════════════════════════════════════════╗{RESET}"
    );
    let _ = writeln!(
        out,
        "{JADE}{BOLD}║  AGENTEX × MOCON TOP · 零入站端口 IPC 中枢 × 六大交付场景 × 3A 租约实时舱       ║{RESET}"
    );
    let _ = writeln!(
        out,
        "{JADE}{BOLD}╚══════════════════════════════════════════════════════════════════════════════════╝{RESET}"
    );
    let _ = writeln!(
        out,
        "  Hub: {BOLD}{gw}{RESET}  |  Profile: {JADE}{BOLD}[{profile}]{RESET}  |  Saved: {JADE}{BOLD}{}{RESET}  |  BYOK: {}  |  {audit_badge}",
        fmt_usd(total_saved),
        fmt_usd(actual_byok)
    );

    // 1. Host OS HAL & Storage Ring Gauges
    let hal = &state["cylinder_hub"]["host_hal"];
    let os = hal["os"].as_str().unwrap_or("-");
    let arch = hal["arch"].as_str().unwrap_or("-");
    let cores = hal["logical_cpu_cores"].as_u64().unwrap_or(1);
    let ram_tot = hal["system_ram_total_mib"].as_u64().unwrap_or(0);
    let ram_avail = hal["system_ram_available_mib"].as_u64().unwrap_or(0);
    let ram_used = ram_tot.saturating_sub(ram_avail);
    let _ = writeln!(out, "\n{BOLD}▸ [1] 宿主机与 BYOC 硬件水位 (OS={os}/{arch} · {cores} Logical Cores){RESET}");
    if ram_tot > 0 {
        let _ = writeln!(
            out,
            "  RAM   {}  {ram_used} / {ram_tot} MiB",
            ascii_gauge(ram_used, ram_tot, 18)
        );
    }
    if let Some(gpus) = hal["detected_gpus"].as_array() {
        for g in gpus {
            let name = g["name"].as_str().unwrap_or("GPU");
            let vtot = g["vram_total_mib"].as_u64().unwrap_or(0);
            let vused = g["vram_used_mib"].as_u64().unwrap_or(0);
            let temp = g["temperature_celsius"]
                .as_u64()
                .map(|t| format!("{t}°C"))
                .unwrap_or_else(|| "--".to_owned());
            let _ = writeln!(
                out,
                "  VRAM  {}  {vused} / {vtot} MiB  ({temp})  {JADE}{name}{RESET}",
                ascii_gauge(vused, vtot, 18)
            );
        }
    }
    if let Some(rings) = state["cylinder_hub"]["storage_rings"].as_array() {
        for r in rings {
            let slot = r["ring_slot"].as_u64().unwrap_or(1);
            let cap = r["capacity_gib"].as_u64().unwrap_or(0);
            let used = r["used_gib"].as_u64().unwrap_or(0);
            let temp = r["smart_temp_celsius"].as_u64().unwrap_or(0);
            let label = r["label"].as_str().unwrap_or("Storage Ring");
            let _ = writeln!(
                out,
                "  DISK#{slot} {}  {used} / {cap} GiB  (SMART {temp}°C)  {DIM}{label}{RESET}",
                ascii_gauge(used, cap, 18)
            );
        }
    }

    // 2. Compute Pool & Magpie Subscription Quota Windows
    let _ = writeln!(out, "\n{BOLD}▸ [2] 算力池节点 & Magpie 订阅池重置窗口水位{RESET}");
    if let Some(nodes) = state["nodes"].as_array() {
        for n in nodes {
            let nid = n["node_id"].as_str().unwrap_or("-");
            let tps_str = n["throughput_tps"]
                .as_f64()
                .map(|v| format!(" · {JADE}{v:.1} tok/s{RESET}"))
                .unwrap_or_default();
            if let Some(diag) = n["protocol_diagnostic"].as_str().filter(|s| !s.is_empty()) {
                let _ = writeln!(out, "  {WARN}⚡ 节点 {nid}{tps_str}: {diag}{RESET}");
            } else if !tps_str.is_empty() {
                let _ = writeln!(out, "  {DIM}◈ 实测吞吐 {nid}:{tps_str}{RESET}");
            }
        }
    }
    let now_ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Some(members) = state["pool_members"].as_array() {
        if members.is_empty() {
            let _ = writeln!(out, "  {DIM}(暂无算力节点 — 运行 `mocon-tui scan` 或 `mocon-tui probe <url>`){RESET}");
        } else {
            for m in members {
                let id = m["member_id"].as_str().unwrap_or("-");
                let model = m["model"].as_str().unwrap_or("-");
                let tier = m["tier"].as_str().unwrap_or("-");
                let ttft = m["latency_ttft_ms"].as_u64().unwrap_or(0);
                let healthy = m["healthy"].as_bool().unwrap_or(true);
                let dot = if healthy {
                    format!("{JADE}●{RESET}")
                } else {
                    format!("{WARN}○{RESET}")
                };
                if let Some(qw) = m.get("quota_window").filter(|v| v.is_object()) {
                    let used = qw["used_units"].as_u64().unwrap_or(0);
                    let lim = qw["limit_units"].as_u64().unwrap_or(1);
                    let reset_at = qw["reset_at_epoch_secs"].as_u64().unwrap_or(0);
                    let rem_secs = reset_at.saturating_sub(now_ts);
                    let rem_label = format!("{}h{:02}m 后重置", rem_secs / 3600, (rem_secs % 3600) / 60);
                    let _ = writeln!(
                        out,
                        "  {dot} {id:<24} {BOLD}{model:<18}{RESET} {} ({rem_label}) ttft={ttft}ms",
                        ascii_gauge(used, lim, 14)
                    );
                } else {
                    let _ = writeln!(
                        out,
                        "  {dot} {id:<24} {BOLD}{model:<18}{RESET} [{tier:<19}] ttft={ttft}ms"
                    );
                }
            }
        }
    }

    // 3. Scoped Virtual Key Budgets
    if let Some(vkeys) = state["virtual_keys"].as_array()
        && !vkeys.is_empty()
    {
        let _ = writeln!(out, "\n{BOLD}▸ [3] 外部 Agent 虚拟 Key 预算水位{RESET}");
        for vk in vkeys {
            let kid = vk["key_id"].as_str().unwrap_or("-");
            let label = vk["label"].as_str().unwrap_or("-");
            let spent_d = vk["spent_today_micros"].as_u64().unwrap_or(0);
            let cap_d = vk["daily_budget_micros"].as_u64().unwrap_or(0);
            if cap_d > 0 {
                let _ = writeln!(
                    out,
                    "  • {kid:<18} ({label:<22}) 日预算 {}  {} / {}",
                    ascii_gauge(spent_d, cap_d, 14),
                    fmt_usd(spent_d),
                    fmt_usd(cap_d)
                );
            }
        }
    }

    // 4. Active 3A Portable Runs, Epoch Leases & HITL Queue
    let devs_cnt = state["paired_devices"].as_array().map_or(0, Vec::len);
    let nas_docs = state["nas_doc_count"].as_u64().unwrap_or(0);
    let _ = writeln!(
        out,
        "\n{BOLD}▸ [4] 3A 跨设备运行树 & OutcomeGate 租约 (已配对设备={devs_cnt} · NAS/ZIM 文档={nas_docs}){RESET}"
    );
    if let Some(runs) = state["runs"].as_array() {
        if runs.is_empty() {
            let _ = writeln!(out, "  {DIM}(当前无活跃或历史 3A 任务){RESET}");
        } else {
            for r in runs.iter().rev().take(6) {
                let rid = r["run_id"].as_str().unwrap_or("-");
                let title = r["title"].as_str().unwrap_or("-");
                let status = r["state"]["status"].as_str().unwrap_or("unknown");
                let epoch = r["epoch"].as_u64().unwrap_or(0);
                let round = r["current_round"].as_u64().unwrap_or(1);
                let holder = r["holder_device_id"].as_str().unwrap_or("lease-detached");
                let steps_cnt = r["steps"].as_array().map_or(0, Vec::len);
                let _ = writeln!(
                    out,
                    "  • {JADE}{rid}{RESET} [{BOLD}{status}{RESET}] epoch={epoch} round={round} holder={holder} steps={steps_cnt} — {title}"
                );
                if let Some(steps) = r["steps"].as_array() {
                    let tail_start = steps.len().saturating_sub(3);
                    for st in &steps[tail_start..] {
                        let sidx = st["step_index"].as_u64().unwrap_or(0);
                        let srnd = st["round_index"].as_u64().unwrap_or(1);
                        let sep = st["epoch"].as_u64().unwrap_or(epoch);
                        let sdev = st["device_id"].as_str().unwrap_or("-");
                        let ssum = st["summary"].as_str().unwrap_or("-");
                        let _ = writeln!(
                            out,
                            "      {DIM}└─ [step #{sidx} · r{srnd} · ep={sep} · {sdev}] {ssum}{RESET}"
                        );
                    }
                }
            }
        }
    }
    if let Some(knocks) = state["pending_knocks"].as_array()
        && !knocks.is_empty()
    {
        let _ = writeln!(out, "  {WARN}🔔 待放行同伴敲门入网请求: {} 条{RESET}", knocks.len());
    }
    if let Some(approvals) = state["pending_approvals"].as_array()
        && !approvals.is_empty()
    {
        let _ = writeln!(out, "  {WARN}⚠ 待人工 HITL 审批高危动作: {} 条{RESET}", approvals.len());
    }
    out
}

async fn run_pool_top(rpc: &RpcClient, once: bool, interval_ms: u64) -> Result<()> {
    let clamped_ms = interval_ms.max(250);
    loop {
        let _ = rpc.call("hal.refresh_telemetry", json!({})).await;
        let snapshot = rpc.call("system.status", json!({})).await?;
        let frame = render_pool_top_frame(&snapshot);
        if once {
            print!("{frame}");
            io::stdout().flush()?;
            return Ok(());
        }
        print!("\x1b[2J\x1b[H{frame}");
        println!("{DIM}  [自动刷新 {}ms · 按 Ctrl+C 退出实时监控舱]{RESET}", clamped_ms);
        io::stdout().flush()?;
        tokio::time::sleep(Duration::from_millis(clamped_ms)).await;
    }
}

fn render_dashboard(state: &Value) {
    let profile = state["profile"].as_str().unwrap_or("saver-waterfall");
    let gw = state["gateway_url"]
        .as_str()
        .unwrap_or(r"pipe://\\.\pipe\agentex-hub");
    let plan_tier = state["cluster_plan"]["tier"].as_str().unwrap_or("free");
    let plan_usd = state["cluster_plan"]["monthly_price_usd"].as_u64().unwrap_or(0);
    let custom_pol = state["active_custom_routing_policy"]
        .as_str()
        .unwrap_or("none");
    let ledger = &state["ledger"];
    let saved_local = ledger["saved_by_local_compute_micros"].as_u64().unwrap_or(0);
    let saved_sub = ledger["saved_by_subscription_pool_micros"].as_u64().unwrap_or(0);
    let saved_cache = ledger["saved_by_prompt_cache_micros"].as_u64().unwrap_or(0);
    let total_saved = saved_local + saved_sub + saved_cache;
    let actual_spend = ledger["actual_byok_spend_micros"].as_u64().unwrap_or(0);

    println!("\n{JADE}{BOLD}╔══════════════════════════════════════════════════════════════════════════════╗{RESET}");
    println!("{JADE}{BOLD}║  AGENTEX × MOCON 终端运维台 · 零入站端口 IPC (UDS / 具名管道) × 六大场景     ║{RESET}");
    println!("{JADE}{BOLD}╚══════════════════════════════════════════════════════════════════════════════╝{RESET}");
    println!(
        "  本机 IPC 通道: {BOLD}{gw}{RESET} (0 入站端口)   中枢档位: {BOLD}{plan_tier} (${plan_usd}/mo){RESET}   路由槽: {custom_pol}"
    );
    let _ = (total_saved, saved_local, saved_sub, saved_cache, actual_spend, profile);

    println!("\n{BOLD}▸ 已接入上游推理源 (CC Switch / Magpie / 4 协议 / 本地推理框架){RESET}");
    if let Some(nodes) = state["nodes"].as_array() {
        for n in nodes {
            if let Some(diag) = n["protocol_diagnostic"].as_str().filter(|s| !s.is_empty()) {
                println!(
                    "  {WARN}⚡ 协议自动诊断 [{}]: {diag}{RESET}",
                    n["node_id"].as_str().unwrap_or("-")
                );
            }
        }
    }
    if let Some(members) = state["pool_members"].as_array() {
        if members.is_empty() {
            println!("  {DIM}(暂无节点 — 输入 `scan` 扫描本机端口，或 `probe <url>` 30 秒实测入池){RESET}");
        } else {
            for m in members {
                let id = m["member_id"].as_str().unwrap_or("-");
                let model = m["model"].as_str().unwrap_or("-");
                let tier = m["tier"].as_str().unwrap_or("-");
                let ttft = m["latency_ttft_ms"].as_u64().unwrap_or(0);
                println!("  • {JADE}{id:<28}{RESET} model={BOLD}{model:<22}{RESET} tier={tier:<22} ttft={ttft}ms");
            }
        }
    }

    println!("\n{BOLD}▸ 外部 Coding Agent 一键接线状态{RESET}");
    if let Some(wiring) = state["agent_wiring"].as_array() {
        for w in wiring {
            let slug = w["agent"].as_str().unwrap_or("-");
            let name = w["display_name"].as_str().unwrap_or("-");
            let wired = w["wired_to_mocon"].as_bool().unwrap_or(false);
            let badge = if wired {
                format!("{JADE}● 已接管{RESET}")
            } else {
                format!("{DIM}○ 未接管{RESET}")
            };
            println!("  • {name:<24} ({slug:<12}) {badge}");
        }
    }

    let nas_docs = state["nas_doc_count"].as_u64().unwrap_or(0);
    let dlp_cnt = state["dlp_redactions_total"].as_u64().unwrap_or(0);
    let plugins_cnt = state["plugins"].as_array().map_or(0, Vec::len);
    let devs_cnt = state["paired_devices"].as_array().map_or(0, Vec::len);
    let runs_cnt = state["runs"].as_array().map_or(0, Vec::len);
    let team_cnt = state["team_members"].as_array().map_or(0, Vec::len);
    println!(
        "\n{BOLD}▸ 内核、设备图谱与 3A 运行{RESET}  插件: {plugins_cnt} | 设备图谱: {devs_cnt} 台 | 3A 任务: {runs_cnt} | 团队成员: {team_cnt} | NAS 文档: {nas_docs} | DLP 拦截: {dlp_cnt}"
    );
    if let Some(sc) = state.get("cylinder_screen") {
        println!(
            "  {DIM}[参考机状态屏] {} | {} | {}{RESET}",
            sc["pool_line"].as_str().unwrap_or("-"),
            sc["storage_line"].as_str().unwrap_or("-"),
            sc["alert_banner"].as_str().unwrap_or("SMART & DOCK HEALTHY")
        );
    }

    if let Some(approvals) = state["pending_approvals"].as_array()
        && !approvals.is_empty()
    {
        println!("\n{WARN}{BOLD}⚠ 待人工审批高危动作 ({}){RESET}", approvals.len());
        for a in approvals {
            println!(
                "  #{:<3} [{}] {} — {} (输入 `approve {}` 或 `deny {}`)",
                a["id"],
                a["risk_level"].as_str().unwrap_or("high"),
                a["action"].as_str().unwrap_or("-"),
                a["prompt"].as_str().unwrap_or("-"),
                a["id"],
                a["id"]
            );
        }
    }
    println!("{DIM}────────────────────────────────────────────────────────────────────────────────{RESET}");
}

async fn run_interactive(rpc: &RpcClient) -> Result<()> {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut lines = stdin.lines();

    loop {
        let snapshot = rpc.call("system.status", json!({})).await?;
        render_dashboard(&snapshot);
        println!(
            "{DIM}命令: [1..5]路由策略 | [a/d]单键放行/拒绝审批与敲门 | [h]单键设备接力 | top | pair-code | scan | probe <url> | wire/unwire <agent> | rag <词> | r 刷新 | q 退出{RESET}"
        );
        print!("{JADE}mocon>{RESET} ");
        io::stdout().flush()?;

        let Some(line) = lines.next_line().await? else {
            break;
        };
        let cmd = line.trim();
        if cmd.is_empty() || cmd == "r" {
            continue;
        }
        if cmd == "q" || cmd == "quit" || cmd == "exit" {
            break;
        }

        let res: Result<()> = async {
            match cmd {
                "1" => {
                    rpc.call("profile.set", json!({"profile": "privacy-strict"})).await?;
                }
                "2" => {
                    rpc.call("profile.set", json!({"profile": "saver-waterfall"})).await?;
                }
                "3" => {
                    rpc.call("profile.set", json!({"profile": "pace-balanced"})).await?;
                }
                "4" => {
                    rpc.call("profile.set", json!({"profile": "latency-race"})).await?;
                }
                "5" => {
                    rpc.call("profile.set", json!({"profile": "max-frontier"})).await?;
                }
                "scan" => {
                    let found = rpc.call("pool.scan_local", json!({})).await?;
                    println!("{}", serde_json::to_string_pretty(&found)?);
                }
                "top" => {
                    let _ = rpc.call("hal.refresh_telemetry", json!({})).await;
                    let snap = rpc.call("system.status", json!({})).await?;
                    println!("{}", render_pool_top_frame(&snap));
                }
                "pair-code" => {
                    let inv = rpc.call("fabric.pair.create_short_code", json!({})).await?;
                    println!(
                        "\n  {JADE}{BOLD}🔢 6 位免扫码配对短码: {} {RESET} (5分钟有效 · 输错3次即焚 · 跨网中继就绪={})",
                        inv["short_code"].as_str().unwrap_or("---"),
                        inv["relay_rendezvous_registered"].as_bool().unwrap_or(false)
                    );
                }
                "a" | "d" => {
                    let approve = cmd == "a";
                    if let Some(first_app) = snapshot["pending_approvals"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        && let Some(id) = first_app["id"].as_u64()
                    {
                        rpc.call(
                            "security.decide_approval",
                            json!({ "id": id, "approve": approve }),
                        )
                        .await?;
                        println!("✓ 已{} HITL 审批 #{id}", if approve { "放行" } else { "拒绝" });
                    } else if let Some(first_knock) = snapshot["pending_knocks"]
                        .as_array()
                        .and_then(|arr| arr.first())
                        && let Some(kid) = first_knock["knock_id"].as_str()
                    {
                        rpc.call(
                            "fabric.pair.decide_knock",
                            json!({ "knock_id": kid, "approve": approve }),
                        )
                        .await?;
                        println!("✓ 已{}敲门入网请求 {kid}", if approve { "放行" } else { "拒绝" });
                    } else {
                        println!("{DIM}(当前无待处理的 HITL 审批或敲门请求){RESET}");
                    }
                }
                "h" => {
                    let active_run = snapshot["runs"]
                        .as_array()
                        .and_then(|arr| arr.iter().find(|r| r["state"]["status"] == "running"));
                    let Some(run) = active_run else {
                        bail!("当前没有处于 running 状态的 3A 任务可供接力");
                    };
                    let run_id = run["run_id"].as_str().unwrap_or_default();
                    let cur_holder = run["holder_device_id"].as_str().unwrap_or("");
                    let ep = run["epoch"].as_u64().unwrap_or(1);
                    let target_dev = snapshot["paired_devices"]
                        .as_array()
                        .and_then(|devs| {
                            devs.iter().find(|d| {
                                !d["revoked"].as_bool().unwrap_or(false)
                                    && d["device_id"].as_str().unwrap_or("") != cur_holder
                            })
                        })
                        .and_then(|d| d["device_id"].as_str())
                        .context("未找到其他可用的已配对设备进行单键接力")?;
                    let handed = rpc
                        .call(
                            "harness.run.handoff",
                            json!({
                                "run_id": run_id,
                                "target_device_id": target_dev,
                                "expected_epoch": ep,
                            }),
                        )
                        .await?;
                    println!(
                        "✓ 已将 {run_id} 单键接力至 {target_dev} (新 epoch={})",
                        handed["epoch"].as_u64().unwrap_or(ep + 1)
                    );
                }
                _ if cmd.starts_with("probe ") => {
                    let url = cmd["probe ".len()..].trim();
                    let node = rpc.call("pool.onboard", json!({"url": url})).await?;
                    println!("✓ 入池成功:\n{}", serde_json::to_string_pretty(&node)?);
                }
                _ if cmd.starts_with("wire ") => {
                    let agent = cmd["wire ".len()..].trim();
                    let st = rpc.call("wiring.apply", json!({"agent": agent})).await?;
                    println!("✓ 已接管:\n{}", serde_json::to_string_pretty(&st)?);
                }
                _ if cmd.starts_with("unwire ") => {
                    let agent = cmd["unwire ".len()..].trim();
                    let st = rpc.call("wiring.unwire", json!({"agent": agent})).await?;
                    println!("✓ 已原子还原:\n{}", serde_json::to_string_pretty(&st)?);
                }
                _ if cmd.starts_with("rag ") => {
                    let q = cmd["rag ".len()..].trim();
                    let hits = rpc.call("rag.query", json!({"query": q, "top_k": 3})).await?;
                    println!("{}", serde_json::to_string_pretty(&hits)?);
                }
                _ if cmd.starts_with("approve ") => {
                    let id: u64 = cmd["approve ".len()..].trim().parse()?;
                    rpc.call("security.decide_approval", json!({"id": id, "approve": true}))
                        .await?;
                }
                _ if cmd.starts_with("deny ") => {
                    let id: u64 = cmd["deny ".len()..].trim().parse()?;
                    rpc.call("security.decide_approval", json!({"id": id, "approve": false}))
                        .await?;
                }
                _ if cmd.starts_with("handoff ") => {
                    let parts: Vec<&str> = cmd.split_whitespace().collect();
                    if parts.len() < 4 {
                        bail!("usage: handoff <run_id> <target_device_id> <expected_epoch>");
                    }
                    let ep: u64 = parts[3].parse()?;
                    let r = rpc
                        .call(
                            "harness.run.handoff",
                            json!({"run_id": parts[1], "target_device_id": parts[2], "expected_epoch": ep}),
                        )
                        .await?;
                    println!("✓ 3A 接力完成:\n{}", serde_json::to_string_pretty(&r)?);
                }
                _ if cmd.starts_with("resume ") => {
                    let parts: Vec<&str> = cmd.splitn(3, ' ').collect();
                    if parts.len() < 2 {
                        bail!("usage: resume <run_id> [answer]");
                    }
                    let ans = parts.get(2).copied().unwrap_or("approved");
                    let r = rpc
                        .call(
                            "harness.run.resume_hitl",
                            json!({"run_id": parts[1], "resuming_device_id": "dev-hub-local", "response": {"answer": ans}}),
                        )
                        .await?;
                    println!("✓ 已唤醒续跑:\n{}", serde_json::to_string_pretty(&r)?);
                }
                other => println!("{WARN}未知指令: {other}{RESET}"),
            }
            Ok(())
        }
        .await;

        if let Err(err) = res {
            println!("{WARN}执行失败: {err}{RESET}");
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let default_data_dir = directories::ProjectDirs::from("ai", "mocon", "mocon-byoc")
        .map(|p| p.data_local_dir().to_path_buf())
        .unwrap_or_else(|| std::path::PathBuf::from(".mocon-byoc"));
    let explicit_env_url = std::env::var("MOCON_DAEMON_URL")
        .or_else(|_| std::env::var("AGENTEX_IPC"))
        .ok();
    let mut daemon_url = explicit_env_url
        .clone()
        .unwrap_or_else(|| mocon_fabric::default_local_ipc_uri(&default_data_dir));
    let mut explicit_flag_url = false;
    let mut args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(pos) = args.iter().position(|a| a == "--daemon") {
        if pos + 1 >= args.len() {
            bail!("--daemon requires <URL>");
        }
        daemon_url = args.remove(pos + 1);
        args.remove(pos);
        explicit_flag_url = true;
    }

    // L1 Zero-Click Same-Host Bootstrap (`~/.mocon/local-bootstrap.json`, 0600):
    // automatically discovers local HTTPS/HTTP daemon & pins its X.509 fingerprint with 0 clicks!
    let rpc = if !explicit_flag_url
        && explicit_env_url.is_none()
        && let Some(base_dirs) = directories::BaseDirs::new()
        && let Ok((pinned_mobile, cred)) =
            MobileByocClient::from_local_bootstrap(base_dirs.home_dir())
    {
        daemon_url = cred.gateway_url;
        RpcClient::from_pinned_mobile(&daemon_url, pinned_mobile.http_client().clone())
    } else {
        RpcClient::new(&daemon_url)
    };
    if args.is_empty() {
        return run_interactive(&rpc).await;
    }
    if args[0] == "top" || (args.len() >= 2 && args[0] == "pool" && args[1] == "top") {
        let once = args.iter().any(|a| a == "--once");
        let interval_ms = args
            .iter()
            .position(|a| a == "--interval-ms")
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(2_000);
        return run_pool_top(&rpc, once, interval_ms).await;
    }

    match args[0].as_str() {
        "status" => {
            let st = rpc.call("system.status", json!({})).await?;
            render_dashboard(&st);
        }
        "audit-verify" => {
            let rep = rpc.call("audit.verify_chain", json!({})).await?;
            println!("{}", serde_json::to_string_pretty(&rep)?);
        }
        "oem-bundle" => {
            let b = rpc.call("hal.generate_oem_bundle", json!({})).await?;
            println!("{}", serde_json::to_string_pretty(&b)?);
        }
        "profile" => {
            let p = args.get(1).context("usage: mocon-tui profile <name>")?;
            let res = rpc.call("profile.set", json!({"profile": p})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "scan" => {
            let host = args.get(1).map(String::as_str).unwrap_or("127.0.0.1");
            let res = rpc.call("pool.scan_local", json!({"host": host})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "probe" => {
            let url = args.get(1).context("usage: mocon-tui probe <url>")?;
            let res = rpc.call("pool.onboard", json!({"url": url})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "wire" => {
            let agent = args.get(1).context("usage: mocon-tui wire <agent>")?;
            let res = rpc.call("wiring.apply", json!({"agent": agent})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "unwire" => {
            let agent = args.get(1).context("usage: mocon-tui unwire <agent>")?;
            let res = rpc.call("wiring.unwire", json!({"agent": agent})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "rag-query" => {
            let q = args.get(1).context("usage: mocon-tui rag-query <query>")?;
            let res = rpc.call("rag.query", json!({"query": q, "top_k": 5})).await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "watch" => {
            let events_url = format!("{}/api/v1/events", daemon_url.trim_end_matches('/'));
            println!("{JADE}{BOLD}▸ 实时订阅 BYOC 控制面 SSE 事件流 ({events_url}) — Ctrl+C 退出{RESET}");
            let mut stream = rpc
                .http
                .get(&events_url)
                .send()
                .await
                .with_context(|| format!("failed to connect to {events_url}"))?
                .bytes_stream()
                .eventsource();
            while let Some(ev) = stream.next().await {
                match ev {
                    Ok(msg) => {
                        println!("{JADE}[SSE {}]{RESET} {}", msg.event, msg.data);
                    }
                    Err(e) => {
                        println!("{WARN}SSE 连接中断: {e}{RESET}");
                        break;
                    }
                }
            }
        }
        "handoff" => {
            let run_id = args.get(1).context("usage: mocon-tui handoff <run_id> <device_id> <epoch>")?;
            let dev_id = args.get(2).context("usage: mocon-tui handoff <run_id> <device_id> <epoch>")?;
            let ep: u64 = args.get(3).context("missing <epoch>")?.parse()?;
            let res = rpc
                .call(
                    "harness.run.handoff",
                    json!({"run_id": run_id, "target_device_id": dev_id, "expected_epoch": ep}),
                )
                .await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "resume-hitl" => {
            let run_id = args.get(1).context("usage: mocon-tui resume-hitl <run_id> [answer]")?;
            let ans = args.get(2).map(String::as_str).unwrap_or("approved");
            let res = rpc
                .call(
                    "harness.run.resume_hitl",
                    json!({"run_id": run_id, "resuming_device_id": "dev-hub-local", "response": {"answer": ans}}),
                )
                .await?;
            println!("{}", serde_json::to_string_pretty(&res)?);
        }
        "pair-code" => {
            let inv = rpc.call("fabric.pair.create_short_code", json!({})).await?;
            println!(
                "{JADE}{BOLD}6-Digit Zero-Scan Pairing Code: {}{RESET}\n{}",
                inv["short_code"].as_str().unwrap_or("---"),
                serde_json::to_string_pretty(&inv)?
            );
        }
        "join" => {
            let code = args
                .get(1)
                .context("usage: mocon-tui join <6-digit-code> [--hub <URL> | --relay <URL> [--pin <sha256:...>]] [--name <NAME>]")?;
            let find_opt = |flag: &str| -> Option<String> {
                args.iter()
                    .position(|a| a == flag)
                    .and_then(|i| args.get(i + 1).cloned())
            };
            let relay_opt = find_opt("--relay")
                .or_else(|| std::env::var("MOCON_BLIND_RELAY_URL").ok().filter(|s| !s.trim().is_empty()));
            let pin_opt = find_opt("--pin");
            let hub_opt = find_opt("--hub");
            let display_name = find_opt("--name").unwrap_or_else(|| "Mocon TUI Terminal".to_owned());

            let (resolved_gw, secret) = if let Some(explicit_hub) = hub_opt {
                let (_client, sec) = MobileByocClient::pair_with_short_code(
                    &explicit_hub,
                    code,
                    &display_name,
                    "desktop",
                    &["terminal.cli"],
                )
                .await?;
                (explicit_hub, sec)
            } else {
                let lan_candidates =
                    auto_discover_lan_byoc_endpoints(Duration::from_millis(1400), true).await;
                let mut paired_out = None;
                let mut last_err = None;
                for candidate in lan_candidates {
                    match MobileByocClient::pair_with_short_code(
                        &candidate,
                        code,
                        &display_name,
                        "desktop",
                        &["terminal.cli"],
                    )
                    .await
                    {
                        Ok((_c, sec)) => {
                            paired_out = Some((candidate, sec));
                            break;
                        }
                        Err(e) => last_err = Some(e),
                    }
                }
                if let Some(done) = paired_out {
                    done
                } else if let Some(relay_url) = relay_opt {
                    let (_client, sec) = MobileByocClient::pair_via_relay_short_code(
                        &relay_url,
                        pin_opt.as_deref(),
                        code,
                        &display_name,
                        "desktop",
                        &["terminal.cli"],
                    )
                    .await?;
                    let gw = sec.hub_endpoints.first().cloned().unwrap_or(relay_url);
                    (gw, sec)
                } else if let Some(err) = last_err {
                    return Err(err);
                } else {
                    bail!(
                        "no Mocon home node auto-discovered on LAN (set MOCON_BLIND_RELAY_URL or pass --hub <URL>)"
                    );
                }
            };
            if let Some(base_dirs) = directories::BaseDirs::new() {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = write_local_bootstrap_file(
                    base_dirs.home_dir(),
                    &LocalBootstrapCredential {
                        gateway_url: resolved_gw,
                        cluster_id: secret.cluster_id.clone(),
                        hub_cert_fingerprint: secret.hub_cert_fingerprint.clone(),
                        device_id: secret.device_id.clone(),
                        device_bearer_token: secret.device_bearer_token.clone(),
                        cluster_e2ee_key_b64: secret.cluster_e2ee_key_b64.clone(),
                        updated_epoch_secs: ts,
                    },
                );
            }
            println!(
                "{JADE}{BOLD}✓ 免扫码配对成功并已静默钉扎 X.509 证书指纹 ({})!{RESET}\n{}",
                secret.hub_cert_fingerprint,
                serde_json::to_string_pretty(&secret)?
            );
        }
        "knock" => {
            let find_opt = |flag: &str| -> Option<String> {
                args.iter()
                    .position(|a| a == flag)
                    .and_then(|i| args.get(i + 1).cloned())
            };
            let hub_opt = find_opt("--hub");
            let display_name = find_opt("--name").unwrap_or_else(|| "Mocon TUI Terminal".to_owned());
            let target_hub = match hub_opt {
                Some(u) => u,
                None => auto_discover_lan_byoc_endpoints(Duration::from_millis(1400), true)
                    .await
                    .into_iter()
                    .next()
                    .context("no LAN BYOC Hub auto-discovered via mDNS or subnet scan — pass --hub <URL>")?,
            };
            let (ticket, handshake) = MobileByocClient::submit_peer_knock(
                &target_hub,
                &display_name,
                "desktop",
                &["terminal.cli"],
            )
            .await?;
            println!(
                "{JADE}{BOLD}🔔 敲门请求已发送至 {target_hub}！请在已配对手机/电脑上核对视觉短语并一键批准:{RESET}\n  {BOLD}Visual Phrase: {JADE}{}{RESET}  (knock_id={})",
                ticket.visual_phrase, ticket.knock_id
            );
            io::stdout().flush()?;
            let (_client, secret) = MobileByocClient::await_peer_knock_approval(
                &target_hub,
                &ticket,
                handshake,
                Duration::from_secs(120),
            )
            .await?;
            if let Some(base_dirs) = directories::BaseDirs::new() {
                let ts = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let _ = write_local_bootstrap_file(
                    base_dirs.home_dir(),
                    &LocalBootstrapCredential {
                        gateway_url: target_hub,
                        cluster_id: secret.cluster_id.clone(),
                        hub_cert_fingerprint: secret.hub_cert_fingerprint.clone(),
                        device_id: secret.device_id.clone(),
                        device_bearer_token: secret.device_bearer_token.clone(),
                        cluster_e2ee_key_b64: secret.cluster_e2ee_key_b64.clone(),
                        updated_epoch_secs: ts,
                    },
                );
            }
            println!(
                "{JADE}{BOLD}✓ 已获同伴设备一键放行并静默钉扎 X.509 指纹 ({})!{RESET}\n{}",
                secret.hub_cert_fingerprint,
                serde_json::to_string_pretty(&secret)?
            );
        }
        "--help" | "-h" | "help" => {
            println!("Usage: mocon-tui [--daemon <UDS_OR_NAMED_PIPE_OR_URL>] [pool top [--once] [--interval-ms <ms>] | top [--once] | status | pair-code | join <6-digit-code> [--relay <URL>] [--name <N>] | knock [--hub <URL>] [--name <N>] | profile <p> | scan | probe <url> | handoff <run> <dev> <epoch> | resume-hitl <run> [ans] | rag-query <q>]");
        }
        other => bail!("unknown subcommand '{other}' (try --help)"),
    }
    Ok(())
}
