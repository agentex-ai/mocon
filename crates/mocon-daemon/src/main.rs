use anyhow::{Context, Result};
use mocon_daemon::{IpcEndpoint, default_ipc_endpoint, ipc_http_request, ipc_rpc_call};
use serde_json::{Value, json};
use std::{net::SocketAddr, path::PathBuf};

#[tokio::main]
async fn main() -> Result<()> {
    let (mut data_dir, home_dir) = mocon_daemon::default_paths()?;
    let mut explicit_tcp_listen: Option<SocketAddr> = None;
    let mut custom_ipc: Option<String> = None;
    let mut enable_tls = false;
    let mut ipc_rpc_req: Option<(String, Value)> = None;
    let mut ipc_get_path: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--ipc" => {
                let raw = args
                    .next()
                    .context("--ipc requires <UDS_PATH_OR_WINDOWS_NAMED_PIPE>")?;
                custom_ipc = Some(raw);
            }
            "--ipc-rpc" => {
                let method = args
                    .next()
                    .context("--ipc-rpc requires <METHOD> [<JSON_PARAMS>]")?;
                let params_val = match args.next() {
                    Some(raw_json) => serde_json::from_str(&raw_json)
                        .context("invalid JSON params passed to --ipc-rpc")?,
                    None => json!({}),
                };
                ipc_rpc_req = Some((method, params_val));
            }
            "--ipc-get" => {
                let path = args.next().context("--ipc-get requires <HTTP_PATH>")?;
                ipc_get_path = Some(path);
            }
            "--listen" => {
                let raw = args.next().context("--listen requires <IP:PORT>")?;
                explicit_tcp_listen =
                    Some(raw.parse().context("invalid --listen socket address")?);
            }
            "--data-dir" => {
                let raw = args.next().context("--data-dir requires <PATH>")?;
                data_dir = PathBuf::from(raw);
            }
            "--tls" => {
                enable_tls = true;
            }
            "--mcp-server" => {
                return mocon_daemon::run_mcp_stdio_server(data_dir).await;
            }
            "--demo-quota-rpc-plugin" => {
                return mocon_daemon::run_demo_quota_rpc_daemon().await;
            }
            "--help" | "-h" => {
                println!(
                    "Agentex AI Hub Daemon (Zero-Inbound-Port Default)\n\
                     Usage:\n\
                     \x20 mocon-daemon [--ipc <UDS_OR_NAMED_PIPE>] [--data-dir <PATH>]\n\
                     \x20 mocon-daemon --ipc-rpc <METHOD> ['{{\"key\":\"val\"}}'] [--ipc <ENDPOINT>]\n\
                     \x20 mocon-daemon --ipc-get <PATH> [--ipc <ENDPOINT>]\n\
                     \x20 mocon-daemon --mcp-server [--data-dir <PATH>]\n\
                     \x20 mocon-daemon --listen <IP:PORT> [--tls]  (optional legacy TCP mode)"
                );
                return Ok(());
            }
            other => anyhow::bail!("unknown argument '{other}' (try --help)"),
        }
    }

    let ipc_endpoint = match custom_ipc {
        Some(ref raw) => IpcEndpoint::parse(raw)?,
        None => default_ipc_endpoint(&data_dir),
    };

    if let Some((method, params)) = ipc_rpc_req {
        let res = ipc_rpc_call(&ipc_endpoint, &method, params, None).await?;
        println!("{}", serde_json::to_string_pretty(&res)?);
        return Ok(());
    }

    if let Some(path) = ipc_get_path {
        let resp = ipc_http_request(&ipc_endpoint, "GET", &path, None, None).await?;
        println!("{}", resp.text());
        return Ok(());
    }

    if let Some(listen) = explicit_tcp_listen {
        return mocon_daemon::bind_and_run_with_options(listen, data_dir, home_dir, enable_tls)
            .await;
    }

    // Default: 100% Zero-Inbound-Port OS-native IPC (UDS `0600` on Unix, Named Pipe on Windows)
    mocon_daemon::bind_and_run_ipc(ipc_endpoint, data_dir, home_dir).await
}
