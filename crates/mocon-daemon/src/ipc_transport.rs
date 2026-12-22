//! Zero-Inbound-Port Native IPC Transport for `Agentex` AI Hub & `Mocon` Endpoints.
//!
//! Serves the full Axum HTTP/1.1 + JSON-RPC 2.0 (`/rpc`) + REST (`/api/v1/*`, `/v1/*`) +
//! Embedded WebView UI (`/`, `/hud`, `/mobile`) directly over:
//! - **Unix / Linux / macOS / AI-Native OS**: Unix Domain Socket (`unix://<path>`, `0600` mode)
//! - **Windows**: Named Pipe (`\\.\pipe\agentex-hub` or `pipe://\\.\pipe\<name>`)
//!
//! Eliminates all fixed local TCP listening ports, port collisions, firewall inbound prompts,
//! and browser `127.0.0.1` CSRF/DNS-rebinding scan surfaces.

use anyhow::{Context, Result, bail};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use hyper_util::{rt::TokioIo, service::TowerToHyperService};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Canonical default Windows Named Pipe path for `Agentex` AI Hub.
pub const DEFAULT_WINDOWS_PIPE: &str = r"\\.\pipe\agentex-hub";

/// Parsed cross-platform local IPC endpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IpcEndpoint {
    UnixSocket(PathBuf),
    WindowsNamedPipe(String),
}

impl IpcEndpoint {
    /// Parses `unix:///path/agentex.sock`, `/path/agentex.sock`, `\\.\pipe\name`, or `pipe://name`.
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            bail!("IPC endpoint cannot be empty");
        }
        if let Some(rest) = trimmed.strip_prefix("pipe://") {
            let norm = if rest.starts_with(r"\\.\pipe\") {
                rest.to_owned()
            } else {
                format!(r"\\.\pipe\{}", rest.trim_start_matches('/'))
            };
            return Ok(Self::WindowsNamedPipe(norm));
        }
        if trimmed.starts_with(r"\\.\pipe\") {
            return Ok(Self::WindowsNamedPipe(trimmed.to_owned()));
        }
        if let Some(sock) = trimmed.strip_prefix("unix://") {
            return Ok(Self::UnixSocket(PathBuf::from(sock)));
        }
        if cfg!(windows) && !trimmed.contains('/') && !trimmed.contains(':') {
            return Ok(Self::WindowsNamedPipe(format!(r"\\.\pipe\{trimmed}")));
        }
        Ok(Self::UnixSocket(PathBuf::from(trimmed)))
    }

    /// Canonical URI representation stored in bootstrap metadata & status snapshots.
    pub fn to_uri(&self) -> String {
        match self {
            Self::UnixSocket(p) => format!("unix://{}", p.display()),
            Self::WindowsNamedPipe(name) => format!("pipe://{name}"),
        }
    }

    /// Raw OS address string (`\\.\pipe\...` on Windows, `/path/to.sock` on Unix).
    pub fn display_addr(&self) -> String {
        match self {
            Self::UnixSocket(p) => p.display().to_string(),
            Self::WindowsNamedPipe(name) => name.clone(),
        }
    }
}

/// Resolves the default zero-port IPC endpoint for the current OS (honoring `AGENTEX_IPC` / `MOCON_IPC`).
pub fn default_ipc_endpoint(data_dir: &Path) -> IpcEndpoint {
    if let Ok(env_ipc) = std::env::var("AGENTEX_IPC").or_else(|_| std::env::var("MOCON_IPC"))
        && let Ok(parsed) = IpcEndpoint::parse(&env_ipc)
    {
        return parsed;
    }
    if cfg!(windows) {
        let _ = data_dir;
        IpcEndpoint::WindowsNamedPipe(DEFAULT_WINDOWS_PIPE.to_owned())
    } else {
        IpcEndpoint::UnixSocket(data_dir.join("agentex.sock"))
    }
}

/// Generates an isolated test-scoped IPC endpoint (unique UDS path on Unix, unique Named Pipe on Windows).
pub fn unique_test_ipc_endpoint(temp_dir: &Path, label: &str) -> IpcEndpoint {
    if cfg!(windows) {
        let tag = mocon_fabric::random_hex32();
        IpcEndpoint::WindowsNamedPipe(format!(r"\\.\pipe\agentex-test-{label}-{}", &tag[..12]))
    } else {
        IpcEndpoint::UnixSocket(temp_dir.join(format!("{label}.sock")))
    }
}

