use anyhow::Result;
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use mocon_compute_pool::build_zim_archive;
use mocon_daemon::DaemonService;
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use mocon_store::ByocStore;
use reqwest::{Client, StatusCode};
use serde_json::{Value, json};
use std::fs;
use tokio::net::TcpListener;

async fn rpc(http: &Client, base_url: &str, method: &str, params: Value) -> Result<Value> {
    let req = JsonRpcRequest::new(json!(1), method, Some(params));
    let res: JsonRpcResponse = http
        .post(format!("{base_url}/rpc"))
        .json(&req)
        .send()
        .await?
        .json()
        .await?;
    if let Some(err) = res.error {
        anyhow::bail!("RPC {method} error ({}): {}", err.code, err.message);
    }
    Ok(res.result.unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wasm_multi_slot_kv_kiwix_zim_pdf_valen_media_gateway_ui_forms_and_hal_e2e() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let home_dir = tmp.path().join("home");
    fs::create_dir_all(&home_dir)?;

    // Pre-populate user `~/.codex/config.toml` with custom `#` comments
    let codex_dir = home_dir.join(".codex");
    fs::create_dir_all(&codex_dir)?;
    let original_codex_toml = "# Custom Homelab Codex TOML\nmodel = \"o3\" # favorite reasoning model\nmodel_provider = \"openai\" # keep inline comment\n\n[sandbox]\nnetwork = false # airgapped\n";
    fs::write(codex_dir.join("config.toml"), original_codex_toml.as_bytes())?;

    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let base_url = format!("http://{addr}");

    let store = ByocStore::open(&tmp.path().join("byoc.sqlite3"))?;
    let svc = DaemonService::new(store, home_dir.clone(), base_url.clone())?;
    let router = svc.router();
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let http = Client::builder().no_proxy().build()?;

    // =========================================================================
    // 1. Non-Lossy Comment-Preserving Codex TOML Wiring + Cline + Budget Caps
    // =========================================================================
    let codex_wired = rpc(
        &http,
        &base_url,
        "wiring.apply",
        json!({
            "agent": "codex-cli",
            "virtual_key_id": "mk_codex_strict",
            "daily_budget_micros": 5_000_000,
            "force_privacy_strict": true,
        }),
    )
    .await?;
    assert_eq!(codex_wired["wired_to_mocon"], true);
    assert_eq!(codex_wired["config_format"], "toml");
    assert_eq!(codex_wired["virtual_key_id"], "mk_codex_strict");

    let on_disk_toml = fs::read_to_string(codex_dir.join("config.toml"))?;
    assert!(on_disk_toml.contains("# Custom Homelab Codex TOML"));
    assert!(on_disk_toml.contains("model_provider = \"mocon\" # keep inline comment"));
    assert!(on_disk_toml.contains("[model_providers.mocon]"));

    let cline_wired = rpc(
        &http,
        &base_url,
        "wiring.apply",
        json!({
            "agent": "cline",
            "virtual_key_id": "mk_cline_zero",
            "daily_budget_micros": 0,
        }),
    )
    .await?;
    assert_eq!(cline_wired["wired_to_mocon"], true);
    assert_eq!(cline_wired["virtual_key_id"], "mk_cline_zero");

    // Unwire Codex CLI -> byte-exact original TOML restored
    let codex_unwired = rpc(
        &http,
        &base_url,
        "wiring.unwire",
        json!({ "agent": "codex-cli" }),
    )
    .await?;
    assert_eq!(codex_unwired["wired_to_mocon"], false);
    assert_eq!(
        fs::read_to_string(codex_dir.join("config.toml"))?,
        original_codex_toml
    );

    // =========================================================================
    // 2. Tier-1 Multi-Slot WASM Sandbox + SQLite Host KV + Declarative UI Schema
    // =========================================================================
    let stateful_tool_wat = r#"
    (module
        (import "mocon_host" "kv_get" (func $kv_get (param i32 i32 i32 i32) (result i32)))
        (import "mocon_host" "kv_set" (func $kv_set (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (data (i32.const 16) "prefix")
        (data (i32.const 32) "last_status")
        (data (i32.const 48) "executed-ok")
        (func (export "buffer") (result i32)
            i32.const 512)
        (func (export "run") (param $in_len i32) (result i32)
            (local $plen i32)
            ;; Record invocation receipt into isolated host KV
            (drop (call $kv_set (i32.const 32) (i32.const 11) (i32.const 48) (i32.const 11)))
            ;; Read configured 'prefix' from isolated host KV directly into output buffer
            (local.set $plen (call $kv_get (i32.const 16) (i32.const 6) (i32.const 512) (i32.const 64)))
            (if (i32.lt_s (local.get $plen) (i32.const 0))
                (then (return (i32.const 0))))
            (local.get $plen))
    )
    "#;

    let mounted_tool = rpc(
        &http,
        &base_url,
        "plugin.wasm.mount",
        json!({
            "plugin_id": "wasm-kv-stamper",
            "title": "WASM Stateful KV Stamper",
            "slot": "tool",
            "wat": stateful_tool_wat,
            "ui_contribution": {
                "slot": "console.kernel",
                "title": "WASM Stamper Settings",
                "schema": {
                    "type": "object",
                    "properties": {
                        "prefix": { "type": "string", "title": "Output Tag", "default": "BYOC-OK" },
                        "strict_mode": { "type": "boolean", "title": "Strict Check", "default": true }
                    }
                }
            }
        }),
    )
    .await?;
    assert_eq!(mounted_tool["mounted"], true);

    // Populate isolated plugin KV (both UI `settings` and `prefix` read by WASM guest)
    rpc(
        &http,
        &base_url,
        "plugin.kv.set",
        json!({
            "plugin_id": "wasm-kv-stamper",
            "key": "settings",
            "value": { "prefix": "STAMP-2026", "strict_mode": true }
        }),
    )
    .await?;
    rpc(
        &http,
        &base_url,
        "plugin.kv.set",
        json!({
            "plugin_id": "wasm-kv-stamper",
            "key": "prefix",
            "value": "STAMP-2026"
        }),
    )
    .await?;

    let wasm_out = rpc(
        &http,
        &base_url,
        "plugin.wasm.invoke",
        json!({ "plugin_id": "wasm-kv-stamper", "input": "ping" }),
    )
    .await?;
    assert_eq!(wasm_out["output"], "STAMP-2026");
    assert!(wasm_out["fuel_consumed"].as_u64().unwrap_or(0) > 0);

    let kv_status = rpc(
        &http,
        &base_url,
        "plugin.kv.get",
        json!({ "plugin_id": "wasm-kv-stamper", "key": "last_status" }),
    )
    .await?;
    assert_eq!(kv_status["value"], "executed-ok");

    let ui_list = rpc(&http, &base_url, "plugin.ui.list", json!({})).await?;
    assert!(
        ui_list["ui_contributions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["plugin_id"] == "wasm-kv-stamper")
    );
    assert_eq!(
        ui_list["plugin_kv_settings"]["wasm-kv-stamper"]["prefix"],
        "STAMP-2026"
    );

    // Mount a Tier-1 WASM `OutcomeVerifierSlot` plugin and drive a 3A PortableRun through OutcomeGate!
    let verifier_wat = r#"
    (module
        (memory (export "memory") 1)
        (data (i32.const 64) "{\"passed\":true,\"summary\":\"wasm-gate-approved\"}")
        (func (export "buffer") (result i32)
            i32.const 512)
        (func (export "verify_deliverable") (param $in_len i32) (result i32)
            (memory.copy (i32.const 512) (i32.const 64) (i32.const 46))
            i32.const 46)
    )
    "#;
    rpc(
        &http,
        &base_url,
        "plugin.wasm.mount",
        json!({
            "plugin_id": "wasm-deliverable-gate",
            "title": "WASM Deliverable Verifier",
            "slot": "outcome-verifier",
            "wat": verifier_wat,
        }),
    )
    .await?;

    let created_run = rpc(
        &http,
        &base_url,
        "harness.run.create",
        json!({
            "title": "Verify WASM OutcomeGate Slot",
            "verifier_id": "wasm-deliverable-gate",
        }),
    )
    .await?;
    let run_id = created_run["run_id"].as_str().unwrap().to_owned();
    let eval_res = rpc(
        &http,
        &base_url,
        "harness.run.evaluate_outcome",
        json!({
            "run_id": run_id,
            "device_id": "dev-hub-local",
            "epoch": 1,
            "artifact_content": "# Final Report\nVerified via sandboxed WASM OutcomeGate.",
            "verified_citations_count": 1,
        }),
    )
    .await?;
    assert_eq!(eval_res["run"]["state"]["status"], "completed");
    assert_eq!(
        eval_res["verdict"]["evidence_summary"],
        "wasm-gate-approved"
    );

    // =========================================================================
    // 3. Offline Kiwix ZIM (`ZIM\x04`) + Binary PDF NAS RAG Ingestion & Query
    // =========================================================================
    let zim_bytes = build_zim_archive(&[
        (
            "Ecc_Memory_Policy",
            "Homelab ECC Scrubbing",
            "<html><body><h2>ECC Policy</h2><p>EDAC corrected error threshold is 4 per DIMM per week.</p></body></html>",
        ),
        (
            "Cold_Backup_Rotation",
            "Offsite Backup Rule",
            "Rotate LTO-9 offline tapes on the first Saturday of every month.",
        ),
    ]);
    let zim_ingested = rpc(
        &http,
        &base_url,
        "rag.zim.ingest",
        json!({
            "archive_name": "homelab_ops.zim",
            "zim_base64": BASE64_STANDARD.encode(&zim_bytes),
        }),
    )
    .await?;
    assert_eq!(zim_ingested["articles_ingested"], 2);

    let pdf_bytes = b"%PDF-1.4\n1 0 obj\n<< /Length 62 >>\nstream\nBT /F1 11 Tf (Board BOM rev4 decoupling capacitor tolerance is X7R 5pct) Tj ET\nendstream\nendobj\n%%EOF";
    let pdf_ingested = rpc(
        &http,
        &base_url,
        "rag.doc.ingest_binary",
        json!({
            "path": "hardware/board-rev4.pdf",
            "content_base64": BASE64_STANDARD.encode(pdf_bytes),
        }),
    )
    .await?;
    assert!(pdf_ingested["extracted_chars"].as_u64().unwrap_or(0) > 20);

    let zim_hits = rpc(
        &http,
        &base_url,
        "rag.query",
        json!({ "query": "EDAC DIMM threshold", "top_k": 3 }),
    )
    .await?;
    assert_eq!(
        zim_hits[0]["document_path"],
        "zim://homelab_ops.zim/Ecc_Memory_Policy"
    );
    assert!(
        zim_hits[0]["verbatim_excerpt"]
            .as_str()
            .unwrap()
            .contains("4 per DIMM")
    );

    let pdf_hits = rpc(
        &http,
        &base_url,
        "rag.query",
        json!({ "query": "X7R decoupling capacitor", "top_k": 3 }),
    )
    .await?;
    assert_eq!(pdf_hits[0]["document_path"], "hardware/board-rev4.pdf");

    // =========================================================================
    // 4. VALEN Linear Classifier Head (`intent.classify` + Custom Head Reload)
    // =========================================================================
    let classified = rpc(
        &http,
        &base_url,
        "intent.classify",
        json!({ "prompt": "Compare supplier SKU MOQ and pricing across both BOM quotes" }),
    )
    .await?;
    assert_eq!(
        classified["valen_prediction"]["label"],
        "quote-comparison"
    );
    assert_eq!(
        classified["hook_decision"]["payload"]["intent_source"],
        "valen-linear-head"
    );

    rpc(
        &http,
        &base_url,
        "intent.valen.load_head",
        json!({
            "model_id": "custom-tool-route-v2",
            "labels": ["frontier-reasoning", "general-chat"],
            "biases": [-0.2, 0.2],
            "feature_weights": {
                "quantum": [2.5, -0.5]
            },
            "confidence_threshold": 0.6
        }),
    )
    .await?;
    let custom_classified = rpc(
        &http,
        &base_url,
        "intent.classify",
        json!({ "prompt": "Analyze quantum lattice error correction" }),
    )
    .await?;
    assert_eq!(
        custom_classified["hook_decision"]["payload"]["resolved_intent"],
        "frontier-reasoning"
    );

    // =========================================================================
    // 5. Unified Media/Speech Gateway Plane + Virtual Key Cap + Real Host HAL
    // =========================================================================
    let img_resp = http
        .post(format!("{base_url}/v1/images/generations"))
        .json(&json!({ "prompt": "Modular cylindrical home AI server", "n": 1 }))
        .send()
        .await?;
    assert_eq!(img_resp.status(), StatusCode::OK);
    let img_json: Value = img_resp.json().await?;
    assert!(!img_json["data"][0]["b64_json"].as_str().unwrap().is_empty());

    // Virtual key `mk_cline_zero` has $0 daily budget -> must be blocked with 402 Payment Required!
    let capped_resp = http
        .post(format!("{base_url}/v1/images/generations"))
        .bearer_auth("mk_cline_zero")
        .json(&json!({ "prompt": "Blocked over-budget generation" }))
        .send()
        .await?;
    assert_eq!(capped_resp.status(), StatusCode::PAYMENT_REQUIRED);

    let tts_resp = http
        .post(format!("{base_url}/v1/audio/speech"))
        .json(&json!({ "model": "tts-1", "input": "Homelab cluster healthy", "voice": "alloy" }))
        .send()
        .await?;
    assert_eq!(tts_resp.status(), StatusCode::OK);
    let wav_bytes = tts_resp.bytes().await?;
    assert!(wav_bytes.starts_with(b"RIFF") && &wav_bytes[8..12] == b"WAVE");

    let asr_resp = http
        .post(format!("{base_url}/v1/audio/transcriptions"))
        .header("content-type", "application/json")
        .body(r#"{"prompt":"Inspect RAID6 scrub schedule"}"#)
        .send()
        .await?;
    assert_eq!(asr_resp.status(), StatusCode::OK);
    let asr_json: Value = asr_resp.json().await?;
    assert_eq!(asr_json["text"], "Inspect RAID6 scrub schedule");

    let hal_topo = rpc(&http, &base_url, "hal.refresh_telemetry", json!({})).await?;
    assert!(hal_topo["host_hal"]["logical_cpu_cores"].as_u64().unwrap_or(0) >= 1);
    assert!(
        hal_topo["storage_rings"][0]["capacity_gib"]
            .as_u64()
            .unwrap_or(0)
            >= 1
    );

    let audit = rpc(&http, &base_url, "audit.verify_chain", json!({})).await?;
    assert_eq!(audit["valid"], true);
    Ok(())
}
