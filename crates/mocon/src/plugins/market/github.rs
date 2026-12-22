use super::{
    GithubSource, SKILL_ARCHIVE_LIMIT, SkillPackage, SkillPreview, download, preview_skill,
};
use anyhow::{Context, Result, ensure};
use reqwest::{Client, Url, redirect::Policy};
use std::time::Duration;

mod folder;
#[cfg(feature = "desktop")]
pub(crate) use folder::GithubCatalog;
#[cfg(feature = "desktop")]
pub(crate) mod sources;

pub(crate) struct GithubSkill(Location);

enum Location {
    File { raw: Url, archive: bool },
    Folder(folder::Folder),
}

impl GithubSkill {
    pub(crate) fn parse(link: &str) -> Result<Self> {
        let link = link.trim();
        ensure!(
            link.len() <= 2048 && !link.contains('\\'),
            "GitHub 链接无效"
        );
        let url = Url::parse(link).context("请输入 GitHub 的文件或技能目录链接")?;
        let host = url.host_str().context("GitHub 链接缺少主机")?;
        ensure!(
            url.scheme() == "https"
                && matches!(host, "github.com" | "raw.githubusercontent.com")
                && url.port().is_none()
                && url.username().is_empty()
                && url.password().is_none(),
            "请输入不含凭据的 GitHub HTTPS 链接"
        );
        let mut path = url.path_segments().context("GitHub 链接缺少路径")?;
        let owner = path
            .next()
            .filter(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == b'-')
            })
            .context("GitHub 仓库所有者无效")?;
        let repo = path
            .next()
            .filter(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'-' | b'_' | b'.'))
            })
            .context("GitHub 仓库名无效")?;
        let kind = if host == "github.com" {
            path.next()
        } else {
            Some("blob")
        };
        let mut rest: Vec<_> = path.collect();
        if kind.is_none_or(str::is_empty) && rest.is_empty() {
            return Ok(Self(Location::Folder(folder::Folder {
                repo: format!("{owner}/{repo}"),
                revision: "HEAD".into(),
                directory: String::new(),
                pinned: None,
            })));
        }
        if kind == Some("tree") {
            if rest.last() == Some(&"") {
                rest.pop();
            }
            let (revision, directory) = rest.split_first().context("GitHub 目录链接缺少版本")?;
            ensure!(
                !rest.iter().any(|part| part.is_empty()),
                "GitHub 目录路径无效"
            );
            return Ok(Self(Location::Folder(folder::Folder {
                repo: format!("{owner}/{repo}"),
                revision: (*revision).into(),
                directory: directory.join("/"),
                pinned: None,
            })));
        }
        ensure!(kind == Some("blob"), "请选择 GitHub 技能文件或目录");
        ensure!(
            rest.len() >= 2 && rest.iter().all(|part| !part.is_empty()),
            "GitHub 链接缺少版本或文件路径"
        );
        let file = *rest.last().expect("checked file path");
        let archive = file
            .rsplit_once('.')
            .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("zip"));
        ensure!(
            file == "SKILL.md" || archive,
            "请选择 SKILL.md 或 Mocon Skill ZIP"
        );
        let raw = Url::parse(&format!(
            "https://raw.githubusercontent.com/{owner}/{repo}/{}",
            rest.join("/")
        ))?;
        Ok(Self(Location::File { raw, archive }))
    }

    pub(crate) fn preview_blocking(self) -> Result<SkillPreview> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(self.preview())
    }

    pub(crate) async fn preview(self) -> Result<SkillPreview> {
        let client = github_client()?;
        match self.0 {
            Location::File { raw, archive } => {
                let limit = if archive {
                    SKILL_ARCHIVE_LIMIT
                } else {
                    crate::plugins::SKILL_LIMIT
                };
                let bytes = download::read(&client, raw.clone(), limit as usize)
                    .await
                    .context("无法读取 GitHub 技能文件")?;
                preview_file(raw, archive, bytes)
            }
            Location::Folder(folder) => {
                tokio::time::timeout(Duration::from_secs(30), folder.preview(&client))
                    .await
                    .context("读取 GitHub 技能目录超时")?
            }
        }
    }

    #[cfg(feature = "desktop")]
    async fn catalog_at(self, client: &Client, api: &str) -> Result<GithubCatalog> {
        let Location::Folder(folder) = self.0 else {
            anyhow::bail!("请填写公开 GitHub 仓库或目录链接")
        };
        folder.catalog_at(client, api).await
    }
}

