use super::{
    embedding::{Semantic, SemanticConfig},
    plugin_file, valid_plugin_id,
};
use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeSet, path::Path, sync::Arc};

pub(crate) mod eval;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    workflows: Vec<String>,
    semantic: Option<SemanticConfig>,
    #[serde(default)]
    hybrid_recall: bool,
    #[serde(default)]
    review: bool,
}

pub(super) struct Settings {
    pub workflows: BTreeSet<String>,
    pub semantic: Option<Arc<Semantic>>,
    pub review: bool,
}

pub(super) fn load(path: &Path) -> Result<Settings> {
    let bytes = plugin_file(&path.join("memory.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(manifest.version == 1, "不支持的工作流记忆清单");
    ensure!(
        (1..=16).contains(&manifest.workflows.len())
            && manifest.workflows.iter().all(|id| valid_plugin_id(id)),
        "记忆插件须选择 1–16 个工作流"
    );
    let semantic = manifest
        .semantic
        .map(|config| Semantic::new(config, manifest.hybrid_recall))
        .transpose()?
        .map(Arc::new);
    ensure!(
        !manifest.hybrid_recall || semantic.is_some(),
        "hybrid_recall 需要 [semantic] 配置"
    );
    Ok(Settings {
        workflows: manifest.workflows.into_iter().collect(),
        semantic,
        review: manifest.review,
    })
}
