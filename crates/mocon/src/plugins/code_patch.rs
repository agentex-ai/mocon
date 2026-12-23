use super::context_pack::Pack;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process::Command,
};

pub(super) fn valid_path(path: &str) -> bool {
    path.len() <= 160
        && path.split('/').all(|part| {
            let stem = part
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            !stem.is_empty()
                && !part.ends_with('.')
                && !matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
                && !matches!(
                    stem.as_bytes(),
                    [b'c', b'o', b'm', b'1'..=b'9'] | [b'l', b'p', b't', b'1'..=b'9']
                )
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        })
}

pub(super) fn git(directory: &Path) -> Command {
    let mut command = Command::new("git");
    for (key, _) in env::vars_os() {
        if key.to_string_lossy().starts_with("GIT_") {
            command.env_remove(key);
        }
    }
    command
        .args([
            "--no-pager",
            "--no-replace-objects",
            "--literal-pathspecs",
            "-C",
        ])
        .arg(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env(
            "GIT_CONFIG_GLOBAL",
            if cfg!(windows) { "NUL" } else { "/dev/null" },
        )
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    command
}

pub(super) fn read(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output().context("无法运行 Git，请确认已安装 Git")?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr);
        let detail = error.trim().chars().take(800).collect::<String>();
        bail!("Git 检查未通过：{detail}");
    }
    Ok(output.stdout)
}

pub(super) fn require_commit(repo: &Path, commit: &str) -> Result<()> {
    ensure!(
        matches!(commit.len(), 40 | 64)
            && commit
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase()),
        "仓库版本须为完整的小写 Git 提交哈希"
    );
    let actual = read(git(repo).args(["rev-parse", "--verify", &format!("{commit}^{{commit}}")]))?;
    ensure!(
        std::str::from_utf8(&actual)?.trim() == commit,
        "版本须指向 Git 提交"
    );
    Ok(())
}

pub(super) fn snapshot(repo: &Path, commit: &str, name: &str, limit: u64) -> Result<Vec<u8>> {
    ensure!(valid_path(name), "代码文件路径无效：{name}");
    let entry = read(git(repo).args(["ls-tree", "--full-tree", "-z", commit, "--", name]))?;
    let (kind, path) = std::str::from_utf8(&entry)?
        .strip_suffix('\0')
        .and_then(|entry| entry.split_once('\t'))
        .context("选定版本中没有此文件")?;
    let object = kind
        .strip_prefix("100644 blob ")
        .or_else(|| kind.strip_prefix("100755 blob "))
        .filter(|_| path == name)
        .context("只能读取选定提交里的普通文件")?;
    let size = read(git(repo).args(["cat-file", "-s", object]))?;
    let size: u64 = std::str::from_utf8(&size)?.trim().parse()?;
    ensure!(size <= limit, "代码资料超过 128 KiB");
    read(git(repo).args(["cat-file", "blob", object]))
}

pub(super) fn require_new_path(repo: &Path, commit: &str, name: &str) -> Result<()> {
    ensure!(valid_path(name), "新文件路径无效：{name}");
    let mut tree = commit.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        let entries = read(git(repo).args(["ls-tree", "-z", &tree]))?;
        let mut child = None;
        for entry in entries
            .split(|byte| *byte == 0)
            .filter(|entry| !entry.is_empty())
        {
            let separator = entry
                .iter()
                .position(|byte| *byte == b'\t')
                .context("Git 树条目无效")?;
            let candidate = &entry[separator + 1..];
            if candidate.eq_ignore_ascii_case(part.as_bytes()) {
                ensure!(
                    child.is_none() && candidate == part.as_bytes(),
                    "新文件路径与提交中的大小写不同或存在冲突：{name}"
                );
                child = Some(std::str::from_utf8(&entry[..separator])?);
            }
        }
        let Some(child) = child else { return Ok(()) };
        ensure!(parts.peek().is_some(), "新文件在指定提交中已存在：{name}");
        tree = child
            .strip_prefix("040000 tree ")
            .with_context(|| format!("新文件路径经过非目录条目：{name}"))?
            .to_owned();
    }
    bail!("无法核对新文件路径：{name}")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    path: String,
    before: String,
    after: String,
}

fn patch_limits() -> (usize, usize, usize) {
    if crate::run::HarnessProfile::from_env() == crate::run::HarnessProfile::Coding {
        (32, 512 * 1024, 256 * 1024)
    } else {
        (8, 128 * 1024, 24 * 1024)
    }
}

