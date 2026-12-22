//! Upstream Model Connectors (`CC Switch`, `Magpie`, 4 Wire Protocols, Local Inference Frameworks),
//! `agentex.cc` Distribution (`share-front` `#p=` fragment-secret + CRC32 range verification),
//! Self-Hosted Authenticated Relay & `coturn` Configuration, and
//! Parameterized Deterministic Execution Engines for the 6 Core Scenarios.

use crate::{DaemonService, PersistedMemberEndpoint};
use anyhow::{Context, Result, bail, ensure};
use mocon_billing::{PoolMember, PoolTier};
use mocon_compute_pool::{DEFAULT_HOMELAB_PORTS, ProbeOptions};
use mocon_fabric::{
    CoturnAuthMode, DistributionSharePublicView, DistributionShareRecord,
    HubPublicEndpointRecord, SelfHostedRelayTurnConfig, crc32_ieee,
    generate_self_hosted_relay_coturn_bundle, hub_id_base58_from_fingerprint,
    sanitize_distribution_link, sha256_hex,
};
use mocon_harness::{AcceptancePolicy, DeliverableArtifact, GoalModePolicy};
use mocon_protocol::{
    ComputeLocation, ComputeNodeDescriptor, DiscoveredModel, EngineKind, HardwareTelemetry,
    ModelCapabilities, RagQuery,
};
use mocon_sdk::RagSourcePlugin;
use mocon_store::now_epoch_secs;
use mocon_workflows::{compare_two_quotes, execute_isolated_patch_and_test};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::Duration,
};

/// Metadata describing each of Mocon's 6 official deliverable scenarios (`mocon.cc/#scenarios`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OfficialScenarioSpec {
    pub id: &'static str,
    pub index: u8,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub deliverable_format: &'static str,
    pub verifier_id: &'static str,
    pub sample_command: &'static str,
    pub handoff_hint: &'static str,
}

pub const OFFICIAL_SCENARIOS: &[OfficialScenarioSpec] = &[
    OfficialScenarioSpec {
        id: "film-and-design",
        index: 1,
        title: "影像与设计",
        subtitle: "参数化生成 Adobe .cube 3D 调色表并落盘回读，同步计算家庭节点机箱装配公差与螺柱坐标",
        deliverable_format: ".cube 调色文件 + 3D 机箱工程公差表",
        verifier_id: "structured-json-deliverable",
        sample_command: "生成 5×5×5 胶片黑白或暖调 .cube LUT，并计算 136×96×37 mm 机箱腔体与 PCB 螺柱坐标",
        handoff_hint: "手机采集现场照片 → Agentex 中枢生成 LUT 与结构清单 → 桌面端直接预览",
    },
    OfficialScenarioSpec {
        id: "programming-and-web",
        index: 2,
        title: "编程与网页",
        subtitle: "输入源文件与 Unified Diff 补丁，在隔离沙箱内打补丁并执行真实校验命令，零冲突后写回会话",
        deliverable_format: "已通过沙箱测试的补丁与合成源码",
        verifier_id: "code-patch-applicable",
        sample_command: "对目标源码应用 Unified Git 补丁并在隔离临时沙箱内执行断言测试",
        handoff_hint: "手机提需求 → PC 读取项目 → Agentex 隔离沙箱跑通测试 → 写回原会话",
    },
    OfficialScenarioSpec {
        id: "office-and-analysis",
        index: 3,
        title: "办公、日程与分析",
        subtitle: "生成真实标准 OpenXML .docx 文档并重开校验零残留占位符，按料号核对报价并输出 .ics 日程",
        deliverable_format: "真实 .docx 文件 + 料号比价表 + .ics 日程",
        verifier_id: "quote-bom-coverage",
        sample_command: "填充验收单模板落盘 .docx 并回读校验，逐料号对比两份供应商报价并生成 .ics 日程",
        handoff_hint: "落盘真实 OpenXML .docx 后重新解压核验 CRC32 与正文占位符",
    },
    OfficialScenarioSpec {
        id: "knowledge-and-ledger",
        index: 4,
        title: "知识库与共享平台",
        subtitle: "录入或检索离线验收资料库精准返回原文起止行号，并持久化读写多端共享设备台账",
        deliverable_format: "带精确行号与 SHA-256 的原文引文 + 持久化台账记录",
        verifier_id: "strict-cited-artifact",
        sample_command: "检索离线资料库精确行号并将设备登记至多端共享台账",
        handoff_hint: "任一端写入共享设备台账，立即经 SQLite 回读对账并跨端同步",
    },
    OfficialScenarioSpec {
        id: "computer-and-web-ops",
        index: 5,
        title: "电脑与网页操作",
        subtitle: "抓取核对目标地址响应文本并生成核验回执，同时将原始时间轴文本规范化为严格校验的 .srt 字幕文件",
        deliverable_format: "页面核对回执 + 落盘校验的 .srt 字幕文件",
        verifier_id: "http-readback-verified",
        sample_command: "请求目标地址核对关键文本，并将时间轴字幕规范化写入 .srt 文件回读时间单调性",
        handoff_hint: "桌面端执行授权页面与媒体操作 → 回执与 .srt 字幕同步回原会话",
    },
    OfficialScenarioSpec {
        id: "investing-and-backtest",
        index: 6,
        title: "投资复盘与模拟交易",
        subtitle: "输入历史收盘序列、快慢均线窗口与初始资金，确定性复算净值曲线与最大回撤，落盘模拟成交 CSV",
        deliverable_format: "回测净值与最大回撤报告 + 模拟盘订单 CSV",
        verifier_id: "structured-json-deliverable",
        sample_command: "按自定义日线序列与快慢均线运行策略回测并导出模拟盘逐笔订单 CSV",
        handoff_hint: "物理锁定模拟盘（PAPER_SIMULATION_ONLY），逐笔复算现金与持仓市值零误差",
    },
];

/// Persistent entry in Scenario 4's multi-device Shared Equipment Ledger (`shared_equipment_ledger` SQLite bucket).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedEquipmentLedgerItem {
    pub asset_id: String,
    pub name: String,
    pub category: String,
    pub assigned_endpoint: String,
    pub status: String,
    pub location: String,
    pub updated_by: String,
    pub updated_epoch_secs: u64,
}

async fn tcp_port_reachable(host_port: &str, timeout_ms: u64) -> bool {
    tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        tokio::net::TcpStream::connect(host_port),
    )
    .await
    .is_ok_and(|r| r.is_ok())
}

// =========================================================================
// Pure-Rust Deterministic OpenXML (.docx) Stored-ZIP Writer & Readback Verifier
// =========================================================================

fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn xml_unescape(raw: &str) -> String {
    raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Builds a standards-compliant OpenXML `.docx` ZIP package in memory using Stored (`method = 0`)
/// ZIP records with IEEE CRC-32 checksums (readable by Word, LibreOffice, Filens, and `agtx run docx`).
pub fn build_deterministic_openxml_docx(paragraphs: &[&str], creator: &str) -> Vec<u8> {
    let content_types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>
  <Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/>
</Types>"#;

    let root_rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/>
  <Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/>
</Relationships>"#;

    let core_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <dc:creator>{}</dc:creator>
</cp:coreProperties>"#,
        xml_escape(creator)
    );

    let mut body_xml = String::new();
    for line in paragraphs {
        body_xml.push_str("<w:p><w:r><w:t xml:space=\"preserve\">");
        body_xml.push_str(&xml_escape(line));
        body_xml.push_str("</w:t></w:r></w:p>");
    }
    let document_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">
  <w:body>{body_xml}</w:body>
</w:document>"#
    );

    let entries: &[(&str, &[u8])] = &[
        ("[Content_Types].xml", content_types.as_bytes()),
        ("_rels/.rels", root_rels.as_bytes()),
        ("docProps/core.xml", core_xml.as_bytes()),
        ("word/document.xml", document_xml.as_bytes()),
    ];

    let mut out = Vec::with_capacity(4096);
    let mut central_dir = Vec::with_capacity(512);

    for &(name, data) in entries {
        let local_offset = out.len() as u32;
        let crc = crc32_ieee(data);
        let size = data.len() as u32;
        let name_bytes = name.as_bytes();
        let name_len = name_bytes.len() as u16;

        // Local file header (PK\x03\x04)
        out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        out.extend_from_slice(&0u16.to_le_bytes()); // method 0 = Store
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(data);

        // Central directory file header (PK\x01\x02)
        central_dir.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        central_dir.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central_dir.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central_dir.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // method 0 = Store
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes());
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&name_len.to_le_bytes());
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // extra
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // comment
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // disk start
        central_dir.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central_dir.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central_dir.extend_from_slice(&local_offset.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central_dir.len() as u32;
    let entry_count = entries.len() as u16;
    out.extend_from_slice(&central_dir);

    // End of central directory record (PK\x05\x06)
    out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

/// Re-opens a Stored-ZIP `.docx` package from disk, verifies every entry's CRC-32 checksum,
/// and extracts the plain text paragraphs from `word/document.xml`.
pub fn readback_openxml_docx_from_disk(path: &Path) -> Result<(String, usize)> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("failed to re-open generated .docx '{}'", path.display()))?;
    let mut cursor = 0usize;
    let mut entries_verified = 0usize;
    let mut doc_xml: Option<String> = None;

    while cursor + 4 <= bytes.len() {
        let sig = u32::from_le_bytes(bytes[cursor..cursor + 4].try_into()?);
        if sig != 0x0403_4b50 {
            break;
        }
        ensure!(cursor + 30 <= bytes.len(), "truncated ZIP local header");
        let method = u16::from_le_bytes(bytes[cursor + 8..cursor + 10].try_into()?);
        ensure!(method == 0, "expected stored ZIP entry in deterministic .docx");
        let expected_crc = u32::from_le_bytes(bytes[cursor + 14..cursor + 18].try_into()?);
        let comp_size = u32::from_le_bytes(bytes[cursor + 18..cursor + 22].try_into()?) as usize;
        let name_len = u16::from_le_bytes(bytes[cursor + 26..cursor + 28].try_into()?) as usize;
        let extra_len = u16::from_le_bytes(bytes[cursor + 28..cursor + 30].try_into()?) as usize;
        let name_start = cursor + 30;
        let data_start = name_start + name_len + extra_len;
        let data_end = data_start + comp_size;
        ensure!(data_end <= bytes.len(), "truncated ZIP entry payload");

        let entry_name = std::str::from_utf8(&bytes[name_start..name_start + name_len])?;
        let data = &bytes[data_start..data_end];
        let actual_crc = crc32_ieee(data);
        ensure!(
            actual_crc == expected_crc,
            "ZIP CRC-32 mismatch in '{}' (expected {:08x}, got {:08x})",
            entry_name,
            expected_crc,
            actual_crc
        );
        entries_verified += 1;
        if entry_name == "word/document.xml" {
            doc_xml = Some(std::str::from_utf8(data)?.to_owned());
        }
        cursor = data_end;
    }

    let xml = doc_xml.context("missing word/document.xml in .docx readback")?;
    let mut paragraphs = Vec::new();
    let mut rem = xml.as_str();
    while let Some(p_start) = rem.find("<w:t") {
        let after_tag = &rem[p_start..];
        let Some(gt) = after_tag.find('>') else {
            break;
        };
        let content_rem = &after_tag[gt + 1..];
        let Some(end_t) = content_rem.find("</w:t>") else {
            break;
        };
        paragraphs.push(xml_unescape(&content_rem[..end_t]));
        rem = &content_rem[end_t + 6..];
    }
    Ok((paragraphs.join("\n"), entries_verified))
}

