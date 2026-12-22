use super::{
    archived, automation_references, context_pack, market, move_package, package_manifest,
    plugin_disabled, set_plugin_enabled, valid_plugin_id,
};
use anyhow::{Context, Result};
use std::{ffi::OsString, fs, io::ErrorKind, path::Path};

const USAGE: &str = "用法：mocon --plugins [list | catalog | archived | install <插件标识> | enable <插件标识> | disable <插件标识> | archive <插件标识> | restore <插件标识> | references <工作流标识> | check | reload]";

pub(crate) fn launch(data: &Path, mut args: impl Iterator<Item = OsString>) -> Result<()> {
    let root = data.join("plugins");
    let command = args.next().unwrap_or_else(|| "list".into());
    match command.to_str() {
        Some("list") if args.next().is_none() => {
            for (id, manifest, state) in installed(&root)? {
                println!("{id}\t{manifest}\t{state}");
            }
        }
        Some("catalog") if args.next().is_none() => {
            for listing in market::CATEGORIES
                .iter()
                .flat_map(|(_, listings)| *listings)
            {
                println!("{}\t{}", listing.id, listing.title);
            }
        }
        Some("archived") if args.next().is_none() => {
            for id in archived(data)? {
                println!("{id}");
            }
        }
        Some("check") if args.next().is_none() => {
            crate::edge::check_plugins(data)?;
            println!("家庭节点插件配置检查通过");
        }
        Some("reload") if args.next().is_none() => crate::edge::reload(data)?,
        Some("references") => {
            let (Some(id), None) = (args.next(), args.next()) else {
                anyhow::bail!(USAGE)
            };
            for reference in automation_references(data, id.to_str().context("无效的工作流标识")?)?
            {
                println!("{reference}");
            }
        }
        Some(action @ ("install" | "enable" | "disable" | "archive" | "restore")) => {
            let (Some(id), None) = (args.next(), args.next()) else {
                anyhow::bail!(USAGE)
            };
            let id = id
                .to_str()
                .filter(|id| valid_plugin_id(id))
                .context("无效的插件标识")?;
            if action == "install" {
                let listing = market::CATEGORIES
                    .iter()
                    .flat_map(|(_, listings)| *listings)
                    .find(|listing| listing.id == id)
                    .context("插件市场没有这个标识")?;
                fs::create_dir_all(&root)?;
                market::install_bundled(data, listing)?;
                println!("已安装「{id}」");
            } else if matches!(action, "archive" | "restore") {
                let _lock = crate::store::History::execution_lock(&data.join("execution.sqlite3"))
                    .context("请在关闭使用此数据目录的桌面或边缘服务后再操作")?;
                let restore = action == "restore";
                move_package(data, id, restore)?;
                println!("已{}「{id}」", if restore { "恢复" } else { "移出" });
            } else {
                let enabled = action == "enable";
                set_plugin_enabled(&root, id, enabled)?;
                println!("已{}「{id}」", if enabled { "启用" } else { "停用" });
            }
        }
        Some("help" | "--help" | "-h") if args.next().is_none() => println!("{USAGE}"),
        _ => anyhow::bail!(USAGE),
    }
    Ok(())
}

fn installed(root: &Path) -> Result<Vec<(String, &'static str, &'static str)>> {
    let entries = match root.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).context("无法读取插件目录"),
    };
    let mut packages = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(id) = name.to_str().filter(|id| valid_plugin_id(id)) else {
            continue;
        };
        let path = entry.path();
        if !context_pack::plain_directory(&path.symlink_metadata()?) {
            continue;
        }
        if let Some(manifest) = package_manifest(&path) {
            let state = if manifest == "model.toml" {
                "configured"
            } else if plugin_disabled(&path)? {
                "disabled"
            } else {
                "enabled"
            };
            packages.push((id.to_owned(), manifest, state));
        }
    }
    packages.sort_unstable();
    Ok(packages)
}
