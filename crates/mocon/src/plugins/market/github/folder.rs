use super::{GithubSource, SkillPackage, SkillPreview, download, preview_skill};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{StreamExt, TryStreamExt, stream};
use reqwest::{Client, Url};
use serde::{Deserialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

const API_LIMIT: usize = 1024 * 1024;
const REFERENCE_BYTES: usize = 128 * 1024;
const REFERENCE_FILES: usize = 64;

pub(super) struct Folder {
    pub repo: String,
    pub revision: String,
    pub directory: String,
    pub pinned: Option<String>,
}

#[cfg(feature = "desktop")]
pub(crate) struct GithubCatalog {
    folder: Folder,
    pub(crate) commit: String,
    pub(crate) paths: Vec<String>,
}

#[cfg(feature = "desktop")]
impl GithubCatalog {
    pub(crate) fn select(&self, index: usize) -> Result<super::GithubSkill> {
        let path = self.paths.get(index).context("技能已离开浏览列表")?;
        let mut link = Url::parse(&self.folder.link(&self.folder.revision))?;
        if !path.is_empty() {
            link.path_segments_mut()
                .expect("GitHub repository URL")
                .extend(path.split('/'));
        }
        let super::GithubSkill(super::Location::Folder(mut selected)) =
            super::GithubSkill::parse(link.as_str())?
        else {
            bail!("技能目录链接无效");
        };
        selected.pinned = Some(self.commit.clone());
        Ok(super::GithubSkill(super::Location::Folder(selected)))
    }
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    #[serde(rename = "type")]
    kind: String,
    size: usize,
    sha: String,
    download_url: Option<String>,
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<TreeEntry>,
    truncated: bool,
}

#[derive(Deserialize)]
struct TreeEntry {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    mode: String,
    size: Option<usize>,
}

impl Folder {
    async fn resolve(&self, client: &Client, api: &str) -> Result<String> {
        if let Some(commit) = &self.pinned {
            return Ok(commit.clone());
        }
        let commit: Commit = read_json(client, format!("{api}/commits/{}", self.revision))
            .await
            .context("无法解析 GitHub 技能目录的提交")?;
        ensure!(git_id(&commit.sha), "GitHub 返回了无效的提交");
        Ok(commit.sha)
    }

    #[cfg(feature = "desktop")]
    pub(super) async fn catalog_at(self, client: &Client, api: &str) -> Result<GithubCatalog> {
        let api = format!("{api}/repos/{}", self.repo);
        let commit = self.resolve(client, &api).await?;
        let tree = if self.directory.is_empty() {
            commit.clone()
        } else {
            format!("{commit}:{}", self.directory)
        };
        let tree: Tree = read_json(client, format!("{api}/git/trees/{tree}?recursive=1"))
            .await
            .context("无法浏览 GitHub 技能目录，可选择更具体的子目录")?;
        ensure!(
            !tree.truncated,
            "GitHub 返回的目录不完整，请选择更具体的子目录"
        );
        // ponytail: browse the tree paths first. Read instructions and references only for the selected skill.
        let paths = tree
            .tree
            .into_iter()
            .filter_map(|file| {
                let (folder, name) = file.path.rsplit_once('/').unwrap_or(("", &file.path));
                (name == "SKILL.md"
                    && file.kind == "blob"
                    && matches!(file.mode.as_str(), "100644" | "100755")
                    && file
                        .path
                        .split('/')
                        .all(|part| !matches!(part, "" | "." | ".."))
                    && !folder.chars().any(|ch| ch.is_control() || ch == '\\'))
                .then(|| folder.to_owned())
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        Ok(GithubCatalog {
            folder: self,
            commit,
            paths,
        })
    }

    pub(super) async fn preview(self, client: &Client) -> Result<SkillPreview> {
        self.preview_at(
            client,
            "https://api.github.com",
            "https://raw.githubusercontent.com",
        )
        .await
    }

    async fn preview_at(self, client: &Client, api: &str, raw: &str) -> Result<SkillPreview> {
        let api = format!("{api}/repos/{}", self.repo);
        let commit = self.resolve(client, &api).await?;
        let listings = format!("{api}/contents/{}?ref={commit}", self.directory);
        let entries: Vec<Entry> = read_json(client, listings)
            .await
            .context("无法列出 GitHub 技能目录")?;
        ensure!(entries.len() < 1000, "GitHub 技能目录超过可读取条目数");
        let skill = entries
            .iter()
            .find(|item| {
                item.name == "SKILL.md" && item.kind == "file" && item.download_url.is_some()
            })
            .context("GitHub 目录中找不到普通的 SKILL.md 文件")?;
        ensure!(
            skill.size as u64 <= crate::plugins::SKILL_LIMIT,
            "SKILL.md 超过读取预算"
        );
        let base = format!("{raw}/{}/{commit}", self.repo);
        let folder = if self.directory.is_empty() {
            Url::parse(&format!("{base}/"))?
        } else {
            Url::parse(&format!("{base}/{}/", self.directory))?
        };
        let (_, document) = read_file(client, &folder, "SKILL.md".into(), skill.size).await?;
        let id = crate::plugins::parse_skill(&document)?.title;

        let mut files = BTreeMap::new();
        for entry in entries {
            if entry.kind == "file"
                && entry.download_url.is_some()
                && entry.name != "SKILL.md"
                && text_reference(&entry.name)
            {
                ensure!(!entry.name.contains('/'), "GitHub 返回了无效的技能文件名");
                add_reference(&mut files, entry.name, entry.size)?;
            } else if matches!(entry.name.as_str(), "references" | "reference") {
                ensure!(
                    entry.kind == "dir" && git_id(&entry.sha),
                    "GitHub 技能资料需要使用普通目录"
                );
                let tree: Tree =
                    read_json(client, format!("{api}/git/trees/{}?recursive=1", entry.sha))
                        .await
                        .context("无法列出 GitHub 技能参考资料")?;
                ensure!(!tree.truncated, "GitHub 返回的技能参考目录不完整");
                for file in tree.tree {
                    if file.kind == "blob" && text_reference(&file.path) {
                        ensure!(
                            matches!(file.mode.as_str(), "100644" | "100755"),
                            "GitHub 技能参考资料需要使用普通文件"
                        );
                        add_reference(
                            &mut files,
                            format!("{}/{}", entry.name, file.path),
                            file.size.context("GitHub 技能参考资料缺少文件大小")?,
                        )?;
                    }
                }
            }
        }
        let mut remaining = REFERENCE_BYTES;
        for size in files.values() {
            remaining = remaining
                .checked_sub(*size)
                .context("GitHub 技能参考资料超过 128 KiB")?;
        }
        // ponytail: fetch just the bounded text files at the same immutable commit.
        let files: Vec<_> = stream::iter(files)
            .map(|(name, size)| read_file(client, &folder, name, size))
            .buffered(4)
            .try_collect()
            .await?;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(0o644);
        for (name, bytes) in std::iter::once(("SKILL.md".into(), document)).chain(files) {
            zip.start_file(format!("{id}/{name}"), options)?;
            zip.write_all(&bytes)?;
        }
        let source = self.link(&commit);
        let update_source = self.revision.ne(&commit).then(|| self.link(&self.revision));
        let (id, package) = SkillPackage::zipped(zip.finish()?.into_inner())?;
        preview_skill(
            id,
            package,
            Some(GithubSource {
                source,
                update_source,
            }),
        )
    }

    pub(super) fn link(&self, revision: &str) -> String {
        if self.directory.is_empty() {
            format!("https://github.com/{}/tree/{revision}", self.repo)
        } else {
            format!(
                "https://github.com/{}/tree/{revision}/{}",
                self.repo, self.directory
            )
        }
    }
}

async fn read_json<T: DeserializeOwned>(client: &Client, url: String) -> Result<T> {
    let response = client.get(Url::parse(&url)?).send().await?;
    let headers = response.headers();
    if matches!(response.status().as_u16(), 403 | 429)
        && headers
            .get("x-ratelimit-remaining")
            .is_some_and(|value| value.as_bytes() == b"0")
    {
        let reset = headers
            .get("x-ratelimit-reset")
            .and_then(|value| value.to_str().ok()?.parse().ok())
            .and_then(|seconds| jiff::Timestamp::from_second(seconds).ok());
        if let Some(reset) = reset {
            bail!("GitHub API 请求配额已用完，重置时间为 {reset}");
        }
        bail!("GitHub API 请求配额已用完，请在配额重置后重试");
    }
    let bytes = download::read_response(response, API_LIMIT).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

async fn read_file(
    client: &Client,
    base: &Url,
    name: String,
    size: usize,
) -> Result<(String, Vec<u8>)> {
    let mut url = base.clone();
    url.path_segments_mut()
        .expect("GitHub file URL")
        .pop_if_empty()
        .extend(name.split('/'));
    let data = download::read(client, url, size)
        .await
        .with_context(|| format!("无法读取 GitHub 文件「{name}」"))?;
    ensure!(
        data.len() == size,
        "GitHub 文件「{name}」的大小与提交记录不符"
    );
    let text = std::str::from_utf8(&data)
        .with_context(|| format!("GitHub 文件「{name}」需要使用 UTF-8"))?;
    ensure!(!text.contains('\0'), "GitHub 文件「{name}」需要是文本");
    Ok((name, data))
}

fn text_reference(name: &str) -> bool {
    matches!(
        name.rsplit_once('.').map(|(_, extension)| extension),
        Some("md" | "txt")
    )
}

fn add_reference(files: &mut BTreeMap<String, usize>, name: String, size: usize) -> Result<()> {
    ensure!(
        name == "LICENSE.txt"
            || files.len() - usize::from(files.contains_key("LICENSE.txt")) < REFERENCE_FILES,
        "GitHub 技能参考资料超过 64 份"
    );
    ensure!(
        name.len() <= 200
            && name.split('/').all(|part| !matches!(part, "" | "." | ".."))
            && !name.chars().any(|ch| ch.is_control()
                || matches!(ch, '<' | '>' | ':' | '"' | '\\' | '|' | '?' | '*')),
        "GitHub 技能参考资料路径无效"
    );
    ensure!(
        files.insert(name, size).is_none(),
        "GitHub 技能参考资料路径有重复"
    );
    Ok(())
}

fn git_id(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::market::{
        active_skill_directory, inspect_skill, read_github_source, rollback_skill,
    };
    use axum::{
        Json, Router,
        http::{StatusCode, Uri},
        routing::get,
    };
    use serde_json::json;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    #[tokio::test]
    async fn github_folder_previews_only_text_from_one_commit() -> Result<()> {
        const COMMIT: &str = "0123456789012345678901234567890123456789";
        const NEXT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
        const TREE: &str = "9876543210987654321098765432109876543210";
        const ENTRY: &str = "---\nname: note\ndescription: Organize notes\n---\nRead the outline.";
        let changed = Arc::new(AtomicBool::new(false));
        let head = changed.clone();
        let app = Router::new()
            .route("/repos/org/skills/commits/main", get(move || {
                let sha = if head.load(Ordering::Relaxed) { NEXT } else { COMMIT };
                async move { Json(json!({"sha":sha})) }
            }))
            .route("/repos/org/skills/commits/limited", get(|| async {
                (
                    StatusCode::FORBIDDEN,
                    [("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "1800000000")],
                    "rate limit",
                )
            }))
            .route("/repos/org/skills/contents/notes", get(|uri: Uri| async move {
                assert!(matches!(
                    uri.query().and_then(|query| query.strip_prefix("ref=")),
                    Some(COMMIT | NEXT)
                ));
                Json(json!([
                    {"name":"SKILL.md","type":"file","size":ENTRY.len(),"sha":COMMIT,"download_url":"unused"},
                    {"name":"guide.md","type":"file","size":5,"sha":COMMIT,"download_url":"unused"},
                    {"name":"reference","type":"dir","size":0,"sha":TREE},
                    {"name":"scripts","type":"dir","size":0,"sha":TREE}
                ]))
            }))
            .route(&format!("/repos/org/skills/git/trees/{TREE}"), get(|uri: Uri| async move {
                assert_eq!(uri.query(), Some("recursive=1"));
                Json(json!({"truncated":false,"tree":[
                    {"path":"section/outline.txt","type":"blob","mode":"100644","size":7},
                    {"path":"sample.py","type":"blob","mode":"100755","size":6}
                ]}))
            }))
            .route(&format!("/repos/org/skills/git/trees/{COMMIT}"), get(|uri: Uri| async move {
                assert_eq!(uri.query(), Some("recursive=1"));
                Json(json!({"truncated":false,"tree":[
                    {"path":"packs/说明 文档/SKILL.md","type":"blob","mode":"100644","size":ENTRY.len()},
                    {"path":"notes/SKILL.md","type":"blob","mode":"100644","size":ENTRY.len()},
                    {"path":"alias/SKILL.md","type":"blob","mode":"120000","size":12},
                    {"path":"bad/../SKILL.md","type":"blob","mode":"100644","size":ENTRY.len()},
                    {"path":"notes/setup.sh","type":"blob","mode":"100755","size":6}
                ]}))
            }))
            .route(&format!("/org/skills/{COMMIT}/notes/SKILL.md"), get(|| async { ENTRY }))
            .route(&format!("/org/skills/{COMMIT}/notes/guide.md"), get(|| async { "Guide" }))
        .route(&format!("/org/skills/{COMMIT}/notes/reference/section/outline.txt"), get(|| async { "Outline" }))
        .route(&format!("/org/skills/{NEXT}/notes/SKILL.md"), get(|| async { ENTRY }))
        .route(&format!("/org/skills/{NEXT}/notes/guide.md"), get(|| async { "Notes" }))
        .route(&format!("/org/skills/{NEXT}/notes/reference/section/outline.txt"), get(|| async { "Outline" }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}", listener.local_addr()?);
        let server = tokio::spawn(async move { axum::serve(listener, app).await });
        let client = Client::builder().no_proxy().build()?;
        let preview = || {
            Folder {
                repo: "org/skills".into(),
                revision: "main".into(),
                directory: "notes".into(),
                pinned: None,
            }
            .preview_at(&client, &base, &base)
        };
        let first = preview().await?;
        let second = preview().await?;
        #[cfg(feature = "desktop")]
        let catalog = Folder {
            repo: "org/skills".into(),
            revision: "main".into(),
            directory: String::new(),
            pinned: None,
        }
        .catalog_at(&client, &base)
        .await?;
        let error = Folder {
            repo: "org/skills".into(),
            revision: "limited".into(),
            directory: "notes".into(),
            pinned: None,
        }
        .preview_at(&client, &base, &base)
        .await
        .err()
        .context("耗尽配额时仍返回了预览")?;
        assert!(format!("{error:#}").contains("2027-01-15T08:00:00Z"));
        changed.store(true, Ordering::Relaxed);
        let next = preview().await?;
        #[cfg(feature = "desktop")]
        {
            use super::super::{GithubSkill, Location};
            assert_eq!(catalog.paths, ["notes", "packs/说明 文档"]);
            let GithubSkill(Location::Folder(encoded)) = catalog.select(1)? else {
                anyhow::bail!("目录选择应生成技能目录链接");
            };
            assert_eq!(
                encoded.directory,
                "packs/%E8%AF%B4%E6%98%8E%20%E6%96%87%E6%A1%A3"
            );
            let GithubSkill(Location::Folder(selected)) = catalog.select(0)? else {
                anyhow::bail!("目录选择应生成技能目录链接");
            };
            let from_catalog = selected.preview_at(&client, &base, &base).await?;
            assert_eq!(from_catalog.sha256, first.sha256);
            assert_eq!(
                from_catalog.github.unwrap().update_source.as_deref(),
                Some("https://github.com/org/skills/tree/main/notes")
            );
        }
        server.abort();
        assert_eq!(first.sha256, second.sha256);
        assert_ne!(first.sha256, next.sha256);
        assert_eq!(
            first.github.as_ref().map(|source| source.source.as_str()),
            Some(format!("https://github.com/org/skills/tree/{COMMIT}/notes").as_str())
        );
        assert_eq!(
            first
                .github
                .as_ref()
                .and_then(|source| source.update_source.as_deref()),
            Some("https://github.com/org/skills/tree/main/notes")
        );
        assert_eq!(
            first.references,
            ["guide.md", "reference/section/outline.txt"]
        );
        assert!(add_reference(&mut BTreeMap::new(), "reference/../outside.md".into(), 2).is_err());
        let root = tempfile::tempdir()?;
        std::fs::create_dir(root.path().join("plugins"))?;
        first.apply(root.path(), false)?;
        let installed = crate::plugins::load(&root.path().join("plugins"));
        let files = &installed.workflows[0].context_pack.as_ref().unwrap().files;
        assert_eq!(files[1].text, "Outline");

        let directory = root.path().join("plugins/note");
        let source = |digest: &str| {
            read_github_source(&active_skill_directory(&directory).unwrap(), digest).unwrap()
        };
        assert_eq!(
            source(&first.sha256).source,
            first.github.as_ref().unwrap().source
        );
        next.apply(root.path(), true)?;
        assert_eq!(
            source(&next.sha256).source,
            next.github.as_ref().unwrap().source
        );
        assert_eq!(
            source(&next.sha256).update_source.as_deref(),
            Some("https://github.com/org/skills/tree/main/notes")
        );
        rollback_skill(root.path(), "note")?;
        assert_eq!(
            source(&first.sha256).source,
            first.github.as_ref().unwrap().source
        );
        let installed = root.path().join("local");
        std::fs::create_dir(&installed)?;
        std::fs::write(
            installed.join("SKILL.md"),
            format!("{ENTRY}\nA local revision."),
        )?;
        let local = inspect_skill(&installed.join("SKILL.md"))?;
        assert!(local.github.is_none());
        local.apply(root.path(), true)?;
        assert!(read_github_source(&active_skill_directory(&directory)?, &local.sha256).is_none());
        Ok(())
    }
}