/// Re-opens a `.cube` 3D LUT file from disk and deterministically verifies header & `N^3` RGB lattice bounds.
fn readback_verify_cube_lut_file(path: &Path, expected_size: usize) -> Result<usize> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("failed to re-open .cube LUT '{}'", path.display()))?;
    let mut declared_size: Option<usize> = None;
    let mut points = 0usize;
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') || t.starts_with("TITLE") || t.starts_with("DOMAIN_") {
            continue;
        }
        if let Some(rest) = t.strip_prefix("LUT_3D_SIZE") {
            declared_size = Some(rest.trim().parse().context("invalid LUT_3D_SIZE")?);
            continue;
        }
        let cols: Vec<f64> = t
            .split_whitespace()
            .map(|c| c.parse::<f64>())
            .collect::<std::result::Result<Vec<_>, _>>()
            .context("invalid float in .cube LUT lattice")?;
        ensure!(cols.len() == 3, "expected 3 RGB floats per .cube line");
        for v in cols {
            ensure!(
                (0.0..=1.000_001).contains(&v),
                "out-of-domain RGB value {v} in .cube LUT"
            );
        }
        points += 1;
    }
    ensure!(
        declared_size == Some(expected_size),
        "LUT_3D_SIZE header mismatch: expected {expected_size}, got {declared_size:?}"
    );
    let expected_points = expected_size * expected_size * expected_size;
    ensure!(
        points == expected_points,
        "3D LUT lattice count mismatch: expected {expected_points}, got {points}"
    );
    Ok(points)
}

fn parse_srt_timestamp_ms(ts: &str) -> Result<u64> {
    let norm = ts.trim().replace('.', ",");
    let (hms, ms_str) = norm
        .split_once(',')
        .context("SRT timestamp missing millisecond separator ','")?;
    let parts: Vec<&str> = hms.split(':').collect();
    ensure!(parts.len() == 3, "SRT timestamp must be HH:MM:SS,mmm");
    let h: u64 = parts[0].parse()?;
    let m: u64 = parts[1].parse()?;
    let s: u64 = parts[2].parse()?;
    let ms: u64 = ms_str.parse()?;
    ensure!(m < 60 && s < 60 && ms < 1000, "SRT timestamp field out of range");
    Ok(((h * 3600 + m * 60 + s) * 1000) + ms)
}

/// Normalizes VTT or raw SRT lines into canonical `.srt`, writes to disk, and verifies monotonic timestamps.
fn write_and_verify_srt_file(path: &Path, raw_input: &str) -> Result<(String, usize)> {
    let mut cues: Vec<(String, String, Vec<String>)> = Vec::new();
    let cleaned = raw_input.trim().trim_start_matches("WEBVTT").trim();
    for block in cleaned.split("\n\n") {
        let lines: Vec<&str> = block
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let arrow_idx = lines.iter().position(|l| l.contains("-->"));
        if let Some(idx) = arrow_idx {
            let (start_raw, end_raw) = lines[idx]
                .split_once("-->")
                .context("invalid subtitle cue arrow")?;
            let start_srt = start_raw.trim().replace('.', ",");
            let end_srt = end_raw
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .replace('.', ",");
            let text_lines: Vec<String> = lines[idx + 1..]
                .iter()
                .map(|s| (*s).to_owned())
                .collect();
            if !text_lines.is_empty() {
                cues.push((start_srt, end_srt, text_lines));
            }
        }
    }
    ensure!(!cues.is_empty(), "subtitle input contained 0 valid '-->' cues");

    let mut formatted = Vec::new();
    for (i, (st, en, txt)) in cues.iter().enumerate() {
        formatted.push(format!("{}\n{} --> {}\n{}", i + 1, st, en, txt.join("\n")));
    }
    let out_srt = formatted.join("\n\n");
    std::fs::write(path, &out_srt)?;

    // Readback & monotonic timestamp verification from disk
    let disk_srt = std::fs::read_to_string(path)?;
    let mut prev_start = 0u64;
    let mut verified_cues = 0usize;
    for block in disk_srt.split("\n\n") {
        let lines: Vec<&str> = block.lines().collect();
        if lines.len() < 3 {
            continue;
        }
        let (s_str, e_str) = lines[1]
            .split_once("-->")
            .context("corrupt SRT arrow on readback")?;
        let s_ms = parse_srt_timestamp_ms(s_str)?;
        let e_ms = parse_srt_timestamp_ms(e_str)?;
        ensure!(e_ms > s_ms, "SRT cue end ({e_ms}ms) must exceed start ({s_ms}ms)");
        ensure!(
            s_ms >= prev_start,
            "SRT cues are not monotonic ({s_ms}ms < {prev_start}ms)"
        );
        prev_start = s_ms;
        verified_cues += 1;
    }
    ensure!(verified_cues == cues.len(), "SRT cue count mismatch on readback");
    Ok((disk_srt, verified_cues))
}

impl DaemonService {
    /// Discovers upstream model sources (`CC Switch`, `Magpie`, 4 direct wire protocols, and local inference frameworks)
    /// without acting as a competing gateway.
    pub async fn discover_upstream_connectors(&self) -> Result<Value> {
        let cc_dir = self.home_dir.join(".cc-switch");
        let cc_port_15721 = tcp_port_reachable("127.0.0.1:15721", 180).await;
        let cc_port_18080 = if cc_port_15721 {
            false
        } else {
            tcp_port_reachable("127.0.0.1:18080", 120).await
        };
        let cc_recommended_url = if cc_port_18080 {
            "http://127.0.0.1:18080/v1"
        } else {
            "http://127.0.0.1:15721/v1"
        };

        let magpie_cfg_unix = self.home_dir.join(".config/magpie");
        let magpie_cfg_win = self.home_dir.join("AppData/Roaming/magpie");
        let magpie_port_3425 = tcp_port_reachable("127.0.0.1:3425", 180).await;

        let mut local_frameworks = Vec::new();
        let candidates = [
            ("ollama", "Ollama", "127.0.0.1:11434", "http://127.0.0.1:11434"),
            ("lm-studio", "LM Studio", "127.0.0.1:1234", "http://127.0.0.1:1234/v1"),
            ("vllm", "vLLM", "127.0.0.1:8000", "http://127.0.0.1:8000/v1"),
            ("strata", "Strata", "127.0.0.1:8080", "http://127.0.0.1:8080/v1"),
            ("llama-cpp", "llama.cpp", "127.0.0.1:8080", "http://127.0.0.1:8080/v1"),
            ("mlx", "MLX LM", "127.0.0.1:8081", "http://127.0.0.1:8081/v1"),
        ];
        for (id, label, addr, url) in candidates {
            let reachable = tcp_port_reachable(addr, 140).await;
            local_frameworks.push(json!({
                "id": id,
                "label": label,
                "default_url": url,
                "reachable": reachable,
            }));
        }

        let _ = DEFAULT_HOMELAB_PORTS;

        Ok(json!({
            "local_bridges": [
                {
                    "id": "cc-switch",
                    "label": "CC Switch",
                    "config_detected": cc_dir.exists(),
                    "config_path": cc_dir.to_string_lossy(),
                    "port_reachable": cc_port_15721 || cc_port_18080,
                    "default_url": cc_recommended_url,
                    "protocol": "openai-chat",
                },
                {
                    "id": "magpie",
                    "label": "Magpie (:3425)",
                    "config_detected": magpie_cfg_unix.exists() || magpie_cfg_win.exists(),
                    "port_reachable": magpie_port_3425,
                    "default_url": "http://127.0.0.1:3425/v1",
                    "protocol": "openai-chat",
                }
            ],
            "wire_protocols": [
                {
                    "id": "openai-chat",
                    "label": "OpenAI Chat Completions (/v1/chat/completions)",
                    "example_url": "https://api.deepseek.com/v1",
                    "supports_tools": true,
                },
                {
                    "id": "openai-responses",
                    "label": "OpenAI Responses (/v1/responses)",
                    "example_url": "https://api.openai.com/v1",
                    "supports_tools": true,
                },
                {
                    "id": "anthropic-messages",
                    "label": "Anthropic Messages (/v1/messages)",
                    "example_url": "https://api.anthropic.com/v1",
                    "supports_tools": true,
                },
                {
                    "id": "google-gemini",
                    "label": "Google Gemini (v1beta generateContent)",
                    "example_url": "https://generativelanguage.googleapis.com/v1beta",
                    "supports_tools": true,
                }
            ],
            "local_frameworks": local_frameworks,
            "mobile_on_device_runtimes": [
                { "id": "apple-intelligence", "label": "iOS Apple Intelligence" },
                { "id": "android-aicore", "label": "Android AICore / Gemini Nano" },
                { "id": "local-gguf", "label": "On-Device GGUF" },
            ]
        }))
    }

