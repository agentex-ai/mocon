use super::{context_pack, plugin_disabled, plugin_file};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    OrganizeFiles,
    WebAction,
    WindowAction,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
}

impl Kind {
    fn package(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::OrganizeFiles => ("organize-files", "organize-files.toml", "按扩展名整理文件"),
            Self::WebAction => ("web-action", "web-action.toml", "操作公开网页"),
            Self::WindowAction => ("window-action", "window-action.toml", "操作 Windows 窗口"),
        }
    }

    pub(super) fn for_manifest(manifest: &str) -> Option<Self> {
        match manifest {
            "organize-files.toml" => Some(Self::OrganizeFiles),
            "web-action.toml" => Some(Self::WebAction),
            "window-action.toml" => Some(Self::WindowAction),
            _ => None,
        }
    }

    pub(super) fn load(self, path: &Path) -> Result<()> {
        let (id, filename, title) = self.package();
        ensure!(
            path.file_name().is_some_and(|name| name == id),
            "「{title}」插件目录须为 {id}"
        );
        let bytes = plugin_file(&path.join(filename), 4096)?;
        let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
        ensure!(
            manifest.version == 1 && manifest.kind == id,
            "不支持的「{title}」插件清单"
        );
        Ok(())
    }

    pub(crate) fn require(self, root: &Path) -> Result<()> {
        let (id, _, title) = self.package();
        let package = root.join(id);
        let metadata = package
            .symlink_metadata()
            .with_context(|| format!("请安装「{title}」插件"))?;
        ensure!(
            context_pack::plain_directory(&metadata),
            "「{title}」插件须使用普通目录"
        );
        ensure!(!plugin_disabled(&package)?, "「{title}」插件已停用");
        self.load(&package)
    }
}