async fn serve_hyper_http1_stream<S>(stream: S, router: Router)
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let io = TokioIo::new(stream);
    let svc = TowerToHyperService::new(router);
    let _ = hyper::server::conn::http1::Builder::new()
        .keep_alive(true)
        .serve_connection(io, svc)
        .await;
}

/// Serves an Axum `Router` over Unix Domain Socket (`#[cfg(unix)]`) or Windows Named Pipe (`#[cfg(windows)]`)
/// with zero TCP ports bound.
pub async fn serve_router_over_ipc(endpoint: &IpcEndpoint, router: Router) -> Result<()> {
    match endpoint {
        #[cfg(unix)]
        IpcEndpoint::UnixSocket(sock_path) => {
            if let Some(parent) = sock_path.parent() {
                std::fs::create_dir_all(parent).with_context(|| {
                    format!("failed to create UDS parent dir '{}'", parent.display())
                })?;
            }
            if sock_path.exists() {
                let _ = std::fs::remove_file(sock_path);
            }
            let listener = tokio::net::UnixListener::bind(sock_path)
                .with_context(|| format!("failed to bind UDS '{}'", sock_path.display()))?;
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(sock_path, std::fs::Permissions::from_mode(0o600))
                    .with_context(|| {
                        format!("failed to set 0600 permissions on '{}'", sock_path.display())
                    })?;
            }
            loop {
                let (stream, _) = listener.accept().await?;
                let app = router.clone();
                tokio::spawn(async move {
                    serve_hyper_http1_stream(stream, app).await;
                });
            }
        }
        #[cfg(not(unix))]
        IpcEndpoint::UnixSocket(sock_path) => {
            bail!(
                "Unix Domain Socket listener ('{}') requested on Windows; use a Named Pipe ('\\\\.\\pipe\\agentex-hub') instead",
                sock_path.display()
            );
        }
        #[cfg(windows)]
        IpcEndpoint::WindowsNamedPipe(pipe_name) => {
            use tokio::net::windows::named_pipe::ServerOptions;
            let mut server = ServerOptions::new()
                .first_pipe_instance(true)
                .create(pipe_name)
                .with_context(|| format!("failed to create Windows Named Pipe '{pipe_name}'"))?;
            loop {
                server
                    .connect()
                    .await
                    .with_context(|| format!("Named Pipe accept failed on '{pipe_name}'"))?;
                let connected = server;
                server = ServerOptions::new().create(pipe_name).with_context(|| {
                    format!("failed to allocate next Windows Named Pipe instance '{pipe_name}'")
                })?;
                let app = router.clone();
                tokio::spawn(async move {
                    serve_hyper_http1_stream(connected, app).await;
                });
            }
        }
        #[cfg(not(windows))]
        IpcEndpoint::WindowsNamedPipe(pipe_name) => {
            bail!(
                "Windows Named Pipe ('{pipe_name}') requested on Unix; use a UDS path ('unix:///...') instead"
            );
        }
    }
}

/// Raw HTTP response returned from a local UDS / Named Pipe request.
#[derive(Clone, Debug)]
pub struct IpcHttpResponse {
    pub status: u16,
    pub content_type: String,
    pub body: Vec<u8>,
}

impl IpcHttpResponse {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body).context("failed to decode JSON from IPC HTTP response")
    }
}

#[cfg(windows)]
pub(crate) async fn open_windows_named_pipe_client(
    pipe_name: &str,
) -> Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use std::time::Duration;
    use tokio::net::windows::named_pipe::ClientOptions;

    // ERROR_PIPE_BUSY == 231, ERROR_FILE_NOT_FOUND == 2 (briefly during startup)
    for attempt in 0..50 {
        match ClientOptions::new().open(pipe_name) {
            Ok(client) => return Ok(client),
            Err(err)
                if matches!(err.raw_os_error(), Some(231) | Some(2)) && attempt < 49 =>
            {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Err(err) => {
                return Err(err).with_context(|| {
                    format!("failed to connect to Windows Named Pipe '{pipe_name}'")
                });
            }
        }
    }
    bail!("timed out waiting for Windows Named Pipe '{pipe_name}'")
}

