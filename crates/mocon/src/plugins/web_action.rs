use super::{local_command::Kind, native_file, web_capture};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write as _,
    io::{Cursor, Write},
    path::{Path, PathBuf},
};
use web_query::PageAction;
use zip::{ZipWriter, write::SimpleFileOptions};

const EXAMPLE: &str =
    "请在公开网页地址后指定「打开链接『名称』」「展开『名称』」或「提取图片『名称』」";

enum Action<'a> {
    Page(PageAction<'a>),
    Image(&'a str),
}

struct Request<'a> {
    address: &'a str,
    action: Action<'a>,
    expected: Option<&'a str>,
}

fn quoted(input: &str) -> Result<(&str, &str)> {
    let input = input.trim_start();
    let open = input.chars().next().context(EXAMPLE)?;
    let close = match open {
        '「' => '」',
        '『' => '』',
        '“' => '”',
        _ => bail!("{EXAMPLE}"),
    };
    let (value, tail) = input[open.len_utf8()..]
        .split_once(close)
        .context(EXAMPLE)?;
    ensure!(
        !value.trim().is_empty() && value.len() <= 512 && !value.chars().any(char::is_control),
        "请提供一行可见名称或预期文字，最多 512 字节"
    );
    Ok((value, tail.trim_start()))
}

impl<'a> Request<'a> {
    fn parse(instruction: &'a str) -> Result<Self> {
        ensure!(
            instruction.len() <= crate::run::MAX_PROMPT,
            "网页操作请求超过 16 KiB"
        );
        let instruction = instruction.trim();
        let instruction = instruction
            .strip_prefix('请')
            .unwrap_or(instruction)
            .trim_start();
        let instruction = instruction
            .strip_prefix("帮我")
            .unwrap_or(instruction)
            .trim_start();
        let fields = ["打开网页", "打开", "访问"]
            .iter()
            .find_map(|verb| instruction.strip_prefix(verb))
            .context(EXAMPLE)?;
        let (address, clause) = if let Some(wrapped) = fields.trim_start().strip_prefix('<') {
            let (address, rest) = wrapped.split_once('>').context(EXAMPLE)?;
            (
                address,
                rest.trim_start()
                    .strip_prefix(['，', ','])
                    .context(EXAMPLE)?,
            )
        } else {
            [fields.split_once('，'), fields.split_once(", ")]
                .into_iter()
                .flatten()
                .min_by_key(|(address, _)| address.len())
                .context(EXAMPLE)?
        };
        let address = address.trim();
        ensure!(
            !address.chars().any(char::is_whitespace),
            "请提供一个公开网页地址"
        );
        web_query::public_url(address)?;
        let clause = clause.trim_start();
        let (action, tail) = if let Some(name) = clause.strip_prefix("打开链接") {
            let (label, tail) = quoted(name)?;
            (Action::Page(PageAction::OpenLink(label)), tail)
        } else if let Some(name) = clause.strip_prefix("展开") {
            let (label, tail) = quoted(name)?;
            (Action::Page(PageAction::Expand(label)), tail)
        } else if let Some(name) = ["提取图片", "保存图片", "下载图片"]
            .into_iter()
            .find_map(|verb| clause.strip_prefix(verb))
        {
            let (label, tail) = quoted(name)?;
            (Action::Image(label), tail)
        } else {
            bail!("{EXAMPLE}");
        };
        let (expected, tail) = if let Some(clause) = tail.strip_prefix(['，', ',']) {
            let clause = clause.trim_start();
            let text = clause
                .strip_prefix("应看到")
                .or_else(|| clause.strip_prefix("核对"))
                .context(EXAMPLE)?;
            let (expected, tail) = quoted(text)?;
            (Some(expected), tail)
        } else {
            (None, tail)
        };
        ensure!(
            tail.trim_end_matches(['。', '！', '!']).trim().is_empty(),
            "{EXAMPLE}"
        );
        Ok(Self {
            address,
            action,
            expected,
        })
    }
}

