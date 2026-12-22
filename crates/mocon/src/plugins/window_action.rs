use super::{context_pack, local_command::Kind, office::template::quoted, process};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Seek, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

mod native;

const EXAMPLE: &str = "请参照“查看窗口「标题」”“在窗口「标题」点击「控件」，应看到「结果文字」”“在窗口「标题」把「文本框」填写为「内容」”“在窗口「标题」勾选「复选框」”或“在窗口「标题」把「下拉框」选为「选项」”";
const MAX_LITERAL_UNITS: usize = 512;

#[derive(Clone, Copy)]
struct Selector<'a> {
    name: &'a str,
    by_id: bool,
}

#[derive(Clone, Copy)]
enum Action<'a> {
    Inspect,
    Read(Selector<'a>),
    Set(Selector<'a>, &'a str),
    ReadCheck(Selector<'a>),
    Check(Selector<'a>, bool),
    ReadSelection(Selector<'a>),
    Select(Selector<'a>, Selector<'a>),
    Invoke(Selector<'a>, &'a str),
}

struct Request<'a> {
    window: &'a str,
    action: Action<'a>,
}

fn literal(text: &str, allow_empty: bool) -> Option<(&str, &str)> {
    let text = text.trim_start();
    if !text.starts_with(['「', '『', '“']) {
        return None;
    }
    let (value, rest) = quoted(text)?;
    ((allow_empty || !value.trim().is_empty())
        && value.encode_utf16().count() <= MAX_LITERAL_UNITS
        && !value.chars().any(char::is_control))
    .then_some((value, rest.trim_start()))
}

fn selector(text: &str) -> Option<(Selector<'_>, &str)> {
    let text = text.trim_start();
    let (text, by_id) = if let Some(rest) = text.strip_prefix("自动化") {
        let rest = rest.trim_start();
        if !rest.get(..2)?.eq_ignore_ascii_case("id") {
            return None;
        }
        (&rest[2..], true)
    } else {
        (text, false)
    };
    let (name, rest) = literal(text, false)?;
    Some((Selector { name, by_id }, rest))
}

fn parse(text: &str) -> Option<Request<'_>> {
    let text = text.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let text = text.trim_end_matches(['。', '！', '!']).trim_end();
    if let Some(rest) = text
        .strip_prefix("查看窗口")
        .or_else(|| text.strip_prefix("读取窗口"))
    {
        let (window, rest) = literal(rest, false)?;
        return rest.is_empty().then_some(Request {
            window,
            action: Action::Inspect,
        });
    }
    let (window, rest) = literal(text.strip_prefix("在窗口")?, false)?;
    let action = if let Some(rest) = rest.strip_prefix("点击") {
        let (target, rest) = selector(rest)?;
        let expected = rest
            .strip_prefix(['，', ','])?
            .trim_start()
            .strip_prefix("应看到")?;
        let (expected, tail) = literal(expected, false)?;
        if !tail.is_empty() {
            return None;
        }
        Action::Invoke(target, expected)
    } else if let Some(rest) = rest.strip_prefix("读取") {
        let (target, tail) = selector(rest)?;
        match tail {
            "的值" | "的内容" | "的文本" => Action::Read(target),
            "的勾选状态" => Action::ReadCheck(target),
            "的选中项" | "的当前选项" => Action::ReadSelection(target),
            _ => return None,
        }
    } else if let Some((rest, checked)) = rest
        .strip_prefix("勾选")
        .map(|rest| (rest, true))
        .or_else(|| rest.strip_prefix("取消勾选").map(|rest| (rest, false)))
    {
        let (target, tail) = selector(rest)?;
        if !tail.is_empty() {
            return None;
        }
        Action::Check(target, checked)
    } else if let Some(rest) = rest.strip_prefix("清空") {
        let (target, tail) = selector(rest)?;
        if !tail.is_empty() {
            return None;
        }
        Action::Set(target, "")
    } else {
        let (target, rest) = selector(rest.strip_prefix(['把', '将'])?)?;
        if let Some(option) = rest
            .strip_prefix("选为")
            .or_else(|| rest.strip_prefix("选择为"))
        {
            let (option, tail) = selector(option)?;
            if !tail.is_empty() {
                return None;
            }
            Action::Select(target, option)
        } else {
            let value = ["填写为", "填为", "改为", "设置为"]
                .into_iter()
                .find_map(|verb| rest.strip_prefix(verb))?;
            let (value, tail) = literal(value, true)?;
            if !tail.is_empty() {
                return None;
            }
            Action::Set(target, value)
        }
    };
    Some(Request { window, action })
}

pub(crate) fn save(instruction: &str, plugins: &Path, directory: &Path) -> Result<PathBuf> {
    Kind::WindowAction.require(plugins)?;
    ensure!(
        instruction.len() <= crate::run::MAX_PROMPT,
        "请输入不超过 16 KiB 的窗口操作请求"
    );
    parse(instruction).context(EXAMPLE)?;

    let mut input = tempfile::tempfile()?;
    input.write_all(instruction.as_bytes())?;
    input.rewind()?;
    let receipt = tempfile::Builder::new()
        .prefix("window-action-")
        .suffix(".txt")
        .tempfile_in(directory)?
        .into_temp_path();
    let mut command = Command::new(std::env::current_exe()?);
    command.env_clear();
    for key in ["SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    #[cfg(feature = "desktop")]
    use_loaded_webview_directory(&mut command)?;
    command
        .arg("--window-action-worker")
        .arg(std::path::absolute(plugins)?)
        .arg(receipt.as_os_str());
    // ponytail: isolate UI Automation in the existing bounded subprocess. A stalled provider may not return to Rust.
    let result = process::read_prepared(
        &mut command,
        &input,
        "窗口操作",
        Instant::now() + Duration::from_secs(14),
        4096,
    );
    let path = if fs::metadata(&receipt)?.len() > 0 {
        Some(receipt.keep().context("无法保留窗口操作记录")?)
    } else {
        None
    };
    match (result, path) {
        (Ok(output), Some(path)) if output.status.success() => Ok(path),
        (Ok(output), Some(path)) => bail!("{}\n操作记录 {}", output.stderr.trim(), path.display()),
        (Ok(output), None) => {
            let message = output.stderr.trim();
            ensure!(message.is_empty(), "{message}");
            ensure!(
                output.status.success(),
                "窗口操作进程退出（{}）",
                output.status
            );
            bail!("窗口操作未返回核对结果")
        }
        (Err(error), Some(path)) => Err(error.context(format!(
            "窗口操作结果尚未核对。请查看目标窗口和操作记录 {}",
            path.display()
        ))),
        (Err(error), None) => Err(error),
    }
}

#[cfg(feature = "desktop")]
fn use_loaded_webview_directory(command: &mut Command) -> Result<()> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::{
        Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW},
        core::w,
    };

    // The worker uses the same executable, so its loader needs the desktop DLL before main runs.
    let Ok(module) = (unsafe { GetModuleHandleW(w!("WebView2Loader.dll")) }) else {
        return Ok(());
    };
    let mut name = vec![0; 32_768];
    let length = unsafe { GetModuleFileNameW(Some(module), &mut name) } as usize;
    ensure!(
        (1..name.len()).contains(&length),
        "无法读取已载入的 WebView2 目录"
    );
    let path = PathBuf::from(OsString::from_wide(&name[..length]));
    let directory = path
        .parent()
        .filter(|path| path.is_absolute())
        .context("已载入的 WebView2 路径无效")?;
    command.env("PATH", std::env::join_paths([directory])?);
    Ok(())
}

