use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{ErrorKind, Read},
    path::Path,
};

pub const MANIFEST: &str = "provider-maintenance.toml";
const LIMIT: u64 = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    #[serde(default)]
    paused: BTreeSet<String>,
}

fn read(directory: &Path) -> Result<(String, BTreeSet<String>)> {
    let path = directory.join(MANIFEST);
    ensure!(
        path.symlink_metadata()?.is_file(),
        "供应商维护清单须为普通文件"
    );
    let mut text = String::new();
    File::open(path)?
        .take(LIMIT + 1)
        .read_to_string(&mut text)?;
    let paused = parse(&text)?;
    Ok((text, paused))
}

pub fn parse(text: &str) -> Result<BTreeSet<String>> {
    ensure!(text.len() as u64 <= LIMIT, "供应商维护清单超过 16 KiB");
    let manifest: Manifest = toml::from_str(text)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "provider-maintenance",
        "不支持的供应商维护清单"
    );
    ensure!(
        manifest
            .paused
            .iter()
            .all(|name| !name.trim().is_empty() && !name.chars().any(char::is_control)),
        "暂停列表须使用非空供应商名称"
    );
    Ok(manifest.paused)
}

pub fn validate_provider_maintenance_plugin(directory: &Path) -> Result<()> {
    read(directory).map(|_| ())
}

pub fn read_active(root: &Path) -> Result<Option<(String, BTreeSet<String>)>> {
    let directory = root.join("plugins/provider-maintenance");
    match directory.symlink_metadata() {
        Ok(info) => ensure!(info.is_dir(), "供应商维护插件目录须为普通目录"),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("无法读取供应商维护插件目录"),
    }
    match directory.join(".mocon-disabled").symlink_metadata() {
        Ok(_) => return Ok(None),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).context("无法检查供应商维护插件启用状态"),
    }
    read(&directory)
        .map(Some)
        .context("供应商维护插件清单无效")
}

pub(super) fn check_providers<T>(
    providers: &BTreeMap<String, T>,
    paused: &BTreeSet<String>,
) -> Result<()> {
    if let Some(name) = paused.iter().find(|name| !providers.contains_key(*name)) {
        anyhow::bail!("供应商维护插件引用了未配置的供应商「{name}」");
    }
    Ok(())
}
