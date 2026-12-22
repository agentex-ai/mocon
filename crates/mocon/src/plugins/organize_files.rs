use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs::{self, File, Metadata},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

pub(crate) struct Report {
    pub(crate) receipt: PathBuf,
    pub(crate) moved: usize,
}

fn directory(instruction: &str, current: &Path) -> Result<PathBuf> {
    let text = instruction
        .trim()
        .trim_end_matches(['。', '！', '!'])
        .trim_end();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let target = text
        .strip_prefix("按扩展名整理")
        .context("请输入「按扩展名整理当前文件夹」或指定文件夹「路径」")?
        .trim_start();
    match target {
        "当前文件夹" | "当前目录" => Ok(current.to_path_buf()),
        _ => {
            let path = target
                .strip_prefix("文件夹「")
                .and_then(|path| path.strip_suffix('」'))
                .filter(|path| !path.is_empty() && !path.contains(['「', '」']))
                .context("请指定一个文件夹，例如「按扩展名整理文件夹「资料」」")?;
            Ok(current.join(path))
        }
    }
}

fn regular_file(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN_SYSTEM_OR_REPARSE: u32 = 0x2 | 0x4 | 0x400;
        if metadata.file_attributes() & HIDDEN_SYSTEM_OR_REPARSE != 0 {
            return false;
        }
    }
    metadata.is_file()
}

pub(crate) fn organize(instruction: &str, current: &Path) -> Result<Option<Report>> {
    let folder = directory(instruction, current)?;
    let root = folder
        .canonicalize()
        .with_context(|| format!("无法打开文件夹 {}", folder.display()))?;
    let mut plan = BTreeMap::<OsString, Vec<OsString>>::new();
    // ponytail: organize the selected folder's immediate files. A separate tree can cover recursive organization later.
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.as_encoded_bytes().first() == Some(&b'.') || !regular_file(&entry.metadata()?) {
            continue;
        }
        let mut bucket = OsString::from("无扩展名");
        if let Some(extension) = Path::new(&name)
            .extension()
            .filter(|value| !value.is_empty())
        {
            bucket = OsString::from("ext-");
            bucket.push(extension.to_ascii_lowercase());
        }
        plan.entry(bucket).or_default().push(name);
    }
    if plan.is_empty() {
        return Ok(None);
    }
    let staging = tempfile::Builder::new()
        .prefix("整理结果-")
        .tempdir_in(&root)?;
    let mut receipt = File::create_new(staging.path().join("整理记录.txt"))?;
    writeln!(receipt, "按扩展名整理 {:?}", root)?;
    for (bucket, names) in &mut plan {
        names.sort();
        fs::create_dir_all(staging.path().join(bucket.as_os_str()))?;
        for name in names {
            writeln!(
                receipt,
                "计划\t{name:?}\t{:?}",
                Path::new(bucket).join(name.as_os_str())
            )?;
        }
    }
    receipt.sync_all()?;
    // Keep the complete plan and any files already moved, even on interruption.
    let output = staging.keep();
    let receipt_path = output.join("整理记录.txt");
    let moved = match apply(&root, &output, &plan, &mut receipt) {
        Ok(moved) => moved,
        Err(error) => {
            let context = format!("本次整理中止，操作记录位于 {}", receipt_path.display());
            if let Err(log_error) = writeln!(receipt, "中止\t{:?}", format!("{error:#}"))
                .and_then(|_| receipt.sync_all())
            {
                return Err(error.context(format!("{context}，无法写入中止原因：{log_error}")));
            }
            return Err(error.context(context));
        }
    };
    Ok(Some(Report {
        receipt: receipt_path,
        moved,
    }))
}

fn apply(
    root: &Path,
    output: &Path,
    plan: &BTreeMap<OsString, Vec<OsString>>,
    receipt: &mut File,
) -> Result<usize> {
    let mut moved = 0;
    for (bucket, names) in plan {
        let target = output.join(bucket);
        ensure!(
            target.canonicalize()?.parent() == Some(output),
            "分类目录已移出整理范围"
        );
        for name in names {
            let from = root.join(name);
            let to = target.join(name);
            let before =
                fs::symlink_metadata(&from).with_context(|| format!("无法读取 {:?}", name))?;
            ensure!(regular_file(&before), "文件 {:?} 在整理期间已变更", name);
            relocate(&from, &to).with_context(|| format!("无法移动 {:?}", name))?;
            let saved = fs::symlink_metadata(&to)?;
            let removed =
                fs::symlink_metadata(&from).is_err_and(|error| error.kind() == ErrorKind::NotFound);
            ensure!(
                removed && regular_file(&saved) && saved.len() == before.len(),
                "移动后无法核对文件 {:?}",
                name
            );
            writeln!(
                receipt,
                "已核对\t{name:?}\t{:?}\t{} 字节",
                Path::new(bucket).join(name),
                saved.len()
            )?;
            moved += 1;
        }
    }
    writeln!(receipt, "已完成\t{moved} 份文件")?;
    receipt.sync_all()?;
    Ok(moved)
}

#[cfg(windows)]
fn relocate(from: &Path, to: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }

    let from: Vec<_> = from.as_os_str().encode_wide().chain([0]).collect();
    let to: Vec<_> = to.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: both confirmed filesystem paths are NUL-terminated and live through the call.
    // Empty flags preserve a pre-existing destination and avoid a cross-volume copy.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn relocate(from: &Path, to: &Path) -> Result<()> {
    let mut path = tempfile::TempPath::try_from_path(from)?;
    path.disable_cleanup(true);
    path.persist_noclobber(to)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organizes_verified_files_and_preserves_occupied_paths() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        fs::write(root.join("会议记录.TXT"), "记录")?;
        fs::write(root.join("现场.jpg"), "照片样本")?;
        fs::write(root.join("LICENSE"), "说明")?;
        fs::write(root.join(".settings"), "配置")?;
        fs::create_dir(root.join("已有目录"))?;
        fs::write(root.join("已有目录/内部.txt"), "原文")?;
        let request = format!("请按扩展名整理文件夹「{}」。", root.display());
        let result = organize(&request, root)?.context("缺少整理结果")?;
        assert_eq!(result.moved, 3);
        let output = result.receipt.parent().unwrap();
        assert_eq!(
            fs::read_to_string(output.join("ext-txt/会议记录.TXT"))?,
            "记录"
        );
        assert_eq!(
            fs::read_to_string(output.join("ext-jpg/现场.jpg"))?,
            "照片样本"
        );
        assert_eq!(fs::read_to_string(output.join("无扩展名/LICENSE"))?, "说明");
        assert!(root.join(".settings").is_file() && root.join("已有目录/内部.txt").is_file());
        let receipt = fs::read_to_string(&result.receipt)?;
        assert_eq!(receipt.matches("已核对\t").count(), 3);
        assert!(receipt.contains("已完成\t3"));
        assert!(organize("按扩展名整理当前目录", root)?.is_none());
        assert!(organize("先删除所有文件", root).is_err());

        let source = root.join("冲突.txt");
        let occupied = output.join("ext-txt/会议记录.TXT");
        fs::write(&source, "新文件")?;
        assert!(relocate(&source, &occupied).is_err());
        assert_eq!(fs::read_to_string(source)?, "新文件");
        assert_eq!(fs::read_to_string(occupied)?, "记录");
        Ok(())
    }
}