pub(crate) fn worker(plugins: &Path, receipt: &Path) -> Result<()> {
    use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};

    Kind::WindowAction.require(plugins)?;
    let mut instruction = String::new();
    std::io::stdin()
        .take(crate::run::MAX_PROMPT as u64 + 1)
        .read_to_string(&mut instruction)?;
    ensure!(
        instruction.len() <= crate::run::MAX_PROMPT,
        "请输入不超过 16 KiB 的窗口操作请求"
    );
    let request = parse(&instruction).context(EXAMPLE)?;
    ensure!(
        receipt.is_absolute()
            && receipt
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("window-action-") && name.ends_with(".txt")),
        "窗口操作记录路径无效"
    );
    let mut receipt = OpenOptions::new()
        .append(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(receipt)?;
    let metadata = receipt.metadata()?;
    ensure!(
        context_pack::plain_file(&metadata) && metadata.len() == 0,
        "窗口操作只接受空的普通记录文件"
    );
    native::run(&request, instruction.trim(), &mut receipt)
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_requests_reject_trailing_actions_and_require_exact_targets() {
        use super::{Action, parse};

        for request in [
            "在窗口「范围内」点击「第一项」，应看到「完成」，再点击「第二项」",
            "在窗口「范围内」把自动化 ID「input」填写为「完成」，再清空「第二项」",
            "在窗口「范围内」点击「第一项」",
            "在窗口「范围内」勾选「第一项」，再取消勾选「第二项」",
            "在窗口「范围内」把「下拉框」选为「第一项」，再点击「提交」",
            "在窗口「范围内」把「下拉框」选为「」",
        ] {
            assert!(parse(request).is_none(), "{request}");
        }
        assert!(matches!(
            parse("请帮我查看窗口「范围内」。").unwrap().action,
            Action::Inspect
        ));
        assert!(
            matches!(parse("在窗口「范围内」清空自动化id「input」").unwrap().action, Action::Set(selector, "") if selector.by_id)
        );
        assert!(matches!(
            parse("在窗口「范围内」读取「第一项」的勾选状态").unwrap().action,
            Action::ReadCheck(selector) if selector.name == "第一项" && !selector.by_id
        ));
        assert!(matches!(
            parse("请在窗口「范围内」取消勾选自动化 ID「first」").unwrap().action,
            Action::Check(selector, false) if selector.name == "first" && selector.by_id
        ));
        assert!(matches!(
            parse("在窗口「范围内」读取「验收状态」的选中项").unwrap().action,
            Action::ReadSelection(target) if target.name == "验收状态"
        ));
        assert!(matches!(
            parse("请在窗口「范围内」将自动化 ID「status」选择为自动化 ID「passed」").unwrap().action,
            Action::Select(target, option) if target.name == "status" && target.by_id
                && option.name == "passed" && option.by_id
        ));
        assert!(
            parse(&format!(
                "在窗口「测试」把「输入」填为「{}」",
                "😀".repeat(257)
            ))
            .is_none()
        );
    }
}