pub(crate) fn draft(pack: &Pack, edits: Value) -> Result<String> {
    let (max_edits, max_file_bytes, _) = patch_limits();
    let edits: Vec<Edit> = serde_json::from_value(edits).context("请提供文件路径、原文和新内容")?;
    ensure!(
        pack.is_git() && (1..=max_edits).contains(&edits.len()),
        "请提交 1–{max_edits} 处代码修改"
    );
    let mut files: BTreeMap<&str, (Option<&str>, String)> = BTreeMap::new();
    for edit in &edits {
        ensure!(
            valid_path(&edit.path)
                && !edit.after.contains('\0')
                && edit.after.len() <= max_file_bytes,
            "代码修改参数无效或超出文件大小上限"
        );
        if pack.new_files.contains(&edit.path) {
            ensure!(
                edit.before.is_empty()
                    && !edit.after.trim().is_empty()
                    && !files.contains_key(edit.path.as_str()),
                "新文件 {} 须一次提交完整的非空正文，原文填空字符串",
                edit.path
            );
            files.insert(&edit.path, (None, edit.after.clone()));
            continue;
        }
        let original = pack
            .files
            .iter()
            .find(|file| file.name == edit.path)
            .with_context(|| format!("补丁只能修改已选文本文件：{}", edit.path))?;
        ensure!(!edit.before.is_empty(), "已有文件需要精确的待替换原文");
        let (_, text) = files
            .entry(&original.name)
            .or_insert_with(|| (Some(&original.text), original.text.clone()));
        let offset = text
            .find(&edit.before)
            .filter(|offset| text.rfind(&edit.before) == Some(*offset))
            .with_context(|| format!("{} 的原文必须逐字匹配一处，请补充上下文", edit.path))?;
        text.replace_range(offset..offset + edit.before.len(), &edit.after);
        ensure!(text.len() <= max_file_bytes, "修改后的文件超过大小上限");
    }
    let scratch = tempfile::tempdir()?;
    fs::create_dir(scratch.path().join("a"))?;
    fs::create_dir(scratch.path().join("b"))?;
    for (name, (original, changed)) in files {
        for (side, text) in [("a", original), ("b", Some(changed.as_str()))] {
            let Some(text) = text else { continue };
            let path = scratch.path().join(side).join(name);
            fs::create_dir_all(path.parent().context("缺少代码目录")?)?;
            fs::write(path, text)?;
        }
    }
    let output = git(scratch.path())
        .args([
            "diff",
            "--no-index",
            "--no-prefix",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--",
            "a",
            "b",
        ])
        .output()
        .context("无法运行 Git，请确认已安装 Git")?;
    ensure!(
        output.status.code() == Some(1) && !output.stdout.is_empty(),
        "Git 未生成有效改动：{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}

pub(crate) fn validate(pack: &Pack, name: &str, patch: &str) -> Result<Vec<String>> {
    let (_, _, max_patch_bytes) = patch_limits();
    ensure!(
        pack.is_git()
            && name.ends_with(".patch")
            && patch.len() <= max_patch_bytes
            && !patch.contains('\0'),
        "请为已授权的代码快照提交 .patch 文本补丁"
    );
    // ponytail: check only the frozen files in a temporary directory.
    // Repository-wide tests need an isolated execution environment.
    let scratch = tempfile::tempdir()?;
    let snapshot = scratch.path().join("snapshot");
    fs::create_dir(&snapshot)?;
    let candidate = scratch.path().join("candidate.patch");
    fs::write(&candidate, patch)?;
    let report = |flag| {
        read(
            git(&snapshot)
                .env("LC_ALL", "C")
                .env("GIT_CEILING_DIRECTORIES", scratch.path())
                .args(["apply", flag, "-z", "--"])
                .arg(&candidate),
        )
    };
    let changed = report("--numstat")?;
    ensure!(!changed.is_empty(), "补丁没有可核对的文件改动");
    let mut paths = BTreeSet::new();
    for entry in changed
        .strip_suffix(b"\0")
        .context("无法读取补丁文件列表")?
        .split(|&byte| byte == 0)
    {
        let (counts, name) = std::str::from_utf8(entry)?
            .rsplit_once('\t')
            .context("只支持修改已选文本文件")?;
        ensure!(
            counts.split_once('\t').is_some_and(|(add, remove)| {
                add.parse::<usize>().is_ok() && remove.parse::<usize>().is_ok()
            }) && valid_path(name)
                && (pack.files.iter().any(|file| file.name == name)
                    || pack.new_files.iter().any(|file| file == name)),
            "补丁只能修改已选文本文件或创建已授权路径：{name}"
        );
        ensure!(
            paths.insert(name.to_owned()),
            "同一路径出现多份补丁：{name}"
        );
    }
    let mut created = BTreeSet::new();
    let summary = report("--summary")?;
    for line in std::str::from_utf8(&summary)?.lines() {
        let path = line
            .strip_prefix(" create mode 100644 ")
            .context("补丁只支持修改正文或新建普通文本文件")?;
        ensure!(
            pack.new_files.iter().any(|file| file == path)
                && paths.contains(path)
                && created.insert(path),
            "补丁使用了未获新建授权的路径：{path}"
        );
    }
    ensure!(
        paths
            .iter()
            .filter(|path| pack.new_files.contains(*path))
            .all(|path| created.contains(path.as_str())),
        "获新建授权的路径须由补丁创建"
    );
    for file in &pack.files {
        ensure!(valid_path(&file.name), "代码快照路径无效");
        let path = snapshot.join(&file.name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, &file.text)?;
    }
    report("--check")?;
    Ok(paths.into_iter().collect())
}
