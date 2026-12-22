//! Tier 2 Out-of-Process JSON-RPC 2.0 (`stdio`) daemon plugin host (DSH / MCP compatible).
//!
//! Enables developers in Python, TypeScript/Node, Go, or Rust to write isolated child-process
//! plugins speaking newline-delimited JSON-RPC 2.0 over `stdin`/`stdout`.

use crate::{HookPoint, Kernel, PluginManifest, PluginTier};
use anyhow::{Context, Result, bail, ensure};
use mocon_protocol::{JsonRpcRequest, JsonRpcResponse};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    pin::Pin,
    process::Stdio,
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, BufWriter},
    process::{Child, Command},
    sync::Mutex,
};

/// OS-level child process isolation & explicit permission-consent policy for Tier-2 JSON-RPC daemons.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ProcessSandboxPolicy {
    /// Isolated scratch working directory assigned to the child process.
    pub isolated_workdir: Option<std::path::PathBuf>,
    /// Explicit environment variable allowlist (`(key, value)`). All non-allowlisted host secrets are scrubbed.
    pub env_whitelist: Vec<(String, String)>,
    /// If `Some`, every permission declared by the child's `mocon.plugin.describe` must be present in this set
    /// (or `"*"` granted); otherwise the child process is immediately terminated before mounting!
    pub approved_permissions: Option<BTreeSet<String>>,
    /// If true on Linux and `bwrap` (`bubblewrap`) is installed, wraps execution in an unprivileged namespace.
    pub prefer_os_container_wrapper: bool,
}

