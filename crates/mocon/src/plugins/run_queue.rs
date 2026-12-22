use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::Path;

pub(crate) const MAX_PENDING: usize = 64;
const MANIFEST: &str = "run-queue.toml";
const LIMIT: u64 = 1024;

#[derive(Clone)]
pub(crate) struct Plugin {
    #[cfg(feature = "desktop")]
    pub(crate) directory: std::path::PathBuf,
    pub(crate) max_pending: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    max_pending: usize,
}

fn parse(bytes: &[u8]) -> Result<usize> {
    let manifest: Manifest = toml::from_str(std::str::from_utf8(bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "run-queue",
        "不支持的任务排队清单"
    );
    ensure!(
        (1..=MAX_PENDING).contains(&manifest.max_pending),
        "最多等待任务数须为 1–64"
    );
    Ok(manifest.max_pending)
}

pub(super) fn load(path: &Path) -> Result<Plugin> {
    Ok(Plugin {
        #[cfg(feature = "desktop")]
        directory: path.to_owned(),
        max_pending: parse(&super::plugin_file(&path.join(MANIFEST), LIMIT)?)?,
    })
}

#[cfg(feature = "desktop")]
impl Plugin {
    pub(crate) fn save(&mut self, limit: usize) -> Result<()> {
        ensure!(
            super::context_pack::plain_directory(&self.directory.symlink_metadata()?)
                && !super::plugin_disabled(&self.directory)?
                && super::service_manifest(&self.directory)
                    .is_some_and(|(name, _)| name == MANIFEST),
            "任务排队插件已变更，请先重新加载插件"
        );
        let path = self.directory.join(MANIFEST);
        let original = super::plugin_file(&path, LIMIT)?;
        ensure!(
            parse(&original)? == self.max_pending,
            "清单已修改，请先重新加载插件"
        );
        let mut updated = std::str::from_utf8(&original)?.parse::<toml_edit::DocumentMut>()?;
        let mut value = toml_edit::Value::from(i64::try_from(limit)?);
        if let Some(current) = updated
            .get("max_pending")
            .and_then(toml_edit::Item::as_value)
        {
            *value.decor_mut() = current.decor().clone();
        }
        updated["max_pending"] = toml_edit::Item::Value(value);
        let updated = updated.to_string();
        ensure!(updated.len() as u64 <= LIMIT, "插件文件超过大小上限");
        parse(updated.as_bytes())?;
        // ponytail: Mocon holds its execution lock. Recheck edits from outside Mocon before publishing.
        ensure!(
            super::plugin_file(&path, LIMIT)? == original,
            "清单已修改，请先重新加载插件"
        );
        crate::store::atomic_write(&path, updated.as_bytes())?;
        self.max_pending = limit;
        Ok(())
    }
}
