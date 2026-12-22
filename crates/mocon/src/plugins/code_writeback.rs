use super::{
    code_patch,
    context_pack::{Pack, plain_directory, plain_file},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    io::ErrorKind,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Ready,
    Applied,
    AlreadyPresent,
}

pub(crate) struct Inspection {
    pub state: State,
    pub paths: Vec<String>,
    pub destination: String,
}

fn git(repo: &Path) -> Command {
    let mut command = code_patch::git(repo);
    command.args(["-c", "core.fsmonitor=false", "-c", "protocol.allow=never"]);
    command
}

fn output_path(command: &mut Command) -> Result<PathBuf> {
    let bytes = code_patch::read(command)?;
    let path = PathBuf::from(std::str::from_utf8(&bytes)?.trim_end_matches(['\r', '\n']));
    ensure!(path.is_absolute(), "Git 返回的仓库路径无效");
    Ok(path)
}

fn require_head(repo: &Path, commit: &str) -> Result<()> {
    let head = code_patch::read(git(repo).args(["rev-parse", "--verify", "HEAD"]))?;
    ensure!(
        std::str::from_utf8(&head)?.trim() == commit,
        "当前 HEAD 已偏离补丁记录的 Git 基线"
    );
    Ok(())
}

fn require_safe_targets(repo: &Path, paths: &[String], pack: &Pack) -> Result<()> {
    for name in paths {
        let mut path = repo.to_owned();
        let mut parts = name.split('/').peekable();
        while let Some(part) = parts.next() {
            path.push(part);
            let metadata = match fs::symlink_metadata(&path) {
                Err(error)
                    if error.kind() == ErrorKind::NotFound && pack.new_files.contains(name) =>
                {
                    break;
                }
                result => result.with_context(|| format!("找不到目标文件：{name}"))?,
            };
            let safe = if parts.peek().is_some() {
                plain_directory(&metadata)
            } else {
                plain_file(&metadata)
            };
            ensure!(safe, "目标路径含链接或特殊文件：{name}");
        }
    }
    let filters = code_patch::read(
        git(repo)
            .args(["check-attr", "-z", "filter", "--"])
            .args(paths),
    )?;
    let mut values = filters
        .strip_suffix(b"\0")
        .context("无法核对 Git 文件过滤器")?
        .split(|byte| *byte == 0);
    for path in paths {
        ensure!(
            values.next() == Some(path.as_bytes())
                && values.next() == Some(b"filter")
                && matches!(values.next(), Some(b"unspecified" | b"unset")),
            "目标文件配置了外部 Git 过滤器：{path}"
        );
    }
    ensure!(values.next().is_none(), "Git 返回了意外的文件过滤器");
    Ok(())
}

pub(crate) fn check(
    repository: &Path,
    pack: &Pack,
    name: &str,
    patch: &str,
    confirm: Option<&str>,
) -> Result<Inspection> {
    let paths = code_patch::validate(pack, name, patch)?;
    let repo = output_path(git(repository).args(["rev-parse", "--show-toplevel"]))?;
    let physical = repo.canonicalize()?;
    let destination = physical.to_str().context("工作区路径须为 UTF-8")?;
    ensure!(
        confirm.is_none_or(|expected| expected == destination),
        "工作区位置与预览不一致"
    );
    require_head(&repo, &pack.revision)?;
    require_safe_targets(&repo, &paths, pack)?;
    let staged = code_patch::read(
        git(&repo)
            .args([
                "diff-index",
                "--cached",
                "--name-only",
                "--no-ext-diff",
                "-z",
                &pack.revision,
                "--",
            ])
            .args(&paths),
    )?;
    ensure!(staged.is_empty(), "补丁目标存在已暂存的修改");

    // Keep the patch's index and generated Git objects in a disposable directory.
    // The actual apply checks the worktree against the pinned entries again.
    let scratch = tempfile::tempdir()?;
    let index = scratch.path().join("index");
    let objects = scratch.path().join("objects");
    fs::create_dir(&objects)?;
    let alternate = output_path(git(&repo).args([
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "objects",
    ]))?;
    let alternate = env::join_paths([alternate])?;
    let isolated = || {
        let mut command = git(&repo);
        command
            .env("GIT_INDEX_FILE", &index)
            .env("GIT_OBJECT_DIRECTORY", &objects)
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", &alternate);
        command
    };
    let entries = code_patch::read(
        git(&repo)
            .args(["ls-tree", "--full-tree", "-z", &pack.revision, "--"])
            .args(&paths),
    )?;
    let tree = scratch.path().join("entries");
    fs::write(&tree, entries)?;
    code_patch::read(
        isolated()
            .args(["update-index", "-z", "--index-info"])
            .stdin(File::open(tree)?),
    )?;
    let candidate = scratch.path().join("candidate.patch");
    fs::write(&candidate, patch)?;
    code_patch::read(isolated().args(["update-index", "-q", "--refresh"]))?;
    let status = isolated()
        .args(["apply", "--check", "--index", "--"])
        .arg(&candidate)
        .output()?;
    let state = if status.status.success() {
        if confirm.is_some() {
            ensure!(repo.canonicalize()? == physical, "工作区位置已变更");
            require_head(&repo, &pack.revision)?;
            require_safe_targets(&repo, &paths, pack)?;
            code_patch::read(isolated().args(["apply", "--index", "--"]).arg(&candidate))?;
            State::Applied
        } else {
            State::Ready
        }
    } else {
        code_patch::read(isolated().args(["apply", "--cached", "--"]).arg(&candidate))?;
        code_patch::read(isolated().args(["update-index", "-q", "--refresh"]))?;
        let reverse = isolated()
            .args(["apply", "--check", "--reverse", "--index", "--"])
            .arg(&candidate)
            .output()?;
        ensure!(
            reverse.status.success(),
            "目标文件与批准的基线或补丁结果不一致：{}",
            String::from_utf8_lossy(&status.stderr).trim()
        );
        State::AlreadyPresent
    };
    Ok(Inspection {
        state,
        paths,
        destination: destination.to_owned(),
    })
}
