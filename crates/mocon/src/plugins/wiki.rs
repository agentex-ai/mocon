use anyhow::{Context, Result, ensure};
use reqwest::{Client, Response, header};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, time::Duration};
use url::{Host, Url};

pub(crate) const NAME: &str = "wiki_lookup";
pub(crate) const VERSION: u8 = 1;
const MAX_RESULTS: usize = 3;
const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_ARTICLE: usize = 4 * 1024;

#[derive(Clone, Deserialize, Hash)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wiki {
    base_url: Url,
    book: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Query {
    pub query: String,
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
pub(crate) struct Article {
    pub sha256: String,
    pub book: String,
    pub edition: String,
    pub path: String,
    pub title: String,
    pub text: String,
    pub truncated: bool,
}

pub(crate) struct Reference {
    pub sha256: String,
    pub line: usize,
}

impl Reference {
    pub fn parse(uri: &str) -> Option<Self> {
        let (sha256, line) = uri.strip_prefix("mocon-wiki:")?.split_once('/')?;
        if sha256.len() != 64
            || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
            || line.is_empty()
            || !line.bytes().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
        Some(Self {
            sha256: sha256.into(),
            line: line.parse::<usize>().ok()?.checked_sub(1)?,
        })
    }
}

impl Article {
    pub fn citation(&self) -> String {
        format!("mocon-wiki:{}/1", self.sha256)
    }
}

#[derive(Deserialize)]
struct Feed {
    channel: Channel,
}

#[derive(Deserialize)]
struct Channel {
    #[serde(default, rename = "item")]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    link: String,
}

pub(crate) fn properties() -> Value {
    json!({"query": {"type": "string", "description": "在已配置的离线 Wiki 中搜索的关键词"}})
}

impl Wiki {
    pub fn validate(self) -> Result<Self> {
        let loopback = match self.base_url.host() {
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        };
        ensure!(
            loopback
                && self.base_url.scheme() == "http"
                && self.base_url.path() == "/"
                && self.base_url.username().is_empty()
                && self.base_url.password().is_none()
                && self.base_url.query().is_none()
                && self.base_url.fragment().is_none(),
            "Kiwix 地址须为不含路径或凭据的回环 IP HTTP 地址"
        );
        ensure!(
            (1..=160).contains(&self.book.len())
                && self.book.as_bytes()[0].is_ascii_alphanumeric()
                && self
                    .book
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte)),
            "请输入 Kiwix 内容链接中的 ZIM 书名"
        );
        Ok(self)
    }

    pub async fn lookup(&self, query: &str) -> Result<Vec<Article>> {
        let query = query.trim();
        ensure!(
            (1..=400).contains(&query.chars().count()) && !query.chars().any(char::is_control),
            "Wiki 搜索词须为 1–400 个字符，且不能换行"
        );
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(5))
            .build()?;
        tokio::time::timeout(Duration::from_secs(12), self.search(&client, query))
            .await
            .context("离线 Wiki 检索超时")?
    }

    async fn search(&self, client: &Client, query: &str) -> Result<Vec<Article>> {
        let mut url = self.base_url.join("search")?;
        url.query_pairs_mut()
            .append_pair("content", &self.book)
            .append_pair("pattern", query)
            .append_pair("format", "xml")
            .append_pair("pageLength", "3");
        let response = get(client, url).await?;
        let data = body(response).await?;
        let feed: Feed =
            quick_xml::de::from_reader(data.as_slice()).context("无法解析 Kiwix 搜索结果")?;
        let mut seen = HashSet::new();
        let paths: Vec<_> = feed
            .channel
            .items
            .into_iter()
            .filter_map(|item| self.article_url(&self.base_url, &item.link).ok())
            .filter(|url| seen.insert(url.clone()))
            .take(MAX_RESULTS)
            .collect();
        let mut articles = Vec::new();
        let mut last_error = None;
        for result in
            futures_util::future::join_all(paths.into_iter().map(|url| self.read_page(client, url)))
                .await
        {
            match result {
                Ok(article) => articles.push(article),
                Err(error) => last_error = Some(error),
            }
        }
        if articles.is_empty()
            && let Some(error) = last_error
        {
            return Err(error);
        }
        Ok(articles)
    }

    fn article_url(&self, relative_to: &Url, reference: &str) -> Result<Url> {
        ensure!(
            !reference.chars().any(char::is_control) && reference.len() <= 2048,
            "Wiki 条目地址无效"
        );
        let mut url = relative_to.join(reference)?;
        url.set_fragment(None);
        let prefix = format!("/content/{}/", self.book);
        ensure!(
            url.origin() == self.base_url.origin()
                && url.query().is_none()
                && url.username().is_empty()
                && url.password().is_none()
                && url
                    .path()
                    .strip_prefix(&prefix)
                    .is_some_and(|path| !path.is_empty() && valid_path(path)),
            "Wiki 条目须位于已配置的离线文集"
        );
        Ok(url)
    }

    async fn read_page(&self, client: &Client, mut url: Url) -> Result<Article> {
        let mut response = get(client, url.clone()).await?;
        for _ in 0..2 {
            if !response.status().is_redirection() {
                break;
            }
            let location = response
                .headers()
                .get(header::LOCATION)
                .context("Wiki 重定向缺少目标")?
                .to_str()?;
            url = self.article_url(&url, location)?;
            response = get(client, url.clone()).await?;
        }
        let edition = response
            .headers()
            .get(header::ETAG)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                value
                    .trim_start_matches("W/")
                    .strip_prefix('"')?
                    .strip_suffix('"')
            })
            .map(|value| value.split('/').next().unwrap_or_default())
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 80
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
            .context("Kiwix 未返回 ZIM 版本标识")?
            .to_owned();
        let media = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next())
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        ensure!(
            matches!(
                media.as_str(),
                "text/html" | "application/xhtml+xml" | "text/plain"
            ),
            "Wiki 条目须为 HTML 或纯文本"
        );
        let html = media != "text/plain";
        let data = body(response).await?;
        let (title, mut text) = tokio::task::spawn_blocking(move || {
            web_query::article_text(&String::from_utf8_lossy(&data), html)
        })
        .await?;
        ensure!(!text.is_empty(), "Wiki 条目没有可读取的正文");
        let prefix = format!("/content/{}/", self.book);
        let path = url
            .path()
            .strip_prefix(&prefix)
            .context("Wiki 地址与文集不符")?
            .to_owned();
        let title = if title.is_empty() {
            path.clone()
        } else {
            title
        };
        // ponytail: store the beginning of the extracted article. Add a bounded
        // section reader when real tasks need evidence beyond the lead.
        let truncated = text.len() > MAX_ARTICLE;
        if truncated {
            let mut end = MAX_ARTICLE;
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            text.truncate(end);
        }
        let identity = serde_json::to_vec(&(&self.book, &edition, &path, &text))?;
        Ok(Article {
            sha256: format!("{:x}", Sha256::digest(identity)),
            book: self.book.clone(),
            edition,
            path,
            title,
            text,
            truncated,
        })
    }
}

fn valid_path(path: &str) -> bool {
    let lowercase = path.to_ascii_lowercase();
    !["%00", "%2f", "%5c", "%25"]
        .iter()
        .any(|pattern| lowercase.contains(pattern))
}

async fn get(client: &Client, url: Url) -> Result<Response> {
    client
        .get(url)
        .header(header::ACCEPT_ENCODING, "identity")
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("无法连接本机 Kiwix 服务")
}

async fn body(mut response: Response) -> Result<Vec<u8>> {
    ensure!(
        response.status().is_success(),
        "Kiwix 返回 HTTP {}",
        response.status().as_u16()
    );
    ensure!(
        response
            .content_length()
            .is_none_or(|len| len <= MAX_BODY as u64),
        "Wiki 响应超过读取预算"
    );
    let mut data = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        ensure!(
            chunk.len() <= MAX_BODY - data.len(),
            "Wiki 响应超过读取预算"
        );
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