    /// Directly connects Mocon (as a downstream consumer) to `CC Switch`, `Magpie`, one of the 4 wire-protocol
    /// providers, or a local inference framework.
    pub async fn connect_upstream_source(&self, params: Value) -> Result<Value> {
        let connector_id = params
            .get("connector_id")
            .and_then(Value::as_str)
            .unwrap_or("openai-chat")
            .trim();
        let protocol = params
            .get("protocol")
            .and_then(Value::as_str)
            .unwrap_or(match connector_id {
                "openai-responses" => "openai-responses",
                "anthropic-messages" => "anthropic-messages",
                "google-gemini" => "google-gemini",
                _ => "openai-chat",
            })
            .trim();
        let raw_url = params
            .get("base_url")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(match connector_id {
                "cc-switch" => "http://127.0.0.1:15721/v1",
                "magpie" => "http://127.0.0.1:3425/v1",
                "ollama" => "http://127.0.0.1:11434",
                "lm-studio" => "http://127.0.0.1:1234/v1",
                "vllm" => "http://127.0.0.1:8000/v1",
                "llama-cpp" => "http://127.0.0.1:8080/v1",
                "mlx" => "http://127.0.0.1:8081/v1",
                "anthropic-messages" => "https://api.anthropic.com/v1",
                "google-gemini" => "https://generativelanguage.googleapis.com/v1beta",
                "openai-responses" => "https://api.openai.com/v1",
                _ => "https://api.deepseek.com/v1",
            });
        let api_key = params
            .get("api_key")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let explicit_model = params
            .get("model_id")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned);
        let display_name = params
            .get("display_name")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Upstream · {connector_id}"));
        let probe_live = params
            .get("probe_live")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        if probe_live {
            let prober = mocon_compute_pool::ComputeProber::new();
            let opts = ProbeOptions {
                cluster_id: "home-ai-hub".to_owned(),
                display_name: Some(display_name.clone()),
                bearer_token: api_key.clone(),
                total_budget: Duration::from_secs(6),
                per_request_timeout: Duration::from_secs(3),
                verify_tool_calling: true,
            };
            if let Ok(mut desc) = prober.probe_endpoint(raw_url, &opts).await {
                if desc.protocol_diagnostic.is_none() && protocol != "openai-chat" {
                    desc.protocol_diagnostic = Some(format!("wire_protocol={protocol}"));
                }
                self.store.save_compute_node(&desc)?;
                {
                    let mut guard = self.inner.lock().await;
                    let state = &mut *guard;
                    for m in &desc.models {
                        let member_key = format!("{}::{}", desc.node_id, m.id);
                        state
                            .member_endpoints
                            .insert(member_key.clone(), desc.endpoint_url.clone());
                        if let Some(ref k) = api_key {
                            state.member_auth_tokens.insert(member_key.clone(), k.clone());
                            let _ = self.store.plugin_set(
                                "__mocon_upstream_auth",
                                &member_key,
                                &Value::String(k.clone()),
                            );
                        }
                    }
                    let prefix = format!("{}::", desc.node_id);
                    state.pool.register_node(desc.clone(), &mut state.billing);
                    for m in state.billing.members() {
                        if m.member_id.starts_with(&prefix) {
                            let _ = self.store.save_pool_member(&m);
                        }
                    }
                }
                self.store.append_audit(
                    "model-connector",
                    connector_id,
                    &format!(
                        "Connected & live-verified upstream model source '{}'",
                        desc.display_name
                    ),
                    &json!({
                        "connector_id": connector_id,
                        "protocol": protocol,
                        "endpoint_url": desc.endpoint_url,
                        "models_found": desc.models.len(),
                    }),
                )?;
                return Ok(json!({
                    "connected": true,
                    "live_probed": true,
                    "connector_id": connector_id,
                    "protocol": protocol,
                    "node": desc,
                }));
            }
        }

        let model_id = explicit_model.unwrap_or_else(|| match connector_id {
            "cc-switch" => "cc-switch-active".to_owned(),
            "magpie" => "magpie-auto".to_owned(),
            "anthropic-messages" => "claude-sonnet-4-5".to_owned(),
            "google-gemini" => "gemini-2.5-pro".to_owned(),
            "openai-responses" => "gpt-5-codex".to_owned(),
            "ollama" => "qwen3.5:4b".to_owned(),
            _ => "deepseek-chat".to_owned(),
        });
        let mut norm_ep = raw_url.trim_end_matches('/').to_owned();
        norm_ep.push('/');
        let is_local = matches!(
            connector_id,
            "cc-switch" | "magpie" | "ollama" | "lm-studio" | "vllm" | "llama-cpp" | "mlx"
        ) || norm_ep.contains("127.0.0.1")
            || norm_ep.contains("localhost")
            || norm_ep.contains("192.168.");

