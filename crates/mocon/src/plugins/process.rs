use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    io::{Read, Seek},
    process::{Command, ExitStatus, Stdio},
    time::{Duration, Instant},
};

pub(super) struct Output {
    pub status: ExitStatus,
    pub bytes: Vec<u8>,
    pub stderr: String,
}

pub(super) fn read(
    command: &mut Command,
    input: &File,
    name: &str,
    deadline: Instant,
    limit: usize,
) -> Result<Output> {
    command.env_clear();
    for key in ["PATH", "SystemRoot", "WINDIR"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    read_prepared(command, input, name, deadline, limit)
}

pub(super) fn read_prepared(
    command: &mut Command,
    input: &File,
    name: &str,
    deadline: Instant,
    limit: usize,
) -> Result<Output> {
    ensure!(Instant::now() < deadline, "{name}超时");
    let mut stdout = tempfile::tempfile()?;
    let mut stderr = tempfile::tempfile()?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .stdin(Stdio::from(input.try_clone()?))
        .stdout(Stdio::from(stdout.try_clone()?))
        .stderr(Stdio::from(stderr.try_clone()?))
        .spawn()
        .with_context(|| format!("无法启动{name}"))?;
    let status = (|| {
        loop {
            ensure!(
                stdout.metadata()?.len() <= limit as u64,
                "{name}输出超过本地处理预算"
            );
            if let Some(status) = child.try_wait()? {
                return Ok::<_, anyhow::Error>(status);
            }
            if Instant::now() >= deadline {
                bail!("{name}超时");
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    })();
    if status.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let status = status?;
    let mut bytes = Vec::new();
    stdout.rewind()?;
    stdout.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "{name}输出超过本地处理预算");
    let mut diagnostics = Vec::new();
    stderr.rewind()?;
    stderr.take(4096).read_to_end(&mut diagnostics)?;
    Ok(Output {
        status,
        bytes,
        stderr: String::from_utf8_lossy(&diagnostics).into_owned(),
    })
}
