use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Response, Url, redirect::Policy};
use serde::Deserialize;
use std::{fs, io::ErrorKind, path::Path, time::Duration};

const DEFAULT: &str = "https://raw.githubusercontent.com/agentex-ai/mocon/main/";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    sources: Vec<Source>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    pub name: String,
    pub base_url: Url,
}

fn allowed(url: &Url) -> bool {
    let loopback = match url.host() {
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        _ => false,
    };
    (url.scheme() == "https" || url.scheme() == "http" && loopback)
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

pub(super) fn sources(path: &Path) -> Result<Vec<Source>> {
    let mut sources = match fs::read_to_string(path) {
        Ok(raw) => {
            toml::from_str::<Config>(&raw)
                .context("下载源配置无效")?
                .sources
        }
        Err(err) if err.kind() == ErrorKind::NotFound => vec![Source {
            name: "GitHub".into(),
            base_url: Url::parse(DEFAULT).expect("valid built-in source"),
        }],
        Err(err) => return Err(err).context("无法读取下载源配置"),
    };
    for source in &mut sources {
        ensure!(
            !source.name.trim().is_empty()
                && allowed(&source.base_url)
                && source.base_url.query().is_none()
                && source.base_url.fragment().is_none(),
            "下载源需要名称及不含凭据、查询参数或片段的 HTTPS 或回环 HTTP 根地址"
        );
        if !source.base_url.path().ends_with('/') {
            source
                .base_url
                .path_segments_mut()
                .expect("validated URL")
                .push("");
        }
    }
    Ok(sources)
}

// Port of Photos internal/pkg/model/downloader.go EnsureFile at 6ddf5186:
// try sources in order, verify the artifact, then hand it to the atomic installer.
pub(super) async fn fetch<'a>(
    sources: &'a [Source],
    path: &str,
    limit: usize,
    verify: impl Fn(&[u8]) -> bool,
) -> Result<(&'a str, Vec<u8>)> {
    let client = Client::builder()
        .timeout(Duration::from_secs(8))
        .redirect(Policy::custom(|attempt| {
            let downgrade = attempt.url().scheme() == "http"
                && attempt.previous().iter().any(|url| url.scheme() == "https");
            if attempt.previous().len() >= 5 || !allowed(attempt.url()) || downgrade {
                attempt.error("不允许的下载重定向")
            } else {
                attempt.follow()
            }
        }))
        .build()?;
    let mut errors = Vec::new();
    for source in sources {
        let result = async {
            let url = source.base_url.join(path)?;
            let bytes = read(&client, url, limit).await?;
            ensure!(verify(&bytes), "下载文件校验失败");
            Ok::<_, anyhow::Error>(bytes)
        }
        .await;
        match result {
            Ok(bytes) => return Ok((&source.name, bytes)),
            Err(err) => errors.push(format!("{}：{err}", source.name)),
        }
    }
    bail!("下载源不可用（{}）", errors.join("，"));
}

pub(super) async fn read(client: &Client, url: Url, limit: usize) -> Result<Vec<u8>> {
    read_response(client.get(url).send().await?, limit).await
}

pub(super) async fn read_response(response: Response, limit: usize) -> Result<Vec<u8>> {
    let mut response = response.error_for_status()?;
    ensure!(
        response.status().is_success(),
        "下载返回 HTTP {}",
        response.status()
    );
    if let Some(length) = response.content_length() {
        ensure!(length <= limit as u64, "下载文件超过大小上限");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(chunk.len() <= limit - bytes.len(), "下载文件超过大小上限");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