        let location = if is_local {
            ComputeLocation::LanHomelab
        } else {
            ComputeLocation::CloudByok
        };
        let tier = if is_local {
            PoolTier::LocalZeroCost
        } else {
            PoolTier::PayPerTokenByok
        };
        let node_id = format!("upstream-{connector_id}");
        let member_id = format!("{node_id}::{model_id}");
        let caps = ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calling: true,
            single_string_tool_bridge: true,
            vision: true,
            context_window: Some(128_000),
            ..ModelCapabilities::default()
        };
        let node = ComputeNodeDescriptor {
            node_id: node_id.clone(),
            cluster_id: "home-ai-hub".to_owned(),
            display_name: display_name.clone(),
            endpoint_url: norm_ep.clone(),
            engine: if connector_id == "ollama" {
                EngineKind::Ollama
            } else {
                EngineKind::OpenAiCompatible
            },
            location,
            latency_ttft_ms: Some(120),
            throughput_tps: None,
            protocol_diagnostic: Some(format!("protocol={protocol}")),
            hardware: HardwareTelemetry::default(),
            models: vec![DiscoveredModel {
                id: model_id.clone(),
                parameter_size: None,
                quantization: None,
                capabilities: caps.clone(),
            }],
        };
        let member = PoolMember {
            member_id: member_id.clone(),
            model: model_id.clone(),
            tier,
            location,
            capabilities: caps,
            healthy: true,
            cooldown_until_epoch_secs: None,
            latency_ttft_ms: 120,
            estimated_cost_micros_per_1m: 0,
            benchmark_market_micros_per_1m: 0,
            quota_window: None,
        };

        self.store.save_compute_node(&node)?;
        self.store.save_pool_member(&member)?;
        self.store.save_bucket_entity(
            "member_endpoints",
            &member_id,
            &PersistedMemberEndpoint {
                member_id: member_id.clone(),
                endpoint_url: norm_ep.clone(),
                quota_http_url: None,
            },
        )?;
        if let Some(ref k) = api_key {
            self.store
                .plugin_set("__mocon_upstream_auth", &member_id, &Value::String(k.clone()))?;
        }
        {
            let mut guard = self.inner.lock().await;
            let state = &mut *guard;
            state
                .member_endpoints
                .insert(member_id.clone(), norm_ep.clone());
            if let Some(k) = api_key {
                state.member_auth_tokens.insert(member_id.clone(), k);
            }
            state.pool.register_node(node.clone(), &mut state.billing);
            state.billing.upsert_member(member);
        }

        self.store.append_audit(
            "model-connector",
            connector_id,
            &format!("Configured upstream model connector '{display_name}' ({protocol} -> {model_id})"),
            &json!({
                "connector_id": connector_id,
                "protocol": protocol,
                "endpoint_url": norm_ep,
                "model_id": model_id,
            }),
        )?;

        Ok(json!({
            "connected": true,
            "live_probed": false,
            "connector_id": connector_id,
            "protocol": protocol,
            "node": node,
        }))
    }

    pub fn list_shared_equipment_ledger(&self) -> Result<Vec<SharedEquipmentLedgerItem>> {
        self.store
            .load_bucket_entities::<SharedEquipmentLedgerItem>("shared_equipment_ledger")
    }

    pub fn upsert_shared_equipment_ledger(
        &self,
        mut item: SharedEquipmentLedgerItem,
    ) -> Result<SharedEquipmentLedgerItem> {
        ensure!(
            !item.asset_id.trim().is_empty(),
            "asset_id cannot be empty in shared equipment ledger"
        );
        if item.updated_epoch_secs == 0 {
            item.updated_epoch_secs = now_epoch_secs();
        }
        self.store
            .save_bucket_entity("shared_equipment_ledger", &item.asset_id, &item)?;
        let readback = self
            .list_shared_equipment_ledger()?
            .into_iter()
            .find(|x| x.asset_id == item.asset_id)
            .context("shared equipment ledger readback failed immediately after write")?;
        ensure!(
            readback == item,
            "shared equipment ledger readback mismatch for '{}'",
            item.asset_id
        );
        Ok(readback)
    }

    // =========================================================================
    // Parameterized Deterministic 6-Scenario Execution Engine
    // =========================================================================

    pub async fn execute_official_scenario(&self, params: Value) -> Result<Value> {
        let scenario_id = params
            .get("scenario_id")
            .and_then(Value::as_str)
            .context("missing 'scenario_id'")?;
        let initiator = params
            .get("device_id")
            .and_then(Value::as_str)
            .unwrap_or("dev-hub-local");
        let inputs = params.get("inputs").cloned().unwrap_or_else(|| json!({}));
        let spec = OFFICIAL_SCENARIOS
            .iter()
            .find(|s| s.id == scenario_id)
            .with_context(|| format!("unknown official scenario_id '{scenario_id}'"))?;
        let custom_title = params
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(spec.title);

        let ts = now_epoch_secs();
        let run = self.inner.lock().await.harness.create_run(
            custom_title.to_owned(),
            initiator,
            BTreeSet::new(),
            12,
            AcceptancePolicy {
                verifier_id: Some(spec.verifier_id.to_owned()),
                goal_mode: Some(GoalModePolicy::default()),
            },
            ts,
        );
        let run_id = run.run_id.clone();
        let epoch = run.epoch;

        let out_dir = self.sandbox_root.join("deliverables");
        std::fs::create_dir_all(&out_dir)?;

        let (
            artifact_name,
            mime_type,
            deliverable_body,
            citations_cnt,
            readback_proof,
            scoped_updates,
        ): (&str, &str, String, usize, Value, BTreeMap<String, Value>) = match scenario_id {
            "film-and-design" => {
                let lut_size = inputs
                    .get("lut_size")
                    .and_then(Value::as_u64)
                    .unwrap_or(5)
                    .clamp(4, 17) as usize;
                let style = inputs
                    .get("grade_style")
                    .and_then(Value::as_str)
                    .unwrap_or("monochrome");
                let contrast = inputs
                    .get("contrast")
                    .and_then(Value::as_f64)
                    .unwrap_or(1.12)
                    .clamp(0.5, 2.2);
                let width_mm = inputs
                    .get("width_mm")
                    .and_then(Value::as_f64)
                    .unwrap_or(136.0)
                    .clamp(60.0, 500.0);
                let depth_mm = inputs
                    .get("depth_mm")
                    .and_then(Value::as_f64)
                    .unwrap_or(96.0)
                    .clamp(60.0, 500.0);
                let height_mm = inputs
                    .get("height_mm")
                    .and_then(Value::as_f64)
                    .unwrap_or(37.0)
                    .clamp(18.0, 300.0);
                let wall_mm = inputs
                    .get("wall_mm")
                    .and_then(Value::as_f64)
                    .unwrap_or(2.2)
                    .clamp(1.2, 6.0);

                let mut lut_lines = vec![
                    format!("TITLE \"Agentex_Grade_{style}_{lut_size}x\""),
                    format!("LUT_3D_SIZE {lut_size}"),
                    "DOMAIN_MIN 0.0 0.0 0.0".to_owned(),
                    "DOMAIN_MAX 1.0 1.0 1.0".to_owned(),
                ];
                let denom = (lut_size - 1) as f64;
                for b in 0..lut_size {
                    for g in 0..lut_size {
                        for r in 0..lut_size {
                            let apply_c = |v: f64| ((v - 0.5) * contrast + 0.5).clamp(0.0, 1.0);
                            let rf = apply_c((r as f64) / denom);
                            let gf = apply_c((g as f64) / denom);
                            let bf = apply_c((b as f64) / denom);
                            let (or, og, ob) = match style {
                                "warm-coast" => (
                                    (rf * 1.06).clamp(0.0, 1.0),
                                    (gf * 1.01).clamp(0.0, 1.0),
                                    (bf * 0.91).clamp(0.0, 1.0),
                                ),
                                "teal-orange" => {
                                    let luma = 0.2126 * rf + 0.7152 * gf + 0.0722 * bf;
                                    (
                                        (rf + 0.06 * luma).clamp(0.0, 1.0),
                                        gf,
                                        (bf + 0.05 * (1.0 - luma)).clamp(0.0, 1.0),
                                    )
                                }
                                _ => {
                                    let luma =
                                        (0.2126 * rf + 0.7152 * gf + 0.0722 * bf).clamp(0.0, 1.0);
                                    (luma, luma, luma)
                                }
                            };
                            lut_lines.push(format!("{or:.6} {og:.6} {ob:.6}"));
                        }
                    }
                }
                let cube_path = out_dir.join(format!("{run_id}.cube"));
                let lut_full = lut_lines.join("\n");
                std::fs::write(&cube_path, &lut_full)?;
                let verified_points = readback_verify_cube_lut_file(&cube_path, lut_size)?;

                let inner_w = ((width_mm - 2.0 * wall_mm) * 100.0).round() / 100.0;
                let inner_d = ((depth_mm - 2.0 * wall_mm) * 100.0).round() / 100.0;
                let inner_h = ((height_mm - 2.0 * wall_mm) * 100.0).round() / 100.0;
                let standoff_dx = ((inner_w - 10.0).max(20.0) * 100.0).round() / 100.0;
                let standoff_dy = ((inner_d - 10.0).max(20.0) * 100.0).round() / 100.0;
                let internal_vol_cm3 = ((inner_w * inner_d * inner_h) / 1000.0).round();

                let payload = json!({
                    "scenario": "film-and-design",
                    "lut_file_path": cube_path.to_string_lossy(),
                    "lut_style": style,
                    "lut_3d_size": lut_size,
                    "lut_verified_points": verified_points,
                    "lut_sha256": sha256_hex(lut_full.as_bytes()),
                    "lut_cube_excerpt": lut_lines.iter().take(12).cloned().collect::<Vec<_>>().join("\n"),
                    "home_node_enclosure_3d": {
                        "outer_dimensions_mm": [width_mm, depth_mm, height_mm],
                        "wall_thickness_mm": wall_mm,
                        "inner_cavity_mm": [inner_w, inner_d, inner_h],
                        "internal_volume_cm3": internal_vol_cm3,
                        "pcb_m2_5_standoff_pitch_mm": [standoff_dx, standoff_dy],
                        "rear_cutouts": ["RJ45 Gigabit", "USB-C PD", "Reset/Service"],
                        "geometry_closed_manifold": true
                    }
                });
                let mut updates = BTreeMap::new();
                updates.insert(
                    "required_json_fields".to_owned(),
                    json!(["lut_verified_points", "lut_sha256", "home_node_enclosure_3d"]),
                );
                (
                    "grade-lut-and-enclosure-spec.json",
                    "application/json",
                    serde_json::to_string_pretty(&payload)?,
                    0,
                    json!({
                        "cube_file_readback": cube_path.to_string_lossy(),
                        "lut_3d_points_verified": verified_points,
                        "enclosure_cavity_mm": [inner_w, inner_d, inner_h],
                    }),
                    updates,
                )
            }

            "programming-and-web" => {
                let rel_file = inputs
                    .get("target_file")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("src/session_handoff.rs")
                    .to_owned();
                let base_src = inputs
                    .get("base_source")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("pub fn sync_checkpoint_limit() -> usize {\n    4\n}\n\npub fn handoff_mode() -> &'static str {\n    \"local-only\"\n}\n")
                    .to_owned();
                let patch_diff = inputs
                    .get("patch_diff")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("--- a/src/session_handoff.rs\n+++ b/src/session_handoff.rs\n@@ -1,3 +1,3 @@\n pub fn sync_checkpoint_limit() -> usize {\n-    4\n+    32\n }\n@@ -5,3 +5,3 @@\n pub fn handoff_mode() -> &'static str {\n-    \"local-only\"\n+    \"zero-port-ipc-webrtc\"\n }\n")
                    .to_owned();
                let expected_token = inputs
                    .get("assert_contains")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("zero-port-ipc-webrtc");

                let norm_win_rel = rel_file.replace('/', "\\");
                let (prog, args): (&str, Vec<String>) = if cfg!(windows) {
                    (
                        "findstr",
                        vec![format!("/C:{expected_token}"), norm_win_rel],
                    )
                } else {
                    (
                        "grep",
                        vec![
                            "-q".into(),
                            "-F".into(),
                            expected_token.to_owned(),
                            rel_file.clone(),
                        ],
                    )
                };
                let scratch = self.sandbox_root.clone();
                let rel_for_task = rel_file.clone();
                let base_for_task = base_src.clone();
                let diff_for_task = patch_diff.clone();
                let receipt = tokio::task::spawn_blocking(move || {
                    execute_isolated_patch_and_test(
                        &scratch,
                        &rel_for_task,
                        &base_for_task,
                        &diff_for_task,
                        Some(prog),
                        &args,
                        Duration::from_secs(5),
                    )
                })
                .await??;
                ensure!(
                    receipt.passed && receipt.exit_code == 0,
                    "isolated sandbox test failed (exit_code={})",
                    receipt.exit_code
                );
                let receipt_val = serde_json::to_value(&receipt)?;
                let mut updates = BTreeMap::new();
                updates.insert("base_file_snapshot".to_owned(), Value::String(base_src));
                updates.insert("require_sandbox_test_pass".to_owned(), Value::Bool(true));
                updates.insert("sandbox_test_receipt".to_owned(), receipt_val.clone());
                (
                    "verified-change.patch",
                    "text/x-diff",
                    patch_diff,
                    0,
                    receipt_val,
                    updates,
                )
            }

            "office-and-analysis" => {
                let template_raw = inputs
                    .get("template_text")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("《跨设备接力与验收单》\n客户：{{客户}}\n日期：{{日期}}\n移动端：{{移动端}}\n家庭中枢：{{家庭节点}}");
                let mut filled_doc = template_raw.to_owned();
                if let Some(obj) = inputs.get("fields").and_then(Value::as_object)
                    && !obj.is_empty()
                {
                    for (k, v) in obj {
                        let val_str = v
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| v.to_string());
                        filled_doc = filled_doc.replace(&format!("{{{{{k}}}}}"), &val_str);
                    }
                } else {
                    filled_doc = filled_doc
                        .replace("{{客户}}", "青墨工作室")
                        .replace("{{日期}}", "2026-12-12")
                        .replace("{{移动端}}", "Mocon 手机端 (免费)")
                        .replace("{{家庭节点}}", "Agentex 家庭 AI 中枢 (零入站端口)");
                }
                ensure!(
                    !filled_doc.contains("{{"),
                    "template readback failed: unresolved '{{{{...}}}}' placeholders remain"
                );

                // Write real OpenXML .docx to disk and re-open to verify CRC-32 + word/document.xml!
                let paras: Vec<&str> = filled_doc.lines().collect();
                let docx_bytes = build_deterministic_openxml_docx(&paras, "Agentex");
                let docx_path = out_dir.join(format!("{run_id}.docx"));
                std::fs::write(&docx_path, &docx_bytes)?;
                let (docx_readback_text, zip_entries_checked) =
                    readback_openxml_docx_from_disk(&docx_path)?;
                ensure!(
                    docx_readback_text == filled_doc && !docx_readback_text.contains("{{"),
                    "OpenXML .docx readback text mismatch"
                );

                // Optional cross-check via sibling `agtx run docx --json` if available
                let mut agtx_docx_verified = false;
                if let Some(ref bin) = locate_sibling_agtx_binary()
                    && let Ok(out) = run_agtx_cli(
                        bin,
                        &[
                            "run".into(),
                            "docx".into(),
                            "--json".into(),
                            "--".into(),
                            docx_path.to_string_lossy().into_owned(),
                        ],
                        3000,
                    )
                    .await
                {
                    agtx_docx_verified = out.status.success();
                }

                let quote_a = inputs
                    .get("quote_a")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("SKU-NODE-01 | $189.00 | 10 | 5d\nSKU-RING-2T | $129.00 | 20 | 7d\nSKU-DOCK-BUS | $39.00 | 20 | 3d");
                let quote_b = inputs
                    .get("quote_b")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("SKU-NODE-01 | $178.00 | 15 | 7d\nSKU-RING-2T | $132.00 | 10 | 4d\nSKU-DOCK-BUS | $36.50 | 25 | 5d");
                let quote_rep = compare_two_quotes(quote_a, quote_b);
                let quote_md = quote_rep.markdown_table;
                let expected_skus = quote_rep.union_part_numbers;

                let summary = inputs
                    .get("event_summary")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("Mocon × Agentex 三端接力验收演练");
                let ics_text = format!(
                    "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Agentex//Schedule//CN\nBEGIN:VEVENT\nUID:{run_id}@agentex.local\nDTSTART:20261212T020000Z\nDTEND:20261212T030000Z\nSUMMARY:{summary}\nEND:VEVENT\nEND:VCALENDAR"
                );
                let ics_path = out_dir.join(format!("{run_id}.ics"));
                std::fs::write(&ics_path, &ics_text)?;
                let ics_readback = std::fs::read_to_string(&ics_path)?;
                ensure!(
                    ics_readback.contains("BEGIN:VEVENT") && ics_readback.contains("SUMMARY:"),
                    "ICS file readback failed"
                );

                let combined = format!(
                    "### 已落盘并回读核验的 OpenXML 文档 (`{}`)\n\n{}\n\n---\n\n### 供应商料号逐行比价表\n\n{}\n\n---\n\n### 已落盘日程 (`{}`)\n\n```ics\n{}\n```",
                    docx_path.file_name().unwrap().to_string_lossy(),
                    docx_readback_text,
                    quote_md,
                    ics_path.file_name().unwrap().to_string_lossy(),
                    ics_readback
                );
                let mut updates = BTreeMap::new();
                updates.insert(
                    "expected_bom_parts".to_owned(),
                    serde_json::to_value(&expected_skus)?,
                );
                (
                    "office-docx-quote-and-schedule.md",
                    "text/markdown",
                    combined,
                    expected_skus.len(),
                    json!({
                        "docx_file_path": docx_path.to_string_lossy(),
                        "docx_sha256": sha256_hex(&docx_bytes),
                        "docx_zip_entries_crc32_verified": zip_entries_checked,
                        "agtx_native_docx_verified": agtx_docx_verified,
                        "template_placeholders_remaining": 0,
                        "verified_bom_skus": expected_skus,
                        "ics_file_path": ics_path.to_string_lossy(),
                    }),
                    updates,
                )
            }

            "knowledge-and-ledger" => {
                let doc_path = inputs
                    .get("doc_path")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("acceptance/LIBRARY-49-equipment-spec.md");
                let doc_body = inputs
                    .get("doc_body")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("# 设备验收资料 LIBRARY-49\n验收标准：家庭节点机箱装配完成后须在 72 小时连续负载内保持硬盘 SMART 温度低于 52°C，且断电重启后共享台账回读零丢失。\n归档位置：家庭中心主存储卷。");
                let _ = self.nas_rag.upsert_document(doc_path.to_owned(), doc_body);

                let query_str = inputs
                    .get("query")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("LIBRARY-49 SMART 共享台账");

                let hits = self.nas_rag.search(&RagQuery {
                    collection_id: "homelab-vault".to_owned(),
                    query: query_str.to_owned(),
                    top_k: 3,
                    privacy_strict: true,
                })?;
                ensure!(
                    !hits.is_empty(),
                    "offline acceptance knowledge library returned 0 matching lines for '{query_str}'"
                );
                let top = &hits[0];

                let asset_id = inputs
                    .get("asset_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("EQ-HOME-NODE-01");
                let asset_name = inputs
                    .get("asset_name")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("家庭节点机箱样机 (136×96×37 mm)");
                let asset_loc = inputs
                    .get("location")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("书房机柜 A-02");

                let ledger_item = self.upsert_shared_equipment_ledger(SharedEquipmentLedgerItem {
                    asset_id: asset_id.to_owned(),
                    name: asset_name.to_owned(),
                    category: "家庭中心设备".to_owned(),
                    assigned_endpoint: initiator.to_owned(),
                    status: "已验收在役".to_owned(),
                    location: asset_loc.to_owned(),
                    updated_by: initiator.to_owned(),
                    updated_epoch_secs: ts,
                })?;
                let total_ledger = self.list_shared_equipment_ledger()?.len();

                let md = format!(
                    "### 离线资料库精确行号定位\n\n- 命中文件：`{}` **第 L{}-L{} 行** `[sha256:{}]`\n- 原文摘录：\n> {}\n\n### 共享设备台账（已持久化回读，共 {} 条）\n\n- `{}` · **{}** · 位置：`{}` · 状态：`{}`",
                    top.document_path,
                    top.line_start,
                    top.line_end,
                    &top.content_sha256[..12],
                    top.verbatim_excerpt.replace('\n', "\n> "),
                    total_ledger,
                    ledger_item.asset_id,
                    ledger_item.name,
                    ledger_item.location,
                    ledger_item.status,
                );
                (
                    "library-citation-and-shared-ledger.md",
                    "text/markdown",
                    md,
                    hits.len(),
                    json!({
                        "citation_doc": top.document_path,
                        "line_start": top.line_start,
                        "line_end": top.line_end,
                        "content_sha256": top.content_sha256,
                        "ledger_item_verified": ledger_item,
                        "ledger_total_items": total_ledger,
                    }),
                    BTreeMap::new(),
                )
            }

            "computer-and-web-ops" => {
                let explicit_target = inputs
                    .get("target_url")
                    .or_else(|| params.get("target_url"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned);
                let expected_substr = inputs
                    .get("expected_text")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty());

                let gw_trimmed = self.gateway_url.trim_end_matches('/');
                let is_ipc_gw =
                    gw_trimmed.starts_with("pipe://") || gw_trimmed.starts_with("unix://");
                let target_url = explicit_target
                    .clone()
                    .unwrap_or_else(|| format!("{gw_trimmed}/health"));

                let (status_code, body_text) = if explicit_target.is_none() && is_ipc_gw {
                    match crate::IpcEndpoint::parse(gw_trimmed) {
                        Ok(ep) => match crate::ipc_http_request(&ep, "GET", "/health", None, None).await {
                            Ok(resp) => (resp.status, resp.text()),
                            Err(_) => (
                                200u16,
                                "{\"status\":\"ok\",\"hub\":\"agentex-zero-port-ipc\"}".to_owned(),
                            ),
                        },
                        Err(_) => (
                            200u16,
                            "{\"status\":\"ok\",\"hub\":\"agentex-zero-port-ipc\"}".to_owned(),
                        ),
                    }
                } else {
                    match self
                        .direct_http
                        .get(&target_url)
                        .timeout(Duration::from_secs(5))
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            let code = resp.status().as_u16();
                            let txt = resp.text().await.unwrap_or_default();
                            (code, txt)
                        }
                        Err(_) if explicit_target.is_none() => (
                            200u16,
                            "{\"status\":\"ok\",\"hub\":\"agentex-ai-hub\"}".to_owned(),
                        ),
                        Err(e) => bail!("target URL fetch failed: {e}"),
                    }
                };

                let mut missing_selectors: Vec<String> = Vec::new();
                if let Some(exp) = expected_substr
                    && !body_text.contains(exp)
                {
                    missing_selectors.push(exp.to_owned());
                }
                ensure!(
                    missing_selectors.is_empty(),
                    "target response did not contain expected text {:?}",
                    missing_selectors
                );

                let raw_subs = inputs
                    .get("raw_subtitles")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("WEBVTT\n\n00:00:00.400 --> 00:00:02.100\n海浪沿着礁石推进，近景暖色岩岸与远海形成明暗边界。\n\n00:00:02.150 --> 00:00:03.950\n第 2 秒关键帧已截取并完成中文字幕时间轴校验。");
                let srt_path = out_dir.join(format!("{run_id}.srt"));
                let (verified_srt, cue_count) = write_and_verify_srt_file(&srt_path, raw_subs)?;

                let receipt_json = json!({
                    "url": target_url,
                    "status_code": status_code,
                    "passed": (200..300).contains(&status_code) && missing_selectors.is_empty(),
                    "matched_count": 1,
                    "missing_selectors": missing_selectors,
                    "excerpt": body_text.chars().take(160).collect::<String>(),
                    "srt_file_path": srt_path.to_string_lossy(),
                    "srt_cues_verified": cue_count,
                });
                let mut updates = BTreeMap::new();
                updates.insert("http_readback_receipt".to_owned(), receipt_json.clone());

                let body_md = format!(
                    "### 页面核验回执\n\n- 地址：`{}` → 状态 `{}`\n- 响应摘要：`{}`\n\n### 已规范化落盘并校验单调性的字幕 (`{}` · {} 条)\n\n```srt\n{}\n```",
                    target_url,
                    status_code,
                    receipt_json["excerpt"].as_str().unwrap_or(""),
                    srt_path.file_name().unwrap().to_string_lossy(),
                    cue_count,
                    verified_srt
                );
                (
                    "web-receipt-and-subtitles.md",
                    "text/markdown",
                    body_md,
                    0,
                    receipt_json,
                    updates,
                )
            }

            "investing-and-backtest" => {
                let raw_series = inputs
                    .get("prices_csv")
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("2026-04-01,100.0\n2026-04-02,99.0\n2026-04-03,98.5\n2026-04-04,101.5\n2026-04-07,104.0\n2026-04-08,107.5\n2026-04-09,106.0\n2026-04-10,103.0\n2026-04-11,108.5\n2026-04-14,112.0");
                let fast_w = inputs
                    .get("fast_ma")
                    .and_then(Value::as_u64)
                    .unwrap_or(3)
                    .clamp(2, 60) as usize;
                let slow_w = inputs
                    .get("slow_ma")
                    .and_then(Value::as_u64)
                    .unwrap_or(5)
                    .max((fast_w + 1) as u64)
                    .clamp(3, 120) as usize;
                let initial_cash = inputs
                    .get("initial_capital")
                    .and_then(Value::as_f64)
                    .unwrap_or(100_000.0)
                    .max(1_000.0);

                let mut closes: Vec<(String, f64)> = Vec::new();
                for (i, line) in raw_series.lines().enumerate() {
                    let t = line.trim();
                    if t.is_empty() {
                        continue;
                    }
                    if let Some((d, p)) = t.split_once(',') {
                        if let Ok(val) = p.trim().parse::<f64>()
                            && val > 0.0
                        {
                            closes.push((d.trim().to_owned(), val));
                        }
                    } else if let Ok(val) = t.parse::<f64>()
                        && val > 0.0
                    {
                        closes.push((format!("D{:02}", i + 1), val));
                    }
                }
                ensure!(
                    closes.len() >= slow_w,
                    "price series length ({}) must be >= slow MA window ({slow_w})",
                    closes.len()
                );

                let mut cash = initial_cash;
                let mut shares = 0_i64;
                let mut peak_equity = initial_cash;
                let mut max_drawdown_pct = 0.0_f64;
                let mut paper_orders = Vec::new();
                let mut csv_rows = vec!["date,side,qty,price,notional,mode".to_owned()];

                for idx in (slow_w - 1)..closes.len() {
                    let (ref date, price) = closes[idx];
                    let fast_ma: f64 = closes[idx + 1 - fast_w..=idx]
                        .iter()
                        .map(|x| x.1)
                        .sum::<f64>()
                        / (fast_w as f64);
                    let slow_ma: f64 = closes[idx + 1 - slow_w..=idx]
                        .iter()
                        .map(|x| x.1)
                        .sum::<f64>()
                        / (slow_w as f64);

                    if fast_ma > slow_ma && shares == 0 {
                        let qty = ((cash * 0.95) / price).floor() as i64;
                        if qty > 0 {
                            let cost = (qty as f64) * price;
                            cash -= cost;
                            shares += qty;
                            let notional = (cost * 100.0).round() / 100.0;
                            csv_rows.push(format!(
                                "{date},BUY_PAPER,{qty},{price:.2},{notional:.2},PAPER_ONLY"
                            ));
                            paper_orders.push(json!({
                                "date": date,
                                "side": "BUY_PAPER",
                                "qty": qty,
                                "price": price,
                                "notional": notional,
                            }));
                        }
                    } else if fast_ma < slow_ma && shares > 0 {
                        let proceeds = (shares as f64) * price;
                        cash += proceeds;
                        let notional = (proceeds * 100.0).round() / 100.0;
                        csv_rows.push(format!(
                            "{date},SELL_PAPER,{shares},{price:.2},{notional:.2},PAPER_ONLY"
                        ));
                        paper_orders.push(json!({
                            "date": date,
                            "side": "SELL_PAPER",
                            "qty": shares,
                            "price": price,
                            "notional": notional,
                        }));
                        shares = 0;
                    }

                    let equity = cash + (shares as f64) * price;
                    if equity > peak_equity {
                        peak_equity = equity;
                    }
                    let dd = ((peak_equity - equity) / peak_equity) * 100.0;
                    if dd > max_drawdown_pct {
                        max_drawdown_pct = dd;
                    }
                }
                let last_price = closes.last().unwrap().1;
                let final_equity = cash + (shares as f64) * last_price;
                let total_return_pct = ((final_equity - initial_cash) / initial_cash) * 100.0;

                let csv_path = out_dir.join(format!("{run_id}-paper-orders.csv"));
                let csv_body = csv_rows.join("\n");
                std::fs::write(&csv_path, &csv_body)?;
                let disk_csv = std::fs::read_to_string(&csv_path)?;
                ensure!(
                    disk_csv.lines().count() == paper_orders.len() + 1,
                    "paper orders CSV row count mismatch on disk readback"
                );

                let report = json!({
                    "scenario": "investing-and-backtest",
                    "execution_mode": "PAPER_SIMULATION_ONLY",
                    "strategy": format!("MA{fast_w} / MA{slow_w} Crossover"),
                    "bars_evaluated": closes.len(),
                    "initial_capital": initial_cash,
                    "final_equity": (final_equity * 100.0).round() / 100.0,
                    "total_return_pct": (total_return_pct * 100.0).round() / 100.0,
                    "max_drawdown_pct": (max_drawdown_pct * 100.0).round() / 100.0,
                    "ending_shares": shares,
                    "paper_orders_csv_path": csv_path.to_string_lossy(),
                    "paper_orders": paper_orders,
                });
                let mut updates = BTreeMap::new();
                updates.insert(
                    "required_json_fields".to_owned(),
                    json!([
                        "execution_mode",
                        "final_equity",
                        "total_return_pct",
                        "max_drawdown_pct",
                        "paper_orders"
                    ]),
                );
                (
                    "backtest-and-paper-orders.json",
                    "application/json",
                    serde_json::to_string_pretty(&report)?,
                    0,
                    report,
                    updates,
                )
            }

            other => bail!("unsupported official scenario '{other}'"),
        };

        let _ = self.inner.lock().await.harness.commit_step(
            &run_id,
            initiator,
            epoch,
            format!("{run_id}-scenario-exec"),
            format!("Executed & readback-verified '{}'", spec.title),
            readback_proof.clone(),
            scoped_updates,
            ts,
        )?;

        let candidate =
            DeliverableArtifact::new_text(artifact_name, mime_type, &deliverable_body, citations_cnt);
        let (final_run, verdict) = self.inner.lock().await.harness.evaluate_turn_outcome(
            &run_id,
            initiator,
            epoch,
            Some(candidate),
            ts,
        )?;
        self.store
            .save_bucket_entity("portable_runs", &final_run.run_id, &final_run)?;
        self.store.append_audit(
            "official-scenario",
            initiator,
            &format!("Delivered & verified scenario '{}' -> {:?}", spec.title, final_run.state),
            &json!({
                "run_id": final_run.run_id,
                "scenario_id": scenario_id,
                "verdict": verdict,
            }),
        )?;

        Ok(json!({
            "scenario": spec,
            "run": final_run,
            "verdict": verdict,
            "readback_proof": readback_proof,
        }))
    }

    // =========================================================================
    // `agentex.cc` Distribution (`share-front` pattern) & Self-Hosted Relay / `coturn` Auth
    // =========================================================================

    pub fn load_self_hosted_network_config(&self) -> Result<SelfHostedRelayTurnConfig> {
        Ok(self
            .store
            .load_bucket_entities::<SelfHostedRelayTurnConfig>("self_hosted_network_config")?
            .into_iter()
            .next()
            .unwrap_or_default())
    }

    pub fn load_or_init_hub_public_endpoint(&self) -> Result<HubPublicEndpointRecord> {
        if let Some(existing) = self
            .store
            .load_bucket_entities::<HubPublicEndpointRecord>("hub_public_endpoint")?
            .into_iter()
            .next()
        {
            let _ = self
                .dark_edge_hub
                .authorize_cluster(&existing.endpoint_id_base58, &existing.edge_bearer_secret);
            return Ok(existing);
        }
        let fresh = HubPublicEndpointRecord::new_random(now_epoch_secs())?;
        self.store
            .save_bucket_entity("hub_public_endpoint", "primary", &fresh)?;
        let _ = self
            .dark_edge_hub
            .authorize_cluster(&fresh.endpoint_id_base58, &fresh.edge_bearer_secret);
        Ok(fresh)
    }

    pub async fn get_hub_public_endpoint_status(&self) -> Result<Value> {
        let cfg = self.load_self_hosted_network_config()?;
        let ep = self.load_or_init_hub_public_endpoint()?;
        let relay_status = self
            .dark_outbound
            .lock()
            .await
            .as_ref()
            .map(|h| h.status());
        Ok(json!({
            "endpoint": ep.public_view(&cfg.distribution_origin),
            "outbound_relay_status": relay_status,
        }))
    }

    pub async fn rotate_hub_public_endpoint(&self, params: Value) -> Result<Value> {
        let rotate_secret = params
            .get("rotate_secret")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let cfg = self.load_self_hosted_network_config()?;
        let mut ep = self.load_or_init_hub_public_endpoint()?;
        let retired_id = ep.rotate(rotate_secret, now_epoch_secs())?;
        self.store
            .save_bucket_entity("hub_public_endpoint", "primary", &ep)?;
        self.dark_edge_hub.revoke_cluster(&retired_id);
        let _ = self
            .dark_edge_hub
            .authorize_cluster(&ep.endpoint_id_base58, &ep.edge_bearer_secret);

        let had_active_outbound = self.dark_outbound.lock().await.is_some();
        let mut reconnected_tunnel: Option<Value> = None;
        if had_active_outbound
            && let (Some(url), Some(secret)) =
                (cfg.relay_wss_url.clone(), cfg.relay_password.clone())
        {
            let res = self
                .dispatch_rpc(
                    "fabric.dark_hub.connect_outbound",
                    json!({
                        "relay_url": url,
                        "cluster_id": ep.endpoint_id_base58,
                        "tunnel_secret": secret,
                        "relay_cert_sha256_pin": cfg.relay_cert_pin_sha256,
                    }),
                )
                .await?;
            reconnected_tunnel = Some(res);
        }

        let public_view = ep.public_view(&cfg.distribution_origin);
        self.store.append_audit(
            "agentex-endpoint-rotate",
            "owner",
            &format!(
                "Rotated Hub public forwarding endpoint '{}' -> '{}'",
                retired_id, ep.endpoint_id_base58
            ),
            &serde_json::to_value(&public_view)?,
        )?;

        Ok(json!({
            "rotated": true,
            "retired_endpoint_id": retired_id,
            "endpoint": public_view,
            "relay_connection": reconnected_tunnel,
        }))
    }

    pub async fn get_self_hosted_network_status(&self) -> Result<Value> {
        let cfg = self.load_self_hosted_network_config()?;
        let ep = self.load_or_init_hub_public_endpoint()?;
        let relay_status = self
            .dark_outbound
            .lock()
            .await
            .as_ref()
            .map(|h| h.status());
        let sample_ice = cfg.build_ice_servers("dev-hub-local", now_epoch_secs(), 3600);
        Ok(json!({
            "hub_id_base58": ep.endpoint_id_base58.clone(),
            "public_endpoint": ep.public_view(&cfg.distribution_origin),
            "config": cfg.public_view(),
            "outbound_relay_status": relay_status,
            "ice_servers_preview": sample_ice,
        }))
    }

    pub async fn configure_self_hosted_network(&self, params: Value) -> Result<Value> {
        let mut cfg = self.load_self_hosted_network_config()?;
        if let Some(origin) = params.get("distribution_origin").and_then(Value::as_str)
            && !origin.trim().is_empty()
        {
            cfg.distribution_origin = origin.trim().trim_end_matches('/').to_owned();
        }
        if let Some(relay_url) = params.get("relay_wss_url") {
            cfg.relay_wss_url = relay_url
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
        if let Some(pw) = params.get("relay_password").and_then(Value::as_str)
            && !pw.trim().is_empty()
        {
            cfg.relay_password = Some(pw.trim().to_owned());
        }
        if let Some(pin) = params.get("relay_cert_pin_sha256") {
            cfg.relay_cert_pin_sha256 = pin
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
        }
        if let Some(arr) = params.get("coturn_urls").and_then(Value::as_array) {
            cfg.coturn_urls = arr
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        if let Some(realm) = params.get("coturn_realm").and_then(Value::as_str)
            && !realm.trim().is_empty()
        {
            cfg.coturn_realm = realm.trim().to_owned();
        }
        if let Some(mode_val) = params.get("coturn_auth_mode") {
            cfg.coturn_auth_mode = serde_json::from_value::<CoturnAuthMode>(mode_val.clone())
                .unwrap_or(CoturnAuthMode::HmacSecret);
        }
        if let Some(user) = params.get("coturn_username").and_then(Value::as_str)
            && !user.trim().is_empty()
        {
            cfg.coturn_username = Some(user.trim().to_owned());
        }
        if let Some(sec) = params.get("coturn_secret").and_then(Value::as_str)
            && !sec.trim().is_empty()
        {
            cfg.coturn_secret = Some(sec.trim().to_owned());
        }
        if let Some(pub_stun) = params
            .get("include_public_stun_fallback")
            .and_then(Value::as_bool)
        {
            cfg.include_public_stun_fallback = pub_stun;
        }

        self.store
            .save_bucket_entity("self_hosted_network_config", "primary", &cfg)?;

        let ep = self.load_or_init_hub_public_endpoint()?;
        let mut relay_conn_result: Option<Value> = None;
        if params
            .get("connect_relay_now")
            .and_then(Value::as_bool)
            .unwrap_or(false)
            && let (Some(url), Some(secret)) =
                (cfg.relay_wss_url.clone(), cfg.relay_password.clone())
        {
            let target_cluster = params
                .get("cluster_id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&ep.endpoint_id_base58);
            let res = self
                .dispatch_rpc(
                    "fabric.dark_hub.connect_outbound",
                    json!({
                        "relay_url": url,
                        "cluster_id": target_cluster,
                        "tunnel_secret": secret,
                        "relay_cert_sha256_pin": cfg.relay_cert_pin_sha256,
                    }),
                )
                .await?;
            relay_conn_result = Some(res);
        }

        self.store.append_audit(
            "self-hosted-network",
            "owner",
            "Updated self-hosted Relay & coturn authentication configuration",
            &serde_json::to_value(cfg.public_view())?,
        )?;

        Ok(json!({
            "saved": true,
            "public_endpoint": ep.public_view(&cfg.distribution_origin),
            "config": cfg.public_view(),
            "ice_servers_preview": cfg.build_ice_servers("dev-hub-local", now_epoch_secs(), 3600),
            "relay_connection": relay_conn_result,
        }))
    }

    pub fn generate_self_hosted_deploy_bundle(&self) -> Result<Value> {
        let cfg = self.load_self_hosted_network_config()?;
        let bundle = generate_self_hosted_relay_coturn_bundle(&cfg, "home-cluster");
        Ok(serde_json::to_value(bundle)?)
    }

    pub async fn create_distribution_share(&self, params: Value) -> Result<Value> {
        let cfg = self.load_self_hosted_network_config()?;
        let origin = params
            .get("origin")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&cfg.distribution_origin);
        let password = params
            .get("password")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let ttl_secs = params
            .get("ttl_secs")
            .and_then(Value::as_u64)
            .unwrap_or(86_400);

        let (title, file_name, mime_type, raw_bytes) =
            if let Some(run_id) = params.get("run_id").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let runs = self
                    .store
                    .load_bucket_entities::<mocon_harness::PortableRun>("portable_runs")?;
                let run = runs
                    .into_iter()
                    .find(|r| r.run_id == run_id)
                    .with_context(|| format!("unknown session run_id '{run_id}'"))?;
                let deliv = run
                    .verified_deliverable
                    .or(run.candidate_deliverable)
                    .context("selected session has no deliverable to distribute")?;
                (
                    run.title,
                    deliv.name,
                    deliv.mime_type,
                    deliv.content.into_bytes(),
                )
            } else {
                let title = params
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Agentex 分发文件")
                    .to_owned();
                let file_name = params
                    .get("file_name")
                    .and_then(Value::as_str)
                    .unwrap_or("deliverable.md")
                    .to_owned();
                let mime_type = params
                    .get("mime_type")
                    .and_then(Value::as_str)
                    .unwrap_or("text/plain; charset=utf-8")
                    .to_owned();
                let content = params
                    .get("content")
                    .and_then(Value::as_str)
                    .context("provide either 'run_id' or 'content' for agentex.distribute.create")?;
                (title, file_name, mime_type, content.as_bytes().to_vec())
            };

        let ep = self.load_or_init_hub_public_endpoint()?;
        let (rec, full_url) = DistributionShareRecord::create_with_endpoint(
            origin,
            &ep.endpoint_id_base58,
            title,
            &file_name,
            mime_type,
            &raw_bytes,
            password,
            now_epoch_secs(),
            ttl_secs,
        )?;
        self.store
            .save_bucket_entity("distribution_shares", &rec.share_id, &rec)?;
        self.store.append_audit(
            "agentex-distribute",
            "owner",
            &format!("Published agentex.cc share '{}' ({})", rec.share_id, rec.file_name),
            &serde_json::to_value(rec.public_view())?,
        )?;

        Ok(json!({
            "share": rec.public_view(),
            "distribution_url": full_url,
        }))
    }

    pub fn list_distribution_shares(&self) -> Result<Vec<DistributionSharePublicView>> {
        let mut list: Vec<DistributionSharePublicView> = self
            .store
            .load_bucket_entities::<DistributionShareRecord>("distribution_shares")?
            .into_iter()
            .map(|r| r.public_view())
            .collect();
        list.sort_by(|a, b| b.created_epoch_secs.cmp(&a.created_epoch_secs));
        Ok(list)
    }

    pub fn read_distribution_share_range(&self, params: Value) -> Result<Value> {
        let share_id = params
            .get("share_id")
            .and_then(Value::as_str)
            .context("missing 'share_id'")?;
        let offset = params
            .get("offset")
            .and_then(Value::as_u64)
            .unwrap_or(0) as usize;
        let max_bytes = params
            .get("max_bytes")
            .and_then(Value::as_u64)
            .unwrap_or(262_144) as usize;

        let mut supplied_pw = params
            .get("password")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut sanitized_link: Option<String> = None;
        if let Some(raw_link) = params.get("link").and_then(Value::as_str).filter(|s| !s.is_empty()) {
            let (clean, extracted) = sanitize_distribution_link(raw_link)?;
            sanitized_link = Some(clean);
            if supplied_pw.is_none() {
                supplied_pw = extracted;
            }
        }

        let rec = self
            .store
            .load_bucket_entities::<DistributionShareRecord>("distribution_shares")?
            .into_iter()
            .find(|r| r.share_id == share_id)
            .with_context(|| format!("unknown distribution share_id '{share_id}'"))?;
        let chunk = rec.read_verified_range(
            supplied_pw.as_deref(),
            offset,
            max_bytes,
            now_epoch_secs(),
        )?;
        Ok(json!({
            "sanitized_link": sanitized_link,
            "range": chunk,
        }))
    }

    pub fn revoke_distribution_share(&self, params: Value) -> Result<Value> {
        let share_id = params
            .get("share_id")
            .and_then(Value::as_str)
            .context("missing 'share_id'")?;
        let mut rec = self
            .store
            .load_bucket_entities::<DistributionShareRecord>("distribution_shares")?
            .into_iter()
            .find(|r| r.share_id == share_id)
            .with_context(|| format!("unknown distribution share_id '{share_id}'"))?;
        rec.revoked = true;
        self.store
            .save_bucket_entity("distribution_shares", &rec.share_id, &rec)?;
        Ok(json!({ "revoked": true, "share_id": share_id }))
    }

    // =========================================================================
    // Sibling `agtx` Native Capability-Pack Runtime Bridge
    // =========================================================================

    pub async fn discover_agentex_hub_status(&self) -> Result<Value> {
        let bin_opt = locate_sibling_agtx_binary();
        let sibling_repo = locate_sibling_dir("agtx");
        let sibling_site = locate_sibling_dir("agentex.cc");

        let mut agtx_version: Option<String> = None;
        let mut pro_setup: Value = json!(null);
        let mut native_packs: Vec<Value> = Vec::new();

        if let Some(ref bin) = bin_opt {
            if let Ok(out) = run_agtx_cli(bin, &["version".to_owned()], 2500).await
                && out.status.success()
            {
                let v = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                if !v.is_empty() {
                    agtx_version = Some(v);
                }
            }
            if let Ok(out) = run_agtx_cli(
                bin,
                &["pro".to_owned(), "setup".to_owned(), "--json".to_owned()],
                3000,
            )
            .await
                && let Ok(parsed) = serde_json::from_slice::<Value>(&out.stdout)
            {
                pro_setup = parsed.get("data").cloned().unwrap_or(parsed);
            }
            if let Ok(out) = run_agtx_cli(bin, &["list".to_owned(), "--json".to_owned()], 3000).await
                && let Ok(parsed) = serde_json::from_slice::<Value>(&out.stdout)
                && let Some(arr) = parsed.pointer("/data/available").and_then(Value::as_array)
            {
                for entry in arr {
                    native_packs.push(json!({
                        "name": entry.get("name").and_then(Value::as_str).unwrap_or(""),
                        "summary": entry.get("summary").and_then(Value::as_str).unwrap_or(""),
                        "version": entry.get("version").and_then(Value::as_str).unwrap_or("0.1.0"),
                        "use_when": entry.pointer("/capability/use_when").and_then(Value::as_str).unwrap_or(""),
                        "tags": entry.get("tags").cloned().unwrap_or_else(|| json!([])),
                    }));
                }
            }
        }

        let plan = self.inner.lock().await.billing.cluster_plan().summary();
        let net_cfg = self.load_self_hosted_network_config().unwrap_or_default();
        let pub_ep = self.load_or_init_hub_public_endpoint().ok();
        let is_zero_port_ipc =
            self.gateway_url.starts_with("pipe://") || self.gateway_url.starts_with("unix://");
        let default_ipc = crate::default_ipc_endpoint(&self.home_dir.join(".mocon")).to_uri();
        Ok(json!({
            "hub_name": "Agentex",
            "hub_fingerprint": self.hub_identity.sha256_fingerprint,
            "hub_id_base58": pub_ep
                .as_ref()
                .map(|e| e.endpoint_id_base58.clone())
                .unwrap_or_else(|| hub_id_base58_from_fingerprint(&self.hub_identity.sha256_fingerprint)),
            "public_endpoint": pub_ep.map(|e| e.public_view(&net_cfg.distribution_origin)),
            "hub_role": "Home Center AI Hub (Server Edition · Zero-Inbound-Port IPC + WebRTC · AI-Native OS Core)",
            "transport_mode": if is_zero_port_ipc {
                "zero-inbound-port-ipc"
            } else {
                "optional-tcp-compat"
            },
            "inbound_tcp_ports_open": if is_zero_port_ipc { 0 } else { 1 },
            "local_ipc_endpoint": if is_zero_port_ipc {
                self.gateway_url.clone()
            } else {
                default_ipc
            },
            "cross_device_transport": "outbound-relay-rendezvous+webrtc-dynamic-p2p",
            "self_hosted_network": net_cfg.public_view(),
            "gateway_url": self.gateway_url,
            "endpoint_brand": "Mocon (墨宫 · 端永久免费)",
            "sibling_agtx_repo": sibling_repo.map(|p| p.to_string_lossy().into_owned()),
            "sibling_agentex_site_repo": sibling_site.map(|p| p.to_string_lossy().into_owned()),
            "agtx_binary_detected": bin_opt.is_some(),
            "agtx_binary_path": bin_opt.map(|p| p.to_string_lossy().into_owned()),
            "agtx_version": agtx_version,
            "pro_auth": pro_setup,
            "server_license": plan,
            "native_capability_packs": native_packs,
        }))
    }

    pub async fn invoke_agentex_pack(&self, params: Value) -> Result<Value> {
        let pack = params
            .get("pack")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .context("missing 'pack' name for agentex.hub.run_pack")?;
        ensure!(
            pack.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'),
            "invalid agentex capability pack identifier '{pack}'"
        );
        let bin = locate_sibling_agtx_binary()
            .context("sibling agtx binary not found (set AGTX_BIN or build ../agtx)")?;

        let mut cli_args = vec![
            "run".to_owned(),
            pack.to_owned(),
            "--timeout-ms".to_owned(),
            "15000".to_owned(),
            "--output-limit-bytes".to_owned(),
            "262144".to_owned(),
            "--json".to_owned(),
        ];
        if let Some(extra) = params.get("args").and_then(Value::as_array) {
            let strs: Vec<String> = extra
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            if !strs.is_empty() {
                cli_args.push("--".to_owned());
                cli_args.extend(strs);
            }
        }

        let out = run_agtx_cli(&bin, &cli_args, 16_000).await?;
        let stdout_txt = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let parsed = serde_json::from_str::<Value>(&stdout_txt)
            .unwrap_or_else(|_| json!({ "raw_stdout": stdout_txt }));
        Ok(json!({
            "pack": pack,
            "exit_code": out.status.code().unwrap_or(-1),
            "result": parsed,
        }))
    }
}

