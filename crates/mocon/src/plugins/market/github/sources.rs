use super::{GithubCatalog, GithubSkill, Location, github_client};
use anyhow::{Context, Result, ensure};
use futures_util::{StreamExt, stream};
use reqwest::Client;
use std::{collections::BTreeSet, fs, io::ErrorKind, path::Path};

const SOURCE_FILE: &str = "github-skill-sources.json";

pub(crate) fn url(link: &str) -> Result<String> {
    let GithubSkill(Location::Folder(mut folder)) = GithubSkill::parse(link)? else {
        anyhow::bail!("请填写公开 GitHub 仓库或目录链接")
    };
    folder.repo.make_ascii_lowercase();
    Ok(
        if folder.revision == "HEAD" && folder.directory.is_empty() {
            format!("https://github.com/{}", folder.repo)
        } else {
            folder.link(&folder.revision)
        },
    )
}

pub(crate) fn load(root: &Path) -> Result<BTreeSet<String>> {
    let path = root.join(SOURCE_FILE);
    match path.symlink_metadata() {
        Ok(metadata) => ensure!(metadata.is_file(), "技能来源清单须为普通文件"),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(error) => return Err(error.into()),
    }
    let contents = fs::read(path)?;
    let links: Vec<String> = serde_json::from_slice(&contents).context("技能来源清单格式无效")?;
    links.into_iter().map(|link| url(&link)).collect()
}

pub(crate) fn change(root: &Path, link: &str, save: bool) -> Result<BTreeSet<String>> {
    let link = url(link)?;
    let mut links = load(root)?;
    let changed = if save {
        links.insert(link)
    } else {
        links.remove(&link)
    };
    if changed {
        crate::store::atomic_write(&root.join(SOURCE_FILE), &serde_json::to_vec_pretty(&links)?)?;
    }
    Ok(links)
}

pub(crate) type Catalogs = Vec<(String, Result<GithubCatalog>)>;

pub(crate) async fn browse(links: Vec<String>) -> Result<Catalogs> {
    Ok(browse_at(links, &github_client()?, "https://api.github.com").await)
}

async fn browse_at(links: Vec<String>, client: &Client, api: &str) -> Catalogs {
    // ponytail: fetch on demand with bounded concurrency. Cache by repository and commit if users need offline search.
    stream::iter(links)
        .map(|link| async move {
            let result = async { GithubSkill::parse(&link)?.catalog_at(client, api).await }.await;
            (link, result)
        })
        .buffered(3)
        .collect()
        .await
}

#[cfg(test)]
#[tokio::test]
async fn saved_github_sources_keep_distinct_paths_and_survive_a_source_failure() -> Result<()> {
    use axum::{Json, Router, extract, http::StatusCode, routing::get};
    use serde_json::json;

    const FIRST_COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const SECOND_COMMIT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let root = tempfile::tempdir()?;
    let first = "https://github.com/one/skills";
    let second = "https://github.com/two/skills/tree/main/library";
    let bad = "https://github.com/offline/skills";
    change(root.path(), "https://github.com/One/Skills/", true)?;
    change(root.path(), first, true)?;
    change(root.path(), second, true)?;
    change(root.path(), bad, true)?;
    assert!(change(root.path(), "https://example.org/skills", true).is_err());
    let links = load(root.path())?;
    assert_eq!(
        links.iter().map(String::as_str).collect::<Vec<_>>(),
        [bad, first, second]
    );

    let server = Router::new()
        .route("/repos/one/skills/commits/HEAD", get(|| async { Json(json!({"sha": FIRST_COMMIT})) }))
        .route("/repos/two/skills/commits/main", get(|| async { Json(json!({"sha": SECOND_COMMIT})) }))
        .route("/repos/offline/skills/commits/HEAD", get(|| async { StatusCode::SERVICE_UNAVAILABLE }))
        .route("/repos/{owner}/skills/git/trees/{tree}", get(|extract::Path((owner, tree)): extract::Path<(String, String)>| async move {
            let expected = if owner == "one" { FIRST_COMMIT.into() } else { format!("{SECOND_COMMIT}:library") };
            assert_eq!(tree, expected);
            Json(json!({"truncated":false,"tree":[{"path":"notes/SKILL.md","type":"blob","mode":"100644"}]}))
        }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", listener.local_addr()?);
    let server = tokio::spawn(async move { axum::serve(listener, server).await });
    let client = Client::builder().no_proxy().build()?;
    let mut catalog = browse_at(links.into_iter().collect(), &client, &base)
        .await
        .into_iter();
    assert!(catalog.next().unwrap().1.is_err());
    for (source, commit, path) in [
        (first, FIRST_COMMIT, "notes"),
        (second, SECOND_COMMIT, "library/notes"),
    ] {
        let (actual, catalog) = catalog.next().unwrap();
        assert_eq!(actual, source);
        let GithubSkill(Location::Folder(selected)) = catalog?.select(0)? else {
            anyhow::bail!("来源结果缺少技能目录");
        };
        assert_eq!(selected.directory, path);
        assert_eq!(selected.pinned.as_deref(), Some(commit));
    }
    server.abort();
    change(root.path(), bad, false)?;
    assert_eq!(load(root.path())?.len(), 2);
    Ok(())
}