async fn send_http1_over_stream<S>(
    stream: S,
    method: &str,
    path_and_query: &str,
    content_type: Option<&str>,
    bearer_token: Option<&str>,
    raw_body: Vec<u8>,
) -> Result<IpcHttpResponse>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static,
{
    let io = TokioIo::new(stream);
    let (mut sender, conn) = hyper::client::conn::http1::handshake(io)
        .await
        .context("IPC HTTP/1.1 handshake failed")?;
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let path = if path_and_query.starts_with('/') {
        path_and_query.to_owned()
    } else {
        format!("/{path_and_query}")
    };

    let mut builder = Request::builder()
        .method(method)
        .uri(&path)
        .header("host", "agentex.ipc")
        .header("connection", "close");
    if let Some(ct) = content_type {
        builder = builder.header("content-type", ct);
    }
    if let Some(tok) = bearer_token {
        builder = builder.header("authorization", format!("Bearer {tok}"));
    }
    let req = builder
        .body(Body::from(raw_body))
        .context("failed to construct IPC HTTP request")?;

    let resp = sender
        .send_request(req)
        .await
        .context("IPC HTTP request failed")?;
    let status = resp.status().as_u16();
    let resp_ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let collected = to_bytes(Body::new(resp.into_body()), 64 * 1024 * 1024)
        .await
        .context("failed reading IPC HTTP response body")?
        .to_vec();
    Ok(IpcHttpResponse {
        status,
        content_type: resp_ct,
        body: collected,
    })
}

/// Performs a raw HTTP/1.1 request over UDS or Windows Named Pipe (preserving custom bytes & Content-Type).
pub async fn ipc_http_request_raw(
    endpoint: &IpcEndpoint,
    method: &str,
    path_and_query: &str,
    content_type: Option<&str>,
    bearer_token: Option<&str>,
    raw_body: Vec<u8>,
) -> Result<IpcHttpResponse> {
    match endpoint {
        #[cfg(unix)]
        IpcEndpoint::UnixSocket(sock_path) => {
            let stream = tokio::net::UnixStream::connect(sock_path)
                .await
                .with_context(|| format!("failed to connect to UDS '{}'", sock_path.display()))?;
            send_http1_over_stream(
                stream,
                method,
                path_and_query,
                content_type,
                bearer_token,
                raw_body,
            )
            .await
        }
        #[cfg(not(unix))]
        IpcEndpoint::UnixSocket(sock_path) => {
            bail!(
                "UDS client ('{}') is not active on Windows; use Named Pipe",
                sock_path.display()
            )
        }
        #[cfg(windows)]
        IpcEndpoint::WindowsNamedPipe(pipe_name) => {
            let client = open_windows_named_pipe_client(pipe_name).await?;
            send_http1_over_stream(
                client,
                method,
                path_and_query,
                content_type,
                bearer_token,
                raw_body,
            )
            .await
        }
        #[cfg(not(windows))]
        IpcEndpoint::WindowsNamedPipe(pipe_name) => {
            bail!("Windows Named Pipe ('{pipe_name}') is not active on Unix; use UDS")
        }
    }
}

/// Performs an HTTP/1.1 request (`GET /`, `GET /api/v1/state`, `POST /rpc`, etc.) over UDS or Windows Named Pipe.
pub async fn ipc_http_request(
    endpoint: &IpcEndpoint,
    method: &str,
    path_and_query: &str,
    bearer_token: Option<&str>,
    json_body: Option<&Value>,
) -> Result<IpcHttpResponse> {
    let (ct, payload) = match json_body {
        Some(v) => (Some("application/json"), serde_json::to_vec(v)?),
        None => (None, Vec::new()),
    };
    ipc_http_request_raw(endpoint, method, path_and_query, ct, bearer_token, payload).await
}

/// Invokes a JSON-RPC 2.0 method on `Agentex` AI Hub directly over UDS or Windows Named Pipe (`POST /rpc`).
pub async fn ipc_rpc_call(
    endpoint: &IpcEndpoint,
    method: &str,
    params: Value,
    bearer_token: Option<&str>,
) -> Result<Value> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": method,
        "params": params,
    });
    let resp = ipc_http_request(endpoint, "POST", "/rpc", bearer_token, Some(&body)).await?;
    let val: Value = resp.json()?;
    if let Some(err) = val.get("error")
        && !err.is_null()
    {
        bail!("IPC JSON-RPC '{method}' returned error: {err}");
    }
    Ok(val.get("result").cloned().unwrap_or(Value::Null))
}