pub(crate) fn save(instruction: &str, plugins: &Path, directory: &Path) -> Result<PathBuf> {
    Kind::WebAction.require(plugins)?;
    let request = Request::parse(instruction)?;
    let renderer = web_capture::renderer(plugins)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let action = match request.action {
        Action::Page(action) => action,
        Action::Image(label) => {
            let image = runtime.block_on(renderer.extract_image(
                request.address,
                label,
                request.expected,
            ))?;
            let filename = match image::guess_format(&image.bytes)? {
                image::ImageFormat::Png => "image.png",
                image::ImageFormat::Jpeg => "image.jpg",
                image::ImageFormat::Gif => "image.gif",
                image::ImageFormat::WebP => "image.webp",
                image::ImageFormat::Avif => "image.avif",
                _ => bail!("网页图片须为 PNG、JPEG、GIF、WebP 或 AVIF"),
            };
            let mut report = format!(
                "已提取图片「{label}」\n原始请求 {}\n页面 {}\n图片原件 {}\n字节数 {}\nSHA-256 {:x}\n",
                instruction.trim(),
                image.page,
                image.source,
                image.bytes.len(),
                Sha256::digest(&image.bytes)
            );
            if let Some(expected) = request.expected {
                writeln!(report, "已核对可见文字「{expected}」")?;
            }
            return save_archive(directory, "web-image-", &report, filename, &image.bytes);
        }
    };
    let result =
        runtime.block_on(renderer.observe_action(request.address, action, request.expected))?;
    crate::run::decode_generated_image(&result.screenshot).context("网页操作截图无法解码")?;
    let action = match action {
        PageAction::OpenLink(label) => format!("已打开链接「{label}」"),
        PageAction::Expand(label) => format!("已展开详情「{label}」"),
    };
    let mut report = format!(
        "{action}\n原始请求 {}\n操作前 {}\n操作后 {}\n页面标题 {}\n",
        instruction.trim(),
        result.start,
        result.end,
        result.title
    );
    if let Some(expected) = request.expected {
        writeln!(report, "已核对可见文字「{expected}」")?;
    }
    if !result.text.is_empty() {
        writeln!(report, "\n页面正文摘录\n{}", result.text)?;
        if result.truncated {
            writeln!(report, "…")?;
        }
    }
    save_archive(
        directory,
        "web-action-",
        &report,
        "screenshot.jpg",
        &result.screenshot,
    )
}

fn save_archive(
    directory: &Path,
    prefix: &str,
    report: &str,
    name: &str,
    bytes: &[u8],
) -> Result<PathBuf> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("result.txt", options)?;
    zip.write_all(report.as_bytes())?;
    zip.start_file(name, options)?;
    zip.write_all(bytes)?;
    native_file::save_file(directory, prefix, "zip", &zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_requires_one_named_action_on_a_public_page() -> Result<()> {
        let request = Request::parse(
            "请打开 <https://example.org/search?q=a,b>，展开「如何申请，谁可申请」，应看到「申请步骤」。",
        )?;
        assert_eq!(request.address, "https://example.org/search?q=a,b");
        assert!(matches!(
            request.action,
            Action::Page(PageAction::Expand("如何申请，谁可申请"))
        ));
        assert_eq!(request.expected, Some("申请步骤"));
        assert!(Request::parse("访问 https://example.org, 打开链接“指南”").is_ok());
        let request = Request::parse("访问 https://example.org, 提取图片「标志，中文版」")?;
        assert!(matches!(request.action, Action::Image("标志，中文版")));
        let request = Request::parse("打开 <https://example.org/北京，上海>，提取图片「路线图」")?;
        assert_eq!(request.address, "https://example.org/北京，上海");
        for invalid in [
            "打开 http://127.0.0.1/，展开「申请」",
            "打开 https://example.org/，点击「提交」",
            "打开 https://example.org/，展开「申请」，打开链接「下一页」",
        ] {
            assert!(Request::parse(invalid).is_err(), "{invalid}");
        }
        Ok(())
    }
}
