use super::{
    code_patch,
    context_pack::{self, Pack},
    process,
};
use crate::run::Artifact;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Cursor},
    path::{Component, Path},
    process::Command,
    time::{Duration, Instant},
};
use zip::ZipArchive;

const MAX_PROJECT: usize = 64 * 1024 * 1024;
const MAX_LOG: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Settings {
    argv: Vec<String>,
    wsl_distribution: Option<String>,
    bubblewrap: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct Report {
    pub passed: bool,
    pub text: String,
}

pub(crate) fn patch_digest(patch: &str) -> String {
    format!("{:x}", Sha256::digest(patch.as_bytes()))
}

pub(crate) fn artifact_name(number: usize) -> String {
    format!("patch-test-{number}.txt")
}

pub(crate) fn artifact(number: usize, content: String) -> Artifact {
    Artifact {
        name: artifact_name(number),
        content,
        comparison: None,
        image: None,
        video: None,
        document: None,
        template: None,
    }
}

pub(crate) fn check_candidate(
    plugins: Option<&Path>,
    workflow: &str,
    pack: &Pack,
    name: &str,
    patch: &str,
) -> Result<Option<Report>> {
    if let Some(plugins) = plugins
        && let Some((repo, settings)) =
            context_pack::configured_verification(plugins, pack, workflow)?
    {
        return verify(&repo, pack, name, patch, settings).map(Some);
    }
    code_patch::validate(pack, name, patch)?;
    Ok(None)
}

fn extract(bytes: Vec<u8>, root: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    ensure!(archive.len() <= 4096, "测试快照超过 4096 个条目");
    let mut remaining = MAX_PROJECT as u64;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index)?;
        let path = file.enclosed_name().context("测试快照路径越界")?;
        ensure!(!file.is_symlink(), "测试快照需要普通文件和目录");
        for component in path.components() {
            let Component::Normal(part) = component else {
                anyhow::bail!("测试快照路径无效");
            };
            let part = part.to_str().context("测试快照路径须使用 UTF-8")?;
            let portable = part.trim_start_matches('.');
            ensure!(
                !part.eq_ignore_ascii_case(".git") && code_patch::valid_path(portable),
                "测试快照路径无效：{part}"
            );
        }
        let path = root.join(path);
        if file.is_dir() {
            fs::create_dir_all(path)?;
        } else {
            remaining = remaining
                .checked_sub(file.size())
                .context("测试快照超过 64 MiB")?;
            fs::create_dir_all(path.parent().context("缺少测试目录")?)?;
            let mut output = File::create_new(path)?;
            io::copy(&mut file, &mut output)?;
            #[cfg(unix)]
            if let Some(mode) = file.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                output.set_permissions(fs::Permissions::from_mode(0o644 | (mode & 0o111)))?;
            }
        }
    }
    Ok(())
}

