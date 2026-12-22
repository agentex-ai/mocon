use super::{code_patch, plugin_file, valid_plugin_id};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

// ponytail: save bounded project files in the checkpoint. Move them to shared
// blobs if copies of frequently reused packs account for substantial history growth.
const MAX_BYTES: u64 = 128 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    title: String,
    revision: String,
    workflows: Vec<String>,
    files: Vec<String>,
    #[serde(default)]
    new_files: Vec<String>,
    repository: Option<PathBuf>,
    verify: Option<super::code_verification::Settings>,
}

#[cfg(test)]
#[test]
fn context_pack_rejects_paths_outside_its_directory() -> Result<()> {
    use std::fs;

    let root = tempfile::tempdir()?;
    let pack = root.path().join("project");
    fs::create_dir(&pack)?;
    fs::write(root.path().join("private.md"), "outer")?;
    fs::write(pack.join("policy.md"), "inner")?;
    let write_manifest = |file: &str| {
        fs::write(
            pack.join("context-pack.toml"),
            format!(
                "version = 1\ntitle = 'Example'\nrevision = 'r1'\nworkflows = ['draft']\nfiles = ['{file}']"
            ),
        )
    };
    for file in ["../private.md", "..\\private.md", "policy.md:stream"] {
        write_manifest(file)?;
        assert!(Pack::load(&pack).is_err(), "{file}");
    }
    write_manifest("policy.md")?;
    assert_eq!(Pack::load(&pack)?.0.files[0].text, "inner");
    Ok(())
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct Pack {
    pub id: String,
    pub title: String,
    pub revision: String,
    pub files: Vec<File>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub new_files: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    skill: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    git: bool,
}

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) struct File {
    pub name: String,
    pub sha256: String,
    pub text: String,
}

impl Pack {
    pub(super) fn load(path: &Path) -> Result<(Self, Vec<String>)> {
        let id = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|id| valid_plugin_id(id))
            .context("无效的项目资料包标识")?;
        let raw = plugin_file(&path.join("context-pack.toml"), 4096)?;
        let manifest: Manifest = toml::from_str(std::str::from_utf8(&raw)?)?;
        let title = manifest.title.trim();
        let revision = manifest.revision.trim();
        let repo = manifest.repository.as_ref().map(|repo| path.join(repo));
        ensure!(manifest.version == 1, "不支持的项目资料包清单版本");
        ensure!(
            (1..=48).contains(&title.chars().count())
                && !title.chars().any(char::is_control)
                && (1..=if repo.is_some() { 64 } else { 48 }).contains(&revision.chars().count())
                && !revision.chars().any(char::is_control),
            "项目资料标题和版本须为 1–48 个字符"
        );
        if let Some(repo) = &repo {
            code_patch::require_commit(repo, revision)?;
        }
        ensure!(
            (1..=16).contains(&manifest.workflows.len())
                && manifest.workflows.iter().all(|id| valid_plugin_id(id))
                && manifest.workflows.iter().collect::<BTreeSet<_>>().len()
                    == manifest.workflows.len(),
            "项目资料包须绑定 1–16 个不同的工作流"
        );
        if let Some(repo) = &repo {
            ensure!(
                manifest.files.len() <= 3
                    && manifest.new_files.len() <= 3
                    && !(manifest.files.is_empty() && manifest.new_files.is_empty()),
                "Git 资料包须授权至少一个路径，已有文件和新建文件各最多 3 个"
            );
            let mut files = BTreeSet::new();
            let mut directories = BTreeMap::new();
            let paths = manifest.files.iter().chain(&manifest.new_files);
            for name in paths.clone() {
                ensure!(code_patch::valid_path(name), "代码文件路径无效：{name}");
                ensure!(
                    files.insert(name.to_ascii_lowercase()),
                    "代码路径重复：{name}"
                );
            }
            for name in paths {
                for (end, _) in name.match_indices('/') {
                    let directory = &name[..end];
                    let key = directory.to_ascii_lowercase();
                    ensure!(
                        !files.contains(&key)
                            && *directories.entry(key).or_insert(directory) == directory,
                        "代码目录与其他授权路径冲突：{directory}"
                    );
                }
            }
            for name in &manifest.new_files {
                code_patch::require_new_path(repo, revision, name)?;
            }
        } else {
            ensure!(
                (1..=3).contains(&manifest.files.len()) && manifest.new_files.is_empty(),
                "文本资料包须包含 1–3 份正文，新文件授权需要 Git 提交"
            );
        }
        let mut files = Vec::new();
        let mut remaining = MAX_BYTES;
        let mut names = BTreeSet::new();
        for name in manifest.files {
            ensure!(names.insert(name.to_lowercase()), "资料文件名重复：{name}");
            let bytes = if let Some(repo) = &repo {
                code_patch::snapshot(repo, revision, &name, remaining)
            } else {
                ensure!(
                    name == name.trim()
                        && name.chars().count() <= 96
                        && !name.chars().any(|ch| ch.is_control()
                            || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
                        && matches!(
                            Path::new(&name).extension().and_then(|ext| ext.to_str()),
                            Some("md" | "txt")
                        ),
                    "资料须为同目录 Markdown 或文本文件"
                );
                plugin_file(&path.join(&name), remaining)
            }
            .with_context(|| format!("读取项目资料「{name}」失败"))?;
            ensure!(bytes.len() as u64 <= remaining, "资料包超过 128 KiB");
            remaining -= bytes.len() as u64;
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            let text = String::from_utf8(bytes).context("项目资料须使用 UTF-8")?;
            ensure!(
                !text.trim().is_empty() && !text.contains('\0'),
                "项目资料需要非空正文"
            );
            files.push(File { name, sha256, text });
        }
        Ok((
            Self {
                id: id.into(),
                title: title.into(),
                revision: revision.into(),
                files,
                new_files: manifest.new_files,
                skill: false,
                git: repo.is_some(),
            },
            manifest.workflows,
        ))
    }

