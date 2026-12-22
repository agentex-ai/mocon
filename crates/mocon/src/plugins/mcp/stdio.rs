use super::{MAX_RESPONSE, host, notification, validate_env};
use anyhow::{Context, Result, ensure};
use model_gateway::Gateway;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, ChildStdout, Command},
};

#[derive(Clone, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
pub(super) struct Config {
    pub program: PathBuf,
    #[serde(default)]
    args: Vec<String>,
    #[serde(default)]
    env: Vec<String>,
    #[serde(skip)]
    directory: PathBuf,
}

impl Config {
    pub fn configure(&mut self, root: &Path) -> Result<()> {
        self.directory = root.canonicalize().context("找不到 MCP 工作流目录")?;
        ensure!(!self.program.as_os_str().is_empty(), "请填写本机 MCP 程序");
        self.program = self
            .directory
            .join(&self.program)
            .canonicalize()
            .context("找不到本机 MCP 程序")?;
        ensure!(self.program.is_file(), "本机 MCP 程序须为普通文件");
        #[cfg(windows)]
        ensure!(
            self.program
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("exe")),
            "Windows 本机 MCP 程序须为 .exe"
        );
        for name in &self.env {
            validate_env(Some(name))?;
        }
        Ok(())
    }

    pub fn spawn(&self) -> Result<Connection> {
        let mut command = Command::new(&self.program);
        command
            .args(&self.args)
            .current_dir(&self.directory)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        for name in ["PATH", "SystemRoot", "WINDIR"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        for name in &self.env {
            let value = std::env::var_os(name)
                .with_context(|| format!("本机 MCP 程序需要环境变量 {name}"))?;
            command.env(name, value);
        }
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = command.spawn().context("无法启动本机 MCP 程序")?;
        let input = child.stdin.take().context("无法连接 MCP 标准输入")?;
        let output = BufReader::new(child.stdout.take().context("无法连接 MCP 标准输出")?);
        Ok(Connection {
            child,
            input,
            output,
        })
    }
}

pub(super) struct Connection {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Connection {
    pub async fn request(
        &mut self,
        body: Vec<u8>,
        id: Option<u64>,
        broker: Option<(&host::Broker, Option<&Gateway>)>,
    ) -> Result<Value> {
        exchange(&mut self.input, &mut self.output, &body, id, broker).await
    }

    pub fn close(self) {
        let Self {
            mut child,
            input,
            output,
        } = self;
        drop(input);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                let _output = output;
                let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
            });
        }
    }
}

async fn write_frame(input: &mut (impl AsyncWrite + Unpin), bytes: &[u8]) -> Result<()> {
    ensure!(bytes.len() <= 64 * 1024, "MCP 请求超过 64 KiB");
    input.write_all(bytes).await?;
    input.write_all(b"\n").await?;
    input.flush().await?;
    Ok(())
}

async fn exchange(
    input: &mut (impl AsyncWrite + Unpin),
    output: &mut (impl AsyncBufRead + Unpin),
    body: &[u8],
    id: Option<u64>,
    broker: Option<(&host::Broker, Option<&Gateway>)>,
) -> Result<Value> {
    write_frame(input, body)
        .await
        .context("无法发送本机 MCP 请求")?;
    let Some(id) = id else { return Ok(Value::Null) };
    let mut output = output.take(MAX_RESPONSE as u64 + 1);
    let mut line = Vec::new();
    let mut callbacks = 0;
    loop {
        line.clear();
        let count = output.read_until(b'\n', &mut line).await?;
        ensure!(output.limit() > 0, "MCP 响应超过 128 KiB");
        ensure!(
            count > 0 && line.ends_with(b"\n"),
            "本机 MCP 程序在返回完整响应前退出"
        );
        let reply: Value = serde_json::from_slice(&line).context("本机 MCP 的输出须为逐行 JSON")?;
        if notification(&reply) {
            continue;
        }
        if reply["jsonrpc"] == "2.0"
            && reply["method"] == "ping"
            && (reply["id"].is_number() || reply["id"].is_string())
        {
            let pong = serde_json::to_vec(&json!({"jsonrpc":"2.0","id":reply["id"],"result":{}}))?;
            write_frame(input, &pong).await?;
            continue;
        }
        if reply["jsonrpc"] == "2.0"
            && let Some(method @ ("agentex/capabilities/list" | "agentex/capabilities/call")) =
                reply["method"].as_str()
            && (reply["id"].is_number() || reply["id"].as_str().is_some_and(|id| id.len() <= 80))
        {
            callbacks += 1;
            let result = if let Some((broker, gateway)) = broker.filter(|_| callbacks <= 8) {
                broker.handle(gateway, method, &reply["params"]).await
            } else {
                Err(host::DENIED)
            };
            let reply = match result {
                Ok(data) => json!({"jsonrpc":"2.0","id":reply["id"],"result":data}),
                Err(code) => {
                    json!({"jsonrpc":"2.0","id":reply["id"],"error":{"code":code,"message":match code {
                        host::DENIED => "能力未经授权",
                        host::TIMEOUT => "能力调用超时",
                        _ => "能力暂不可用",
                    }}})
                }
            };
            write_frame(input, &serde_json::to_vec(&reply)?).await?;
            continue;
        }
        ensure!(
            reply["jsonrpc"] == "2.0" && reply["id"] == id && reply.get("method").is_none(),
            "MCP 响应标识不匹配"
        );
        return Ok(reply);
    }
}

#[tokio::test]
async fn reads_bounded_stdio_replies_and_answers_ping() -> Result<()> {
    use super::rpc_result;

    let (client, server) = tokio::io::duplex(MAX_RESPONSE + 1);
    let (output, mut input) = tokio::io::split(client);
    let mut output = BufReader::new(output);
    let result = exchange(
        &mut input,
        &mut output,
        br#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        Some(2),
        None,
    );
    let server = async move {
        let (reader, mut writer) = tokio::io::split(server);
        let mut reader = BufReader::new(reader);
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        assert!(line.contains("tools/list"));
        writer.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/message\"}\n{\"jsonrpc\":\"2.0\",\"id\":\"check\",\"method\":\"ping\"}\n").await?;
        line.clear();
        reader.read_line(&mut line).await?;
        assert_eq!(serde_json::from_str::<Value>(&line)?["id"], "check");
        writer.write_all(br#"{"jsonrpc":"2.0","id":"no-grant","method":"agentex/capabilities/call","params":{"id":"peer/search","arguments":{}}}"#).await?;
        writer.write_all(b"\n").await?;
        line.clear();
        reader.read_line(&mut line).await?;
        let denied = serde_json::from_str::<Value>(&line)?;
        assert_eq!(denied["id"], "no-grant");
        assert_eq!(denied["error"]["code"], host::DENIED);
        writer
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[]}}\n")
            .await?;
        line.clear();
        reader.read_line(&mut line).await?;
        writer.write_all(&vec![b' '; MAX_RESPONSE + 1]).await?;
        Ok::<_, anyhow::Error>(())
    };
    let server = tokio::spawn(server);
    let reply = tokio::time::timeout(std::time::Duration::from_secs(2), result).await??;
    assert_eq!(rpc_result(reply, 2)?["tools"], json!([]));
    let error = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        exchange(&mut input, &mut output, b"{}", Some(3), None),
    )
    .await?
    .unwrap_err();
    assert!(error.to_string().contains("128 KiB"));
    server.await??;
    Ok(())
}
