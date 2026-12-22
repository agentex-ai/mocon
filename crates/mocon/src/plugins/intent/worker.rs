use super::native::HIDDEN_SIZE;
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::{Child, ChildStdin, ChildStdout, Command},
    sync::Mutex,
    time::timeout,
};

const HELLO: &[u8] = b"mocon-valen-v1\n";
const MAX_PROMPT: usize = 128 * 1024;
// Android may run without the CPU instructions available to the desktop build.
const INFERENCE_TIMEOUT: Duration =
    Duration::from_secs(if cfg!(target_os = "android") { 30 } else { 8 });

pub(super) struct LocalWorker {
    program: PathBuf,
    model: PathBuf,
    threads: u16,
    args: Vec<String>,
    running: Mutex<Option<Worker>>,
}

struct Worker {
    _child: Child,
    input: ChildStdin,
    output: ChildStdout,
}

fn command_args(args: &[String], model: &Path, threads: u16) -> Result<Vec<OsString>> {
    let model = model.to_str().context("本机 worker 模型路径必须为 UTF-8")?;
    Ok(args
        .iter()
        .map(|arg| {
            OsString::from(
                arg.replace("{model}", model)
                    .replace("{threads}", &threads.to_string()),
            )
        })
        .collect())
}

impl LocalWorker {
    pub(super) fn configure(
        dir: &Path,
        program: &Path,
        model: &Path,
        threads: Option<u16>,
        args: Option<&[String]>,
        allow_model_directory: bool,
    ) -> Result<Self> {
        let file = |path: &Path, kind: &str| -> Result<PathBuf> {
            let absolute = dir
                .join(path)
                .canonicalize()
                .with_context(|| format!("无法定位 {kind}"))?;
            ensure!(
                absolute.is_file() || (allow_model_directory && absolute.is_dir()),
                "{kind}必须是文件或允许的模型目录"
            );
            Ok(absolute)
        };
        let threads = threads.unwrap_or_else(|| {
            std::thread::available_parallelism().map_or(1, |cpus| cpus.get().min(8) as u16)
        });
        ensure!(threads > 0, "本地推荐线程数须大于零");
        let args = args.map_or_else(
            || vec!["{model}".into(), "{threads}".into()],
            |args| args.to_vec(),
        );
        ensure!(
            !args.is_empty() && args.len() <= 16,
            "本机 worker 参数数量无效"
        );
        ensure!(
            args.iter().all(|arg| {
                !arg.is_empty() && arg.len() <= 1024 && !arg.chars().any(char::is_control)
            }),
            "本机 worker 参数无效"
        );
        Ok(Self {
            program: file(program, "VALEN 推理程序")?,
            model: file(model, "VALEN GGUF 模型")?,
            threads,
            args,
            running: Mutex::new(None),
        })
    }

    async fn start(&self) -> Result<Worker> {
        let mut command = Command::new(&self.program);
        for arg in command_args(&self.args, &self.model, self.threads)? {
            command.arg(arg);
        }
        command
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
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let mut child = command.spawn().context("无法启动 VALEN 推理程序")?;
        let input = child.stdin.take().context("无法连接 VALEN 输入")?;
        let mut output = child.stdout.take().context("无法连接 VALEN 输出")?;
        let mut hello = [0; HELLO.len()];
        output
            .read_exact(&mut hello)
            .await
            .context("VALEN 未能加载模型")?;
        ensure!(hello == HELLO, "VALEN 推理程序版本不匹配");
        Ok(Worker {
            _child: child,
            input,
            output,
        })
    }

    pub(super) async fn hidden(&self, prompt: &str) -> Result<[f32; HIDDEN_SIZE]> {
        ensure!(
            !prompt.is_empty() && prompt.len() <= MAX_PROMPT,
            "工作流推荐输入过长"
        );
        let mut running = self.running.lock().await;
        // The in-flight future owns the child, so timeout or cancellation drops it before a retry.
        let mut bytes = [0_u8; HIDDEN_SIZE * 4];
        let mut worker = running.take();
        if let Some(process) = &mut worker
            && process.exchange(prompt, &mut bytes).await?.is_err()
        {
            // An exited worker can leave a broken pipe. Reclassifying the same prompt is safe.
            worker = None;
        }
        let worker = match worker {
            Some(worker) => worker,
            None => {
                let mut worker = timeout(Duration::from_secs(20), self.start())
                    .await
                    .context("VALEN 启动超时")??;
                worker
                    .exchange(prompt, &mut bytes)
                    .await?
                    .context("VALEN 推理程序提前退出")?;
                worker
            }
        };
        *running = Some(worker);
        Ok(std::array::from_fn(|index| {
            f32::from_le_bytes(bytes[index * 4..(index + 1) * 4].try_into().unwrap())
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_arguments_expand_model_and_threads() -> Result<()> {
        let args = vec![
            "--model".into(),
            "{model}".into(),
            "--threads={threads}".into(),
        ];
        let expanded = command_args(&args, Path::new("valen.bin"), 4)?;
        assert_eq!(expanded[0], OsString::from("--model"));
        assert_eq!(expanded[1], OsString::from("valen.bin"));
        assert_eq!(expanded[2], OsString::from("--threads=4"));
        Ok(())
    }
}

impl Worker {
    async fn exchange(&mut self, prompt: &str, bytes: &mut [u8]) -> Result<std::io::Result<()>> {
        timeout(INFERENCE_TIMEOUT, async {
            self.input.write_u32_le(prompt.len() as u32).await?;
            self.input.write_all(prompt.as_bytes()).await?;
            self.output.read_exact(bytes).await?;
            Ok(())
        })
        .await
        .context("VALEN 推理超时")
    }
}