    pub(super) fn skill_references(path: &Path, id: &str) -> Result<Option<Self>> {
        let directory = path.join("references");
        match directory.symlink_metadata() {
            Ok(metadata) => ensure!(plain_directory(&metadata), "技能 references 必须是普通目录"),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error).context("无法读取技能 references 目录"),
        }
        let root = directory.canonicalize()?;
        let mut directories = vec![directory];
        let mut candidates = Vec::new();
        let mut entries = 0;
        while let Some(directory) = directories.pop() {
            ensure!(
                directory.canonicalize()?.starts_with(&root),
                "技能参考目录越界"
            );
            for entry in directory.read_dir()? {
                entries += 1;
                ensure!(entries <= 256, "技能参考目录超过 256 个条目");
                let file = entry?.path();
                let metadata = file.symlink_metadata()?;
                if plain_directory(&metadata) {
                    directories.push(file);
                } else if matches!(
                    file.extension().and_then(|ext| ext.to_str()),
                    Some("md" | "txt")
                ) {
                    ensure!(
                        metadata.is_file() && !linked(&metadata),
                        "技能参考资料必须是普通文件"
                    );
                    let relative = file
                        .strip_prefix(path)?
                        .to_str()
                        .context("技能资料路径须为 UTF-8")?;
                    let name = relative.replace(std::path::MAIN_SEPARATOR, "/");
                    ensure!(
                        name.len() <= 200
                            && !name.chars().any(|ch| ch.is_control()
                                || matches!(ch, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*')),
                        "技能参考资料路径无效"
                    );
                    candidates.push((name, file));
                    ensure!(candidates.len() <= 64, "技能参考资料超过 64 份");
                }
            }
        }
        if candidates.is_empty() {
            return Ok(None);
        }
        candidates.sort_by(|left, right| left.0.cmp(&right.0));
        let mut texts = Vec::new();
        let mut names = BTreeSet::new();
        let mut remaining = MAX_BYTES;
        for (name, file) in candidates {
            ensure!(
                names.insert(name.to_lowercase()),
                "技能参考资料有同名文件：{name}"
            );
            ensure!(
                file.canonicalize()?.starts_with(&root),
                "技能参考资料路径越界"
            );
            let bytes = plugin_file(&file, remaining)
                .with_context(|| format!("读取技能资料「{name}」失败"))?;
            remaining -= bytes.len() as u64;
            let text = String::from_utf8(bytes).context("技能参考资料须使用 UTF-8")?;
            ensure!(!text.contains('\0'), "技能参考资料须为文本");
            texts.push((name, text));
        }
        Ok(Self::from_skill_texts(id, texts))
    }

    pub(super) fn from_skill_texts(id: &str, texts: Vec<(String, String)>) -> Option<Self> {
        if texts.is_empty() {
            return None;
        }
        let mut files = Vec::new();
        let mut revision = Sha256::new();
        for (name, text) in texts {
            let sha256 = format!("{:x}", Sha256::digest(text.as_bytes()));
            revision.update(name.as_bytes());
            revision.update([0]);
            revision.update(sha256.as_bytes());
            files.push(File { name, sha256, text });
        }
        Some(Self {
            id: id.into(),
            title: id.into(),
            revision: format!("{:x}", revision.finalize())[..12].into(),
            files,
            new_files: Vec::new(),
            skill: true,
            git: false,
        })
    }

    pub(crate) fn is_skill(&self) -> bool {
        self.skill
    }

    pub(crate) fn is_git(&self) -> bool {
        self.git
    }

    pub(crate) fn has_skill_references(&self) -> bool {
        self.skill
            || self
                .files
                .iter()
                .any(|file| file.name.starts_with("references/"))
    }

    pub(crate) fn metadata(&self) -> Value {
        let mut metadata = json!({"id": self.id, "title": self.title, "revision": self.revision,
            "files": self.files.iter().enumerate().map(|(index, file)| {
                json!({"index": index + 1, "name": file.name, "sha256": file.sha256})
            }).collect::<Vec<_>>()});
        if !self.new_files.is_empty() {
            metadata["new_files"] = json!(&self.new_files);
        }
        metadata
    }
}

pub(crate) fn verification(
    plugins: &Path,
    pack: &Pack,
    workflow: &str,
) -> Result<(PathBuf, super::code_verification::Settings)> {
    configured_verification(plugins, pack, workflow)?.context("项目未配置隔离测试命令")
}

pub(crate) fn configured_verification(
    plugins: &Path,
    pack: &Pack,
    workflow: &str,
) -> Result<Option<(PathBuf, super::code_verification::Settings)>> {
    let (repo, manifest) = configured_git(plugins, pack, workflow)?;
    Ok(manifest.verify.map(|settings| (repo, settings)))
}

pub(crate) fn writeback_repository(plugins: &Path, pack: &Pack, workflow: &str) -> Result<PathBuf> {
    Ok(configured_git(plugins, pack, workflow)?.0)
}

fn configured_git(plugins: &Path, pack: &Pack, workflow: &str) -> Result<(PathBuf, Manifest)> {
    ensure!(
        pack.is_git() && valid_plugin_id(&pack.id),
        "运行缺少代码快照"
    );
    let root = plugins.join(&pack.id);
    let raw = plugin_file(&root.join("context-pack.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&raw)?)?;
    ensure!(
        manifest.version == 1
            && manifest.workflows.iter().any(|id| id == workflow)
            && manifest.new_files == pack.new_files
            && manifest
                .files
                .iter()
                .eq(pack.files.iter().map(|file| &file.name)),
        "当前项目配置与运行保存的文件授权不一致"
    );
    let repo = root.join(manifest.repository.as_ref().context("项目仓库未配置")?);
    Ok((repo, manifest))
}

pub(super) fn plain_directory(metadata: &fs::Metadata) -> bool {
    metadata.is_dir() && !linked(metadata)
}

pub(super) fn plain_file(metadata: &fs::Metadata) -> bool {
    metadata.is_file() && !linked(metadata)
}

fn linked(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        return metadata.file_attributes() & 0x400 != 0;
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}
