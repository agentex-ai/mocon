use anyhow::{Context, Result, ensure};
use futures_util::{StreamExt, stream};
use reqwest::{Body, Response, ResponseBuilderExt, StatusCode, header};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Read},
    path::Path,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpstreamFailure {
    ContextTooLong,
    QuotaExhausted,
    RateLimited,
    Authentication,
    Timeout,
    ConnectionFailed,
    Unavailable,
}

pub fn validate_upstream_diagnostics_plugin(directory: &Path) -> Result<()> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest {
        version: u8,
        kind: String,
    }

    let path = directory.join("upstream-diagnostics.toml");
    ensure!(
        path.symlink_metadata()?.is_file(),
        "上游错误诊断清单须为普通文件"
    );
    let mut source = String::new();
    fs::File::open(path)?
        .take(1025)
        .read_to_string(&mut source)?;
    ensure!(source.len() <= 1024, "上游错误诊断清单超过 1 KiB");
    let manifest: Manifest = toml::from_str(&source)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "upstream-diagnostics",
        "不支持的上游错误诊断清单"
    );
    Ok(())
}

pub(super) fn enabled(root: &Path) -> Result<bool> {
    let directory = root.join("plugins/upstream-diagnostics");
    match directory.symlink_metadata() {
        Ok(info) => ensure!(info.is_dir(), "上游错误诊断插件目录须为普通目录"),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error).context("无法读取上游错误诊断插件目录"),
    }
    match directory.join(".mocon-disabled").symlink_metadata() {
        Ok(_) => return Ok(false),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("无法检查上游错误诊断插件启用状态"),
    }
    validate_upstream_diagnostics_plugin(&directory)?;
    Ok(true)
}

pub(super) fn from_status(status: StatusCode) -> Option<UpstreamFailure> {
    Some(match status {
        StatusCode::TOO_MANY_REQUESTS => UpstreamFailure::RateLimited,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => UpstreamFailure::Authentication,
        StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => UpstreamFailure::Timeout,
        code if code.is_server_error() => UpstreamFailure::Unavailable,
        _ => return None,
    })
}

pub(super) fn context_rejected(status: StatusCode, failure: Option<UpstreamFailure>) -> bool {
    failure == Some(UpstreamFailure::ContextTooLong)
        && matches!(
            status,
            StatusCode::BAD_REQUEST
                | StatusCode::PAYLOAD_TOO_LARGE
                | StatusCode::UNPROCESSABLE_ENTITY
        )
}

fn from_body(body: &[u8]) -> Option<UpstreamFailure> {
    let value = serde_json::from_slice::<Value>(body).ok()?;
    let error = value.get("error")?;
    error["details"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|detail| detail["reason"].as_str())
        .chain(
            ["code", "type"]
                .into_iter()
                .filter_map(|key| error[key].as_str()),
        )
        .find_map(|code| {
            Some(match code {
                "context_length_exceeded" | "CONTEXT_LENGTH_EXCEEDED" => {
                    UpstreamFailure::ContextTooLong
                }
                "insufficient_quota" | "quota_exceeded" | "QUOTA_EXCEEDED" => {
                    UpstreamFailure::QuotaExhausted
                }
                "rate_limit_exceeded" | "rate_limit_error" | "RATE_LIMIT_EXCEEDED" => {
                    UpstreamFailure::RateLimited
                }
                "invalid_api_key" | "authentication_error" => UpstreamFailure::Authentication,
                "overloaded_error" => UpstreamFailure::Unavailable,
                _ => return None,
            })
        })
}

pub(super) async fn inspect(mut response: Response) -> (Response, Option<UpstreamFailure>) {
    const LIMIT: usize = 16 * 1024;
    let json = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| {
            let mime = mime.trim();
            mime.eq_ignore_ascii_case("application/json")
                || mime.eq_ignore_ascii_case("application/problem+json")
        });
    if !json
        || response
            .content_length()
            .is_some_and(|length| length > LIMIT as u64)
    {
        return (response, None);
    }

    // ponytail: sample short JSON failure bodies only. Leave slow or large bodies streaming.
    let mut prefix = Vec::new();
    let mut size = 0_usize;
    let complete = tokio::time::timeout(Duration::from_millis(30), async {
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    size = size.saturating_add(chunk.len());
                    prefix.push(Ok(chunk));
                    if size > LIMIT || prefix.len() >= 64 {
                        break false;
                    }
                }
                Ok(None) => break true,
                Err(error) => {
                    prefix.push(Err(error));
                    break false;
                }
            }
        }
    })
    .await
    .unwrap_or(false);
    if prefix.is_empty() {
        return (response, None);
    }
    let mut builder = http::Response::builder()
        .status(response.status())
        .version(response.version())
        .url(response.url().clone());
    *builder
        .headers_mut()
        .expect("valid response status and version") = std::mem::take(response.headers_mut());
    builder
        .extensions_mut()
        .expect("valid response status and version")
        .extend(std::mem::take(response.extensions_mut()));

    let (body, failure) = if complete {
        let bytes: Vec<_> = prefix.into_iter().flatten().flatten().collect();
        let failure = from_body(&bytes);
        (Body::from(bytes), failure)
    } else {
        let chunks = stream::iter(prefix).chain(response.bytes_stream());
        (Body::wrap_stream(chunks), None)
    };
    (
        builder.body(body).expect("valid upstream response").into(),
        failure,
    )
}