fn sandbox(settings: Settings, input: &Path, empty: &File) -> Result<Report> {
    let Settings {
        argv,
        wsl_distribution,
        bubblewrap,
    } = settings;
    ensure!(
        (1..=32).contains(&argv.len())
            && !argv[0].is_empty()
            && argv
                .iter()
                .all(|arg| arg.len() <= 2048 && !arg.contains('\0')),
        "测试命令须为有效的参数数组"
    );
    let binary = bubblewrap.as_deref().unwrap_or("/usr/bin/bwrap");
    ensure!(
        binary.starts_with('/') && !binary.chars().any(char::is_control),
        "请使用 Linux bubblewrap 的绝对路径"
    );
    let (timeout_secs, max_log) =
        if crate::run::HarnessProfile::from_env() == crate::run::HarnessProfile::Coding {
            (120u64, 64 * 1024)
        } else {
            (30u64, MAX_LOG)
        };
    let timeout_arg = timeout_secs.to_string();
    let deadline = Instant::now() + Duration::from_secs(timeout_secs + 15);
    let (mut command, source) = if cfg!(windows) {
        let distro = wsl_distribution
            .as_deref()
            .filter(|name| {
                !name.is_empty() && !name.starts_with('-') && !name.chars().any(char::is_control)
            })
            .context("Windows 节点须配置测试用 WSL 发行版")?;
        let mut wsl = Command::new("wsl.exe");
        wsl.args([
            "--distribution",
            distro,
            "--exec",
            "/bin/wslpath",
            "-a",
            "-u",
        ])
        .arg(input);
        let output = process::read(&mut wsl, empty, "WSL 测试路径转换", deadline, 4096)?;
        ensure!(
            output.status.success(),
            "无法转换 WSL 测试路径：{}",
            output.stderr
        );
        let path = std::str::from_utf8(&output.bytes)?.trim().to_owned();
        ensure!(path.starts_with('/'), "WSL 测试路径无效");
        let mut wsl = Command::new("wsl.exe");
        wsl.args(["--distribution", distro, "--exec", "/usr/bin/timeout"]);
        (wsl, path)
    } else {
        ensure!(
            cfg!(target_os = "linux") && wsl_distribution.is_none(),
            "隔离测试需要 Linux 或配置了 WSL 的 Windows 节点"
        );
        (
            Command::new("/usr/bin/timeout"),
            input.to_str().context("测试路径须使用 UTF-8")?.to_owned(),
        )
    };
    command.args([
        "-k",
        "2",
        &timeout_arg,
        binary,
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--new-session",
        "--die-with-parent",
        "--cap-drop",
        "ALL",
        "--clearenv",
        "--setenv",
        "PATH",
        "/usr/bin:/bin",
        "--setenv",
        "HOME",
        "/tmp",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--size",
        "33554432",
        "--tmpfs",
        "/tmp",
        "--size",
        "134217728",
        "--tmpfs",
        "/work",
        "--ro-bind",
        &source,
        "/input",
    ]);
    for runtime in [
        "/bin",
        "/lib",
        "/lib64",
        "/usr/bin",
        "/usr/lib",
        "/usr/lib64",
        "/usr/share",
        "/etc/ld.so.cache",
    ] {
        command.args(["--ro-bind-try", runtime, runtime]);
    }
    // ponytail: run one configured command in a bounded memory workspace.
    // External dependencies must already be part of the node's runtime.
    command
        .args([
            "--chdir",
            "/work",
            "--",
            "/bin/sh",
            "-c",
            "exec 2>&1; cp -R /input/. /work/ || exit $?; exec \"$@\"",
            "mocon-test",
        ])
        .args(&argv);
    let output = process::read(&mut command, empty, "隔离项目测试", deadline, max_log)?;
    let passed = output.status.success();
    let text = String::from_utf8_lossy(&output.bytes);
    let details = if output.stderr.is_empty() {
        ""
    } else {
        &output.stderr
    };
    Ok(Report {
        passed,
        text: format!(
            "隔离项目测试 {}\n{}\n\n{text}{details}",
            if passed { "通过" } else { "失败" },
            output.status
        ),
    })
}

pub(crate) fn verify(
    repo: &Path,
    pack: &Pack,
    patch_name: &str,
    patch: &str,
    settings: Settings,
) -> Result<Report> {
    code_patch::validate(pack, patch_name, patch)?;
    code_patch::require_commit(repo, &pack.revision)?;
    let scratch = tempfile::tempdir()?;
    let stage = scratch.path().join("source");
    fs::create_dir(&stage)?;
    let empty = tempfile::tempfile()?;
    let archive = process::read_prepared(
        code_patch::git(repo).args(["archive", "--format=zip", &pack.revision]),
        &empty,
        "导出选定的 Git 提交",
        Instant::now() + Duration::from_secs(20),
        MAX_PROJECT,
    )?;
    ensure!(
        archive.status.success(),
        "无法导出 Git 提交：{}",
        archive.stderr
    );
    extract(archive.bytes, &stage)?;
    for file in &pack.files {
        ensure!(
            fs::read(stage.join(&file.name))? == file.text.as_bytes(),
            "测试快照与提交时保存的 {} 不一致",
            file.name
        );
    }
    let candidate = scratch.path().join("candidate.patch");
    fs::write(&candidate, patch)?;
    code_patch::read(
        code_patch::git(&stage)
            .env("GIT_CEILING_DIRECTORIES", scratch.path())
            .args(["apply", "--"])
            .arg(&candidate),
    )?;
    let mut report = sandbox(settings, &stage, &empty)?;
    report.text.push_str(&format!(
        "\n\nGit 基线 {}\n补丁 SHA-256 {}\n",
        pack.revision,
        patch_digest(patch)
    ));
    Ok(report)
}
