use anyhow::{Context, Result, ensure};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

fn address(instruction: &str) -> Result<&str> {
    let instruction = instruction
        .trim()
        .trim_end_matches(['。', '！', '!'])
        .trim_end();
    let instruction = instruction
        .strip_prefix('请')
        .unwrap_or(instruction)
        .trim_start();
    let instruction = instruction
        .strip_prefix("帮我")
        .unwrap_or(instruction)
        .trim_start();
    let explicit = ["截取网页", "网页截图", "截图", "screenshot "]
        .into_iter()
        .find_map(|verb| instruction.strip_prefix(verb));
    let address = explicit
        .or_else(|| {
            let address = instruction
                .strip_prefix('给')?
                .strip_suffix("截图")?
                .trim_end();
            Some(
                ["的页面", "的网页", "这个网页"]
                    .into_iter()
                    .find_map(|suffix| address.strip_suffix(suffix))
                    .unwrap_or(address),
            )
        })
        .context("请说明要截图的网页，例如「请截图 https://example.com/」")?
        .trim();
    let address = address
        .strip_prefix('<')
        .and_then(|rest| rest.strip_suffix('>'))
        .unwrap_or(address);
    ensure!(
        !address.chars().any(char::is_whitespace),
        "请为截图请求提供一个公开网页地址"
    );
    web_query::public_url(address)?;
    Ok(address)
}

pub(crate) fn save(instruction: &str, plugins: &Path, directory: &Path) -> Result<PathBuf> {
    let address = address(instruction)?;
    let renderer = renderer(plugins)?;
    let bytes = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(renderer.screenshot(address))?;
    crate::run::decode_generated_image(&bytes).context("网页截图无法解码")?;
    let mut file = tempfile::Builder::new()
        .prefix("web-screenshot-")
        .rand_bytes(12)
        .suffix(".tmp")
        .tempfile_in(directory)?;
    let output = file.path().with_extension("jpg");
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&output)
        .context("无法保存网页截图")?;
    Ok(output)
}

pub(super) fn renderer(plugins: &Path) -> Result<Arc<web_query::Renderer>> {
    let installed = super::load(plugins);
    installed.web_renderer.with_context(|| {
        if installed.errors.is_empty() {
            "请先安装公开网页渲染插件".into()
        } else {
            format!("无法载入公开网页渲染插件\n{}", installed.errors.join("\n"))
        }
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn screenshot_request_accepts_one_public_page() {
        assert_eq!(
            super::address("请帮我给 https://example.com/#section 的页面截图。 ").unwrap(),
            "https://example.com/#section"
        );
        assert_eq!(
            super::address("请截图 <https://example.com/>！").unwrap(),
            "https://example.com/"
        );
        for instruction in [
            "请截图 https://example.com/ https://example.net/",
            "请截图 http://127.0.0.1/",
            "不要截图 https://example.com/",
        ] {
            assert!(super::address(instruction).is_err(), "{instruction}");
        }
    }
}