fn github_client() -> Result<Client> {
    Ok(Client::builder()
        .user_agent("Mocon")
        .timeout(Duration::from_secs(12))
        .redirect(Policy::none())
        .build()?)
}

fn preview_file(raw: Url, archive: bool, bytes: Vec<u8>) -> Result<SkillPreview> {
    let (id, package) = if archive {
        SkillPackage::zipped(bytes)?
    } else {
        let id = crate::plugins::parse_skill(&bytes)?.title;
        (
            id,
            SkillPackage {
                document: bytes,
                references: None,
                archive: None,
                operations: Vec::new(),
            },
        )
    };
    preview_skill(
        id,
        package,
        Some(GithubSource {
            source: raw.into(),
            update_source: None,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn github_skill_urls_load_the_same_validated_preview_as_local_packages() -> Result<()> {
        let raw = "https://raw.githubusercontent.com/example/skills/main/pkg.zip";
        let link =
            GithubSkill::parse("https://github.com/example/skills/blob/main/pkg.zip?plain=1#L2")?;
        let Location::File {
            raw: url,
            archive: true,
        } = link.0
        else {
            anyhow::bail!("链接应指向 ZIP")
        };
        assert_eq!(url.as_str(), raw);
        assert!(
            matches!(GithubSkill::parse(raw)?.0, Location::File { raw, archive: true } if raw == url)
        );
        assert!(matches!(
            GithubSkill::parse("https://github.com/example/skills/tree/main/packs/note/")?.0,
            Location::Folder(folder) if folder.revision == "main" && folder.directory == "packs/note"
        ));
        assert!(matches!(
            GithubSkill::parse("https://github.com/example/skills/")?.0,
            Location::Folder(folder) if folder.revision == "HEAD" && folder.directory.is_empty()
        ));
        for invalid in [
            "http://raw.githubusercontent.com/example/skills/main/SKILL.md",
            "https://github.com.evil.example/example/skills/blob/main/SKILL.md",
            "https://someone@github.com/example/skills/blob/main/SKILL.md",
            "https://github.com/example/skills/tree/",
            "https://github.com/example/skills/blob/main/setup.sh",
        ] {
            assert!(GithubSkill::parse(invalid).is_err(), "{invalid}");
        }
        let entry = b"---\nname: note\ndescription: Organize notes\n---\nRead the reference.";
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in [
            ("note/SKILL.md", entry.as_slice()),
            ("note/references/outline.md", b"Outline".as_slice()),
        ] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())?;
            zip.write_all(bytes)?;
        }
        let bytes = zip.finish()?.into_inner();
        let preview = preview_file(url, true, bytes.clone())?;
        assert_eq!(
            preview.github.as_ref().map(|source| source.source.as_str()),
            Some(raw)
        );
        assert_eq!(serde_json::to_value(&preview)?["source"], raw);
        assert_eq!(preview.id, "note");
        assert_eq!(preview.references, ["references/outline.md"]);
        let data = tempfile::tempdir()?;
        let file = data.path().join("local.zip");
        std::fs::write(&file, bytes)?;
        assert_eq!(super::super::inspect_skill(&file)?.sha256, preview.sha256);
        std::fs::create_dir(data.path().join("plugins"))?;
        preview.apply(data.path(), false)?;
        assert_eq!(
            crate::plugins::load(&data.path().join("plugins")).workflows[0].id,
            "note"
        );
        let Location::File {
            raw,
            archive: false,
        } = GithubSkill::parse("https://github.com/example/skills/blob/main/SKILL.md")?.0
        else {
            anyhow::bail!("链接应指向 SKILL.md")
        };
        assert_eq!(preview_file(raw, false, entry.to_vec())?.id, "note");
        Ok(())
    }
}