/// Handshake payload returned by an external daemon plugin on `mocon.plugin.describe`.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DaemonDescribeResult {
    pub id: String,
    pub title: String,
    pub version: String,
    #[serde(default)]
    pub permissions: BTreeSet<String>,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub tools: Vec<DaemonToolDecl>,
    #[serde(default)]
    pub ui_contributions: Vec<DaemonUiDecl>,
    #[serde(default)]
    pub quota_adapter_members: Vec<String>,
    #[serde(default)]
    pub hook_points: Vec<HookPoint>,
    #[serde(default)]
    pub verifier_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DaemonUiDecl {
    pub slot: String,
    pub title: String,
    #[serde(default)]
    pub schema: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DaemonToolDecl {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub single_string_bridge: bool,
    #[serde(default)]
    pub input_schema: Value,
}

struct TransportIo {
    child: Option<Child>,
    writer: BufWriter<Pin<Box<dyn AsyncWrite + Send>>>,
    reader: BufReader<Pin<Box<dyn AsyncRead + Send>>>,
}

/// Active out-of-process JSON-RPC 2.0 plugin session (`stdio`, UDS, TCP, or bridged WSS).
pub struct JsonRpcDaemonHost {
    plugin_id: String,
    quota_adapter_members: Vec<String>,
    hook_points: Vec<HookPoint>,
    verifier_ids: Vec<String>,
    next_id: AtomicU64,
    timeout: Duration,
    io: Mutex<TransportIo>,
}

impl JsonRpcDaemonHost {
    /// Spawns a child process with restricted environment, executes `mocon.plugin.describe`,
    /// and mounts all declared capabilities and tools onto `kernel` as scoped effects.
    pub async fn spawn_and_mount(
        kernel: &Kernel,
        program: &str,
        args: &[&str],
        env_whitelist: &[(&str, &str)],
        timeout: Duration,
    ) -> Result<Self> {
        let policy = ProcessSandboxPolicy {
            isolated_workdir: None,
            env_whitelist: env_whitelist
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
            approved_permissions: None,
            prefer_os_container_wrapper: false,
        };
        Self::spawn_and_mount_with_policy(kernel, program, args, &policy, timeout).await
    }

    /// Spawns a Tier-2 out-of-process JSON-RPC 2.0 plugin enforcing [`ProcessSandboxPolicy`]:
    /// environment scrubbing, isolated scratch working directory, OS no-window/namespace flags,
    /// and post-handshake permission consent gating.
    pub async fn spawn_and_mount_with_policy(
        kernel: &Kernel,
        program: &str,
        args: &[&str],
        policy: &ProcessSandboxPolicy,
        timeout: Duration,
    ) -> Result<Self> {
        #[cfg(target_os = "linux")]
        let use_bwrap = policy.prefer_os_container_wrapper
            && std::process::Command::new("bwrap")
                .arg("--version")
                .output()
                .is_ok_and(|o| o.status.success());
        #[cfg(not(target_os = "linux"))]
        let use_bwrap = false;

        #[cfg(target_os = "macos")]
        let use_seatbelt = policy.prefer_os_container_wrapper
            && std::path::Path::new("/usr/bin/sandbox-exec").is_file();
        #[cfg(not(target_os = "macos"))]
        let use_seatbelt = false;

        let mut cmd = if use_bwrap {
            let mut bw = Command::new("bwrap");
            bw.args([
                "--ro-bind",
                "/",
                "/",
                "--dev",
                "/dev",
                "--proc",
                "/proc",
                "--tmpfs",
                "/tmp",
                "--unshare-pid",
                "--die-with-parent",
                "--",
                program,
            ]);
            bw.args(args);
            bw
        } else if use_seatbelt {
            let mut sb = Command::new("/usr/bin/sandbox-exec");
            sb.args([
                "-p",
                "(version 1)(allow default)(deny network-inbound)",
                program,
            ]);
            sb.args(args);
            sb
        } else {
            let mut c = Command::new(program);
            c.args(args);
            c
        };

        cmd.env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        if let Some(workdir) = &policy.isolated_workdir {
            std::fs::create_dir_all(workdir).with_context(|| {
                format!("failed to create sandbox workdir '{}'", workdir.display())
            })?;
            cmd.current_dir(workdir);
        }

        // Preserve minimal OS runtime lookup variables plus explicit whitelist
        for key in ["PATH", "SystemRoot", "PATHEXT", "HOME", "TEMP", "TMP"] {
            if let Ok(val) = std::env::var(key) {
                cmd.env(key, val);
            }
        }
        for (k, v) in &policy.env_whitelist {
            cmd.env(k, v);
        }

        let mut child = cmd
            .spawn()
            .with_context(|| format!("failed to spawn JSON-RPC plugin process '{program}'"))?;
        let stdin = child.stdin.take().context("missing child stdin")?;
        let stdout = child.stdout.take().context("missing child stdout")?;

        Self::handshake_and_mount_internal(
            kernel,
            Some(child),
            BufReader::new(Box::pin(stdout)),
            BufWriter::new(Box::pin(stdin)),
            policy.approved_permissions.as_ref(),
            timeout,
        )
        .await
    }

    /// Attaches to an already-connected duplex byte stream (Unix Domain Socket, TCP socket, or
    /// WebSocket-bridged duplex stream), performs `mocon.plugin.describe`, enforces optional
    /// permission consent, and mounts declared capabilities/tools/UI onto `kernel`.
    pub async fn attach_stream_and_mount<R, W>(
        kernel: &Kernel,
        reader: R,
        writer: W,
        approved_permissions: Option<&BTreeSet<String>>,
        timeout: Duration,
    ) -> Result<Self>
    where
        R: AsyncRead + Send + 'static,
        W: AsyncWrite + Send + 'static,
    {
        Self::handshake_and_mount_internal(
            kernel,
            None,
            BufReader::new(Box::pin(reader)),
            BufWriter::new(Box::pin(writer)),
            approved_permissions,
            timeout,
        )
        .await
    }

    async fn handshake_and_mount_internal(
        kernel: &Kernel,
        child: Option<Child>,
        reader: BufReader<Pin<Box<dyn AsyncRead + Send>>>,
        writer: BufWriter<Pin<Box<dyn AsyncWrite + Send>>>,
        approved_permissions: Option<&BTreeSet<String>>,
        timeout: Duration,
    ) -> Result<Self> {
        let mut host = Self {
            plugin_id: String::new(),
            quota_adapter_members: Vec::new(),
            hook_points: Vec::new(),
            verifier_ids: Vec::new(),
            next_id: AtomicU64::new(1),
            timeout,
            io: Mutex::new(TransportIo {
                child,
                writer,
                reader,
            }),
        };

        let raw_desc = match host.call("mocon.plugin.describe", None).await {
            Ok(d) => d,
            Err(e) => {
                if let Some(ref mut c) = host.io.lock().await.child {
                    let _ = c.kill().await;
                }
                return Err(e);
            }
        };
        let desc: DaemonDescribeResult = match serde_json::from_value(raw_desc)
            .context("invalid mocon.plugin.describe response from daemon plugin")
        {
            Ok(d) => d,
            Err(e) => {
                if let Some(ref mut c) = host.io.lock().await.child {
                    let _ = c.kill().await;
                }
                return Err(e);
            }
        };

        if let Some(approved) = approved_permissions {
            for perm in &desc.permissions {
                if !approved.contains(perm) && !approved.contains("*") {
                    if let Some(ref mut c) = host.io.lock().await.child {
                        let _ = c.kill().await;
                    }
                    bail!(
                        "sandboxed Tier-2 daemon '{}' declared unapproved permission '{}' — user consent required",
                        desc.id,
                        perm
                    );
                }
            }
        }

        let manifest = PluginManifest {
            id: desc.id.clone(),
            title: desc.title,
            version: desc.version,
            tier: PluginTier::JsonRpcDaemon,
            permissions: desc.permissions,
        };
        let capabilities = desc.capabilities;
        let tools = desc.tools;
        let ui_contributions = desc.ui_contributions;
        let quota_members = desc.quota_adapter_members;
        let hook_points = desc.hook_points;
        let verifier_ids = desc.verifier_ids;

        kernel.mount_with(manifest, |scope| {
            for cap in capabilities {
                scope.register_capability(cap, 1, BTreeMap::new())?;
            }
            for tool in tools {
                scope.register_tool(
                    tool.name,
                    tool.description,
                    tool.single_string_bridge,
                    tool.input_schema,
                )?;
            }
            for ui in ui_contributions {
                scope.register_ui_contribution(ui.slot, ui.title, ui.schema);
            }
            Ok(())
        })?;

        host.plugin_id = desc.id;
        host.quota_adapter_members = quota_members;
        host.hook_points = hook_points;
        host.verifier_ids = verifier_ids;
        Ok(host)
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn quota_adapter_members(&self) -> &[String] {
        &self.quota_adapter_members
    }

    pub fn hook_points(&self) -> &[HookPoint] {
        &self.hook_points
    }

    pub fn verifier_ids(&self) -> &[String] {
        &self.verifier_ids
    }

    /// Sends a newline-delimited JSON-RPC 2.0 request and awaits the matching response within `self.timeout`.
    pub async fn call(&self, method: &str, params: Option<Value>) -> Result<Value> {
        let req_id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let req = JsonRpcRequest::new(Value::from(req_id), method, params);
        let mut line = serde_json::to_string(&req)?;
        line.push('\n');

        tokio::time::timeout(self.timeout, async {
            let mut guard = self.io.lock().await;
            guard.writer.write_all(line.as_bytes()).await?;
            guard.writer.flush().await?;

            let mut resp_line = String::new();
            let read = guard.reader.read_line(&mut resp_line).await?;
            ensure!(read > 0, "JSON-RPC daemon plugin closed stream unexpectedly");

            let resp: JsonRpcResponse = serde_json::from_str(resp_line.trim())
                .context("malformed JSON-RPC 2.0 response from daemon plugin")?;
            if let Some(err) = resp.error {
                bail!("JSON-RPC plugin error ({}): {}", err.code, err.message);
            }
            Ok(resp.result.unwrap_or(Value::Null))
        })
        .await
        .with_context(|| format!("JSON-RPC daemon call '{method}' timed out"))?
    }

    /// Unmounts the plugin's scoped effects from `kernel` and terminates any owned child process.
    pub async fn shutdown(self, kernel: &Kernel) -> Result<()> {
        self.shutdown_shared(kernel).await
    }

    /// Terminates any owned child process and unmounts scoped effects through a shared reference.
    pub async fn shutdown_shared(&self, kernel: &Kernel) -> Result<()> {
        if !self.plugin_id.is_empty() {
            let _ = kernel.unmount(&self.plugin_id);
        }
        let mut guard = self.io.lock().await;
        if let Some(ref mut child) = guard.child {
            let _ = child.kill().await;
        }
        Ok(())
    }
}
