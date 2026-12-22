use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Inbox {
    version: u8,
    kind: String,
    #[serde(skip)]
    pub id: String,
    pub directory: PathBuf,
    pub extensions: BTreeSet<String>,
    pub prompt: String,
    pub workflow: Option<String>,
    pub model: Option<String>,
    #[serde(default)]
    pub queue: bool,
}

impl Inbox {
    pub(crate) fn event_scope(&self) -> String {
        format!(
            "workflow-inbox:{:x}",
            Sha256::digest(self.directory.as_os_str().as_encoded_bytes())
        )
    }
}

pub(super) fn load(path: &Path) -> Result<Inbox> {
    let bytes = super::plugin_file(&path.join("workflow-inbox.toml"), 32 * 1024)?;
    let mut inbox: Inbox = toml::from_str(std::str::from_utf8(&bytes)?)?;
    inbox.id = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_owned();
    ensure!(
        inbox.version == 1 && inbox.kind == "workflow-inbox",
        "不支持的工作流收件箱清单"
    );
    ensure!(inbox.directory.is_absolute(), "收件目录须使用绝对路径");
    inbox.directory = inbox.directory.canonicalize().context("无法打开收件目录")?;
    ensure!(
        inbox.directory.is_dir() && inbox.directory.to_str().is_some(),
        "收件目录无效"
    );
    ensure!(
        (1..=16).contains(&inbox.extensions.len())
            && inbox.extensions.iter().all(|extension| {
                (1..=12).contains(&extension.len())
                    && extension
                        .bytes()
                        .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
            }),
        "收件箱须声明 1–16 个小写扩展名，无需加点"
    );
    ensure!(
        !inbox.prompt.trim().is_empty() && inbox.prompt.len() <= crate::run::MAX_PROMPT,
        "收件箱任务描述缺失或过长"
    );
    ensure!(
        inbox
            .workflow
            .as_ref()
            .is_none_or(|value| !value.trim().is_empty())
            && inbox
                .model
                .as_ref()
                .is_none_or(|value| !value.trim().is_empty()),
        "收件箱的工作流和模型别名须非空"
    );
    Ok(inbox)
}
