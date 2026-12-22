use super::{quote_eval::drive_to_terminal, tests::test_turn, *};
use axum::{
    Json, Router,
    extract::Path as RoutePath,
    http::{HeaderMap, Uri},
    routing::post,
};
use model_gateway::Config;

#[tokio::test]
async fn installed_direct_model_plugins_stream_a_tool_round_trip_with_an_image() -> Result<()> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let router = Router::new().route("/{plugin}/v1/{*operation}", post(upstream));
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let directory = tempfile::tempdir()?;
    for (plugin, manifest) in [
        (
            "openai",
            include_str!("../../../../examples/openai/model.toml"),
        ),
        (
            "openai-responses",
            include_str!("../../../../examples/openai-responses/model.toml"),
        ),
        (
            "anthropic",
            include_str!("../../../../examples/anthropic/model.toml"),
        ),
        (
            "gemini",
            include_str!("../../../../examples/gemini/model.toml"),
        ),
    ] {
        let package = directory.path().join(plugin);
        fs::create_dir(&package)?;
        let manifest = manifest
            .lines()
            .map(|line| {
                if line.starts_with("base_url") {
                    format!("base_url = 'http://{address}/{plugin}/v1'")
                } else if line.starts_with("api_key_env") {
                    String::new()
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(package.join("model.toml"), manifest)?;
    }
    let installed = plugins::load(directory.path());
    assert!(installed.errors.is_empty(), "{:?}", installed.errors);
    let gateway = Gateway::new(Config::default().with_model_plugins(&installed.models))?;
    assert_eq!(gateway.routes().len(), 4);
    for alias in gateway.routes().keys() {
        let run = Run {
            gateway: gateway.clone(),
            model: alias.clone(),
            prompt: "看图后回复".into(),
            context: Default::default(),
            workflow: None,
            history_path: None,
            attachments: vec![Attachment::from_clipboard(1, 1, 1, vec![0, 0, 0, 255])?],
        };
        let checkpoint = run.checkpoint(false)?;
        let mut turn = test_turn(&run.prompt);
        tokio::time::timeout(
            Duration::from_secs(5),
            drive_to_terminal(run, checkpoint, &mut turn, |_| Ok(())),
        )
        .await??;
        if let RunStatus::Failed(reason) = &turn.status {
            bail!("{alias}: {reason}");
        }
        assert!(matches!(turn.status, RunStatus::Complete), "{alias}");
        assert_eq!(turn.reply, "已看图");
        assert!(
            turn.activities
                .iter()
                .any(|entry| matches!(entry.kind, ActivityKind::Tool { ok: true, .. }))
        );
        assert_eq!(
            gateway.stats()[&format!("plugin/{}", alias.split('/').next().unwrap())].attempts,
            2
        );
    }
    server.abort();
    Ok(())
}

async fn upstream(
    RoutePath((plugin, operation)): RoutePath<(String, String)>,
    uri: Uri,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> ([(&'static str, &'static str); 1], String) {
    let wire = body.to_string();
    assert!(!wire.contains("_mocon_replay"));
    let mut frames = match plugin.as_str() {
        "openai" => {
            assert_eq!(operation, "chat/completions");
            assert_eq!(body["model"], "gpt-4.1-mini");
            assert_eq!(body["tools"][1]["function"]["name"], "read_attachment");
            if wire.contains("tool_call_id") {
                assert_eq!(body["messages"][3]["tool_call_id"], "call_image");
                assert!(wire.contains("data:image/png;base64,"));
                vec![json!({"choices":[{"delta":{"content":"已看图"},"finish_reason":"stop"}]})]
            } else {
                vec![json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_image","function":{"name":"read_attachment","arguments":"{\"index\":1}"}}]},"finish_reason":"tool_calls"}]})]
            }
        }
        "openai-responses" => {
            assert_eq!(operation, "responses");
            assert_eq!(body["model"], "gpt-5-mini");
            assert_eq!(body["tools"][1]["name"], "read_attachment");
            assert_eq!(body["include"], json!(["reasoning.encrypted_content"]));
            if wire.contains("function_call_output") {
                assert!(wire.contains("opaque-reasoning"));
                assert!(wire.contains("data:image/png;base64,"));
                vec![
                    json!({"type":"response.output_text.delta","delta":"已看图"}),
                    json!({"type":"response.completed","response":{"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"已看图"}]}],"usage":{"input_tokens":2,"output_tokens":1,"total_tokens":3}}}),
                ]
            } else {
                let call = json!({"type":"function_call","id":"fc_image","call_id":"call_image","name":"read_attachment","arguments":"{\"index\":1}"});
                vec![
                    json!({"type":"response.output_item.added","output_index":1,"item":{"type":"function_call","call_id":"call_image","name":"read_attachment","arguments":""}}),
                    json!({"type":"response.function_call_arguments.delta","output_index":1,"delta":"{\"index\":"}),
                    json!({"type":"response.function_call_arguments.delta","output_index":1,"delta":"1}"}),
                    json!({"type":"response.completed","response":{"status":"completed","output":[{"type":"reasoning","id":"rs_fixture","encrypted_content":"opaque-reasoning","summary":[]},call]}}),
                ]
            }
        }
        "anthropic" => {
            assert_eq!(operation, "messages");
            assert_eq!(headers["anthropic-version"], "2023-06-01");
            assert_eq!(body["model"], "claude-sonnet-4-6");
            assert_eq!(body["tools"][1]["input_schema"]["required"], json!(["index"]));
            let finished = wire.contains("tool_result");
            let mut frames = vec![json!({"type":"message_start","message":{"usage":{"input_tokens":2}}})];
            if finished {
                assert_eq!(body["messages"][2]["content"][0]["tool_use_id"], "toolu_image");
                assert_eq!(body["messages"][2]["content"][2]["source"]["media_type"], "image/png");
                frames.push(json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"已看图"}}));
            } else {
                frames.extend([
                    json!({"type":"content_block_start","index":3,"content_block":{"type":"tool_use","id":"toolu_image","name":"read_attachment","input":{}}}),
                    json!({"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"{\"index\":"}}),
                    json!({"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"1}"}}),
                    json!({"type":"content_block_stop","index":3}),
                ]);
            }
            let reason = if finished { "end_turn" } else { "tool_use" };
            frames.extend([json!({"type":"message_delta","delta":{"stop_reason":reason},"usage":{"output_tokens":1}}), json!({"type":"message_stop"})]);
            frames
        }
        "gemini" => {
            assert_eq!(operation, "models/gemini-3-flash-preview:streamGenerateContent");
            assert_eq!(uri.query(), Some("alt=sse"));
            assert_eq!(body["tools"][0]["functionDeclarations"][1]["name"], "read_attachment");
            if wire.contains("functionResponse") {
                let replayed = &body["contents"][1]["parts"];
                assert_eq!(replayed[0]["thoughtSignature"], "reasoning-signature");
                let call = &replayed[1];
                assert_eq!(call["thoughtSignature"], "thought-signature");
                assert_eq!(call["functionCall"]["id"], "remote-image");
                let parts = &body["contents"][2]["parts"];
                assert_eq!(parts[0]["functionResponse"]["id"], "remote-image");
                assert_eq!(parts[2]["inlineData"]["mimeType"], "image/png");
                vec![json!({"candidates":[{"content":{"parts":[{"text":"已看图"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":2,"candidatesTokenCount":1,"totalTokenCount":3}})]
            } else {
                vec![
                    json!({"candidates":[{"content":{"parts":[{"text":"先解析图像请求","thought":true,"thoughtSignature":"reasoning-signature"}]}}]}),
                    json!({"candidates":[{"content":{"parts":[{"functionCall":{"id":"remote-image","name":"read_attachment","args":{"index":1}},"thoughtSignature":"thought-signature"}]},"finishReason":"STOP"}]}),
                ]
            }
        }
        _ => panic!("unexpected plugin {plugin}"),
    }.into_iter().map(|event| format!("data: {event}\n\n")).collect::<String>();
    if plugin == "openai" {
        frames.push_str("data: [DONE]\n\n");
    }
    ([("content-type", "text/event-stream")], frames)
}