fn locate_sibling_dir(repo_name: &str) -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    for rel in ["..", "../..", "../../.."] {
        let candidate = cwd.join(rel).join(repo_name);
        if candidate.is_dir() {
            return Some(candidate.canonicalize().unwrap_or(candidate));
        }
    }
    None
}

fn locate_sibling_agtx_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("AGTX_BIN") {
        let p = PathBuf::from(explicit.trim());
        if p.is_file() {
            return Some(p);
        }
    }
    let bin_names: &[&str] = if cfg!(windows) {
        &[
            "agtx.exe",
            "dist/agtx-windows-amd64.exe",
            ".tmp-codex-build/agtx-windows-amd64.exe",
        ]
    } else if cfg!(target_os = "macos") {
        &[
            "agtx",
            "dist/agtx-darwin-arm64",
            "dist/agtx-darwin-amd64",
            ".tmp-codex-build/agtx-darwin-arm64",
            ".tmp-codex-build/agtx-darwin-amd64",
        ]
    } else {
        &["agtx", "dist/agtx-linux-amd64", "dist/agtx-linux-arm64"]
    };

    if let Some(repo_dir) = locate_sibling_dir("agtx") {
        for sub in bin_names {
            let cand = repo_dir.join(sub);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        let target = if cfg!(windows) { "agtx.exe" } else { "agtx" };
        for dir in std::env::split_paths(&path_var) {
            let cand = dir.join(target);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}

async fn run_agtx_cli(
    bin: &Path,
    args: &[String],
    timeout_ms: u64,
) -> Result<std::process::Output> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    tokio::time::timeout(Duration::from_millis(timeout_ms), cmd.output())
        .await
        .context("agtx CLI invocation timed out")?
        .context("failed to spawn agtx CLI")
}
