use anyhow::{Context, Result, bail, ensure};
use jiff::{Span, Timestamp, civil::Date, tz::TimeZone};
use reqwest::{ClientBuilder, Method, Response, header};
use scraper::{Html, Selector};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use url::{Host, Url};

mod acceptance;
mod render;
pub use acceptance::WebAcceptance;
pub use render::{PageAction, PageImage, PageObservation, Renderer, decode_screenshot};

pub const NAME: &str = "web_lookup";
pub const ACCESSIBILITY: &str = "audit_accessibility";
pub const FORM_FIELDS: &str = "inspect_form_fields";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const MAX_BODY: usize = 1024 * 1024;

pub fn search_available() -> bool {
    std::env::var("MOCON_BRAVE_SEARCH_API_KEY").is_ok_and(|key| !key.trim().is_empty())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lookup {
    query: Option<String>,
    url: Option<String>,
    #[serde(default)]
    render: bool,
    freshness: Option<Freshness>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Freshness {
    Days { days: u16 },
    Dates { from: String, through: String },
}

#[derive(Clone, Copy)]
pub struct DateRange {
    from: Date,
    through: Date,
}

impl Freshness {
    fn range(self, today: Date) -> Result<DateRange> {
        let exact_date = |value: &str| -> Result<Date> {
            let date: Date = value.parse().context("日期须为 YYYY-MM-DD")?;
            ensure!(
                value.len() == 10 && date.to_string() == value,
                "日期须为 YYYY-MM-DD"
            );
            Ok(date)
        };
        let range = match self {
            Self::Days { days } => {
                ensure!((1..=3650).contains(&days), "检索天数须为 1–3650 天");
                DateRange {
                    from: today.checked_sub(Span::new().days(i32::from(days) - 1))?,
                    through: today,
                }
            }
            Self::Dates { from, through } => DateRange {
                from: exact_date(&from)?,
                through: exact_date(&through)?,
            },
        };
        ensure!(range.from <= range.through, "检索的结束日期不能早于起始日期");
        Ok(range)
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    web: Option<SearchResults>,
}

#[derive(Deserialize)]
struct SearchResults {
    results: Vec<SearchHit>,
}

#[derive(Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub page_age: Option<String>,
}

pub fn properties(renders: bool, dates: bool) -> Value {
    let mut properties = json!({
        "query":{"type":"string", "description":"公开网页搜索词。与 url 二选一。"},
        "url":{"type":"string", "description":"要读取的公开 HTTP(S) 网页。与 query 二选一。"}
    });
    if renders {
        properties["render"] = json!({
            "type": "boolean",
            "description": "网页依赖 JavaScript 才显示正文时，和 url 一起设为 true，保存页面截图。"
        });
    }
    if dates {
        properties["freshness"] = json!({
            "type": "object",
            "description": "仅用于 query。用 days 表示最近天数（UTC，含今天），或同时指定 from 和 through 两个含端点的日期。索引日期仅用于筛选线索，引用时核对原文日期。",
            "properties": {
                "days": {"type": "integer", "minimum": 1, "maximum": 3650},
                "from": {"type": "string", "description": "起始日期 YYYY-MM-DD"},
                "through": {"type": "string", "description": "结束日期 YYYY-MM-DD"}
            }
        });
    }
    properties
}

pub async fn lookup(args: Value, renderer: Option<&Renderer>) -> Result<(Value, Option<String>)> {
    lookup_with_lines(args, renderer, false, true).await
}

pub async fn lookup_with_lines(
    args: Value,
    renderer: Option<&Renderer>,
    lines: bool,
    snapshot: bool,
) -> Result<(Value, Option<String>)> {
    lookup_with_search(args, renderer, lines, snapshot, search).await
}

pub async fn lookup_with_search(
    args: Value,
    renderer: Option<&Renderer>,
    lines: bool,
    snapshot: bool,
    search: impl AsyncFnOnce(&str, Option<DateRange>) -> Result<Value>,
) -> Result<(Value, Option<String>)> {
    let args: Lookup = serde_json::from_value(args).context("检索参数格式无效")?;
    ensure!(
        args.freshness.is_none() || (args.query.is_some() && args.url.is_none() && !args.render),
        "日期范围仅适用于网页搜索"
    );
    tokio::time::timeout(Duration::from_secs(18), async {
        match (
            args.query.as_deref().map(str::trim),
            args.url.as_deref().map(str::trim),
            args.render,
        ) {
            (Some(query), None, false) => {
                ensure!(
                    (1..=400).contains(&query.chars().count()),
                    "搜索词须为 1–400 字"
                );
                let range = args.freshness
                    .map(|filter| filter.range(TimeZone::UTC.to_datetime(Timestamp::now()).date()))
                    .transpose()?;
                Ok((search(query, range).await?, None))
            }
            (None, Some(url), false) => read(url, lines, renderer, snapshot).await,
            (None, Some(url), true) => {
                renderer
                    .context("当前工作流未启用网页渲染插件")?
                    .read(web_url(url)?, lines, snapshot)
                    .await
            }
            _ => bail!("请提供 query 或 url 中的一项"),
        }
    })
    .await
    .context("网页检索超时")?
}

fn search_url(query: &str, range: Option<DateRange>) -> Result<Url> {
    let mut url = Url::parse("https://api.search.brave.com/res/v1/web/search")?;
    url.query_pairs_mut()
        .append_pair("q", query)
        .append_pair("count", "6")
        .append_pair("text_decorations", "false");
    if let Some(range) = range {
        url.query_pairs_mut()
            .append_pair("freshness", &format!("{}to{}", range.from, range.through));
    }
    Ok(url)
}

async fn search(query: &str, range: Option<DateRange>) -> Result<Value> {
    let key = std::env::var("MOCON_BRAVE_SEARCH_API_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
        .context("网页搜索需要 MOCON_BRAVE_SEARCH_API_KEY。可用 url 直接读取公开网页")?;
    let mut key = header::HeaderValue::from_str(key.trim()).context("搜索 API 密钥格式无效")?;
    key.set_sensitive(true);
    let mut response = client()
        .build()?
        .get(search_url(query, range)?)
        .header("X-Subscription-Token", key)
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("无法连接网页搜索服务")?;
    let response: SearchResponse =
        serde_json::from_slice(&body(&mut response).await?).context("搜索服务返回了无法解析的结果")?;
    Ok(format_results(
        query,
        response.web.into_iter().flat_map(|web| web.results),
        range,
    ))
}

pub fn search_output(query: &str, results: impl IntoIterator<Item = SearchHit>) -> Value {
    format_results(query, results, None)
}

fn format_results(
    query: &str,
    results: impl IntoIterator<Item = SearchHit>,
    range: Option<DateRange>,
) -> Value {
    let mut seen = HashSet::new();
    let hits: Vec<_> = results
        .into_iter()
        .filter_map(|result| {
            let date =
                range.and_then(|_| result.page_age.as_deref()?.get(..10)?.parse::<Date>().ok());
            if let Some(range) = range
                && date.is_some_and(|date| date < range.from || date > range.through)
            {
                return None;
            }
            let url = public_url(&result.url).ok()?;
            seen.insert(url.clone()).then(|| {
                let mut hit = json!({"url":url.as_str(),
                "title":result.title.chars().take(200).collect::<String>(),
                "snippet":result.description.chars().take(500).collect::<String>()});
                if range.is_some() {
                    hit["indexed_date"] = json!(date.map(|date| date.to_string()));
                }
                hit
            })
        })
        .take(6)
        .collect();
    let mut output = json!({"kind":"search", "query":query, "results":hits});
    if let Some(range) = range {
        output["freshness"] = json!({
            "from": range.from.to_string(),
            "through": range.through.to_string()
        });
    }
    output
}

async fn read(
    input: &str,
    lines: bool,
    renderer: Option<&Renderer>,
    snapshot: bool,
) -> Result<(Value, Option<String>)> {
    let mut url = web_url(input)?;
    for hop in 0..=3 {
        let response = fetch_public(url.clone(), Method::GET, None).await?;
        if response.status().is_redirection() {
            ensure!(hop < 3, "网页重定向超过三次");
            let location = response
                .headers()
                .get(header::LOCATION)
                .context("重定向缺少目标")?
                .to_str()?;
            url = web_url(url.join(location)?.as_str())?;
            continue;
        }
        return read_response(url, response, lines, renderer, snapshot).await;
    }
    bail!("无法读取重定向网页")
}

async fn read_response(
    url: Url,
    mut response: Response,
    lines: bool,
    renderer: Option<&Renderer>,
    snapshot: bool,
) -> Result<(Value, Option<String>)> {
    let content_type = response.headers().get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    let media_type = content_type.unwrap_or("text/html")
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    ensure!(
        matches!(media_type.as_str(), "text/html" | "application/xhtml+xml" | "text/plain"),
        "网页格式须为 HTML 或纯文本"
    );
    let html = media_type != "text/plain";
    let fallback = renderer.filter(|renderer| {
        renderer.fallback_on_empty_html()
            && html && content_type.is_some()
            && response.status() == reqwest::StatusCode::OK
    });
    let bytes = body(&mut response).await?;
    let check_script = fallback.is_some();
    let ((title, text, truncated, script_page), bytes) = tokio::task::spawn_blocking(move || {
        let page = page_text(&String::from_utf8_lossy(&bytes), html, lines, check_script);
        (page, bytes)
    })
    .await?;
    if script_page
        && let Some(renderer) = fallback
        && public_url(url.as_str()).is_ok()
    {
        return renderer
            .read_document(url, lines, render::resource_headers(response.headers()), bytes, snapshot)
            .await
            .context("动态网页读取失败");
    }
    ensure!(!text.is_empty(), "页面没有可读取的正文");
    Ok((
        json!({"kind":"page", "url":url.as_str(), "title":title, "text":text, "truncated":truncated}),
        None,
    ))
}

async fn fetch_public(
    url: Url,
    method: Method,
    origin: Option<&str>,
) -> Result<Response> {
    let port = url.port_or_known_default().context("网页端口无效")?;
    let client = match url.host().context("网页 URL 缺少主机")? {
        Host::Domain(host) => {
            let addresses = resolve_public(host, port).await?;
            // Pin the checked addresses so a later DNS lookup cannot change the destination.
            client().resolve_to_addrs(host, &addresses).build()?
        }
        Host::Ipv4(ip) => {
            ensure!(public(ip.into()), "网页地址须指向公网");
            client().build()?
        }
        Host::Ipv6(ip) => {
            ensure!(public(ip.into()), "网页地址须指向公网");
            client().build()?
        }
    };
    let mut request = client.request(method, url);
    if let Some(origin) = origin {
        request = request.header(header::ORIGIN, header::HeaderValue::from_str(origin)?);
    }
    request
        .send()
        .await
        .map_err(reqwest::Error::without_url)
        .context("无法读取网页")
}

fn client() -> ClientBuilder {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .no_proxy()
}

pub fn public_url(input: &str) -> Result<Url> {
    let url = web_url(input)?;
    ensure!(url.port().is_none(), "仅允许 HTTP(S) 默认端口");
    let allowed = match url.host().context("网页 URL 缺少主机")? {
        Host::Ipv4(ip) => public(ip.into()),
        Host::Ipv6(ip) => public(ip.into()),
        Host::Domain(host) => {
            let host = host.trim_end_matches('.');
            host.contains('.')
                && !["localhost", "local", "internal", "test", "invalid", "onion"]
                    .iter()
                    .any(|suffix| host.rsplit('.').next() == Some(*suffix))
        }
    };
    ensure!(allowed, "网页地址须指向公网");
    Ok(url)
}

fn web_url(input: &str) -> Result<Url> {
    ensure!(input.len() <= 2048, "网页 URL 超过 2048 字节");
    let mut url = Url::parse(input).context("无效的网页 URL")?;
    ensure!(
        matches!(url.scheme(), "http" | "https")
            && url.has_host()
            && url.username().is_empty()
            && url.password().is_none(),
        "请输入不含凭据的 HTTP(S) URL"
    );
    url.set_fragment(None);
    Ok(url)
}

async fn resolve_public(host: &str, port: u16) -> Result<Vec<SocketAddr>> {
    let mut addresses: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .context("无法解析网页地址")?
        .collect();
    if !addresses.is_empty() && addresses.iter().all(|address| synthetic(address.ip())) {
        // ponytail: use DoH only for proxy DNS answers in benchmark ranges.
        // Make the resolver configurable if deployments require a different provider.
        let client = client().build()?;
        for record in ["A", "AAAA"] {
            let mut response = client
                .get("https://1.1.1.1/dns-query")
                .header(header::ACCEPT, "application/dns-json")
                .query(&[("name", host), ("type", record)])
                .send()
                .await
                .map_err(reqwest::Error::without_url)
                .context("无法通过公网 DNS 解析网页地址")?;
            let dns: Value = serde_json::from_slice(&body(&mut response).await?)?;
            addresses = dns["Answer"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|answer| answer["data"].as_str()?.parse::<IpAddr>().ok())
                .filter(|&ip| public(ip))
                .map(|ip| SocketAddr::new(ip, port))
                .collect();
            if !addresses.is_empty() {
                break;
            }
        }
    }
    addresses.retain(|address| public(address.ip()));
    ensure!(!addresses.is_empty(), "网页地址须指向公网");
    Ok(addresses)
}

fn synthetic(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => matches!(ip.octets(), [198, 18 | 19, ..]),
        IpAddr::V6(ip) => matches!(ip.segments(), [0x2001, 2, 0, ..]),
    }
}

fn public(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => match ip.octets() {
            [0 | 10 | 127 | 224..=255, ..]
            | [100, 64..=127, ..]
            | [169, 254, ..]
            | [172, 16..=31, ..]
            | [192, 0, 0 | 2, _]
            | [192, 88, 99, _]
            | [192, 168, ..]
            | [198, 18 | 19, ..]
            | [198, 51, 100, _]
            | [203, 0, 113, _] => false,
            _ => true,
        },
        IpAddr::V6(ip) => match ip.segments() {
            [0x2001, 0..=0x01ff | 0x0db8, ..] | [0x2002, ..] | [0x3fff, 0..=0x0fff, ..] => false,
            [0x2000..=0x3fff, ..] => true,
            _ => false,
        },
    }
}

async fn body(response: &mut Response) -> Result<Vec<u8>> {
    ensure!(
        response.status().is_success(),
        "网页服务返回 HTTP {}",
        response.status().as_u16()
    );
    read_body(response, MAX_BODY).await
}

async fn read_body(response: &mut Response, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        response
            .content_length()
            .is_none_or(|length| length <= limit as u64),
        "网页响应超过读取预算"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        ensure!(chunk.len() <= limit - bytes.len(), "网页响应超过读取预算");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn page_text(source: &str, html: bool, lines: bool, check_script: bool) -> (String, String, bool, bool) {
    let (title, text, script_page) =
        extract_text(source, html, if lines { '\n' } else { ' ' }, check_script);
    let (text, truncated) = short_page_text(&text, lines);
    (title, text, truncated, script_page)
}

pub fn article_text(source: &str, html: bool) -> (String, String) {
    let (title, text, _) = extract_text(source, html, '\n', false);
    (title, normalized_lines(&text))
}

fn normalized_lines(text: &str) -> String {
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn extract_text(source: &str, html: bool, separator: char, check_script: bool) -> (String, String, bool) {
    if html {
        let page = Html::parse_document(source);
        let title = page
            .select(&Selector::parse("title").unwrap())
            .next()
            .map(|element| {
                element
                    .text()
                    .flat_map(str::split_whitespace)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .unwrap_or_default();
        // ponytail: use the first main region or body. Add article extraction if boilerplate dominates real pages.
        let main = page
            .select(&Selector::parse("main, article, [role=main]").unwrap())
            .next()
            .or_else(|| page.select(&Selector::parse("body").unwrap()).next())
            .unwrap_or_else(|| page.root_element());
        let mut text = String::new();
        let mut pending = vec![Some(*main)];
        while let Some(node) = pending.pop() {
            let Some(node) = node else {
                text.push(separator);
                continue;
            };
            if let Some(content) = node.value().as_text() {
                text.push_str(content);
            }
            if let Some(element) = node.value().as_element() {
                let tag = element.name();
                if element.attr("hidden").is_some()
                    || matches!(
                        tag,
                        "script"
                            | "style"
                            | "noscript"
                            | "template"
                            | "nav"
                            | "footer"
                            | "aside"
                            | "svg"
                    )
                {
                    continue;
                }
                if matches!(
                    tag,
                    "p" | "div"
                        | "li"
                        | "tr"
                        | "td"
                        | "th"
                        | "br"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                ) {
                    text.push(separator);
                    pending.push(None);
                }
            }
            pending.extend(node.children().rev().map(Some));
        }
        let script_page = check_script
            && text.trim().is_empty()
            && page.select(&Selector::parse("script").unwrap()).any(|script| {
                script.attr("type").is_none_or(|kind| matches!(
                    kind.trim().to_ascii_lowercase().as_str(),
                    "" | "module" | "text/javascript" | "application/javascript"
                       | "text/ecmascript" | "application/ecmascript"
                ))
            });
        (title.chars().take(200).collect(), text, script_page)
    } else {
        (String::new(), source.to_owned(), false)
    }
}

fn short_page_text(text: &str, lines: bool) -> (String, bool) {
    let text = if lines {
        normalized_lines(text)
    } else {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let end = text
        .char_indices()
        .nth(6000)
        .map_or(text.len(), |(index, _)| index);
    (text[..end].to_owned(), end < text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_page_content_and_rejects_local_address_ranges() -> Result<()> {
        for address in [
            "127.0.0.1",
            "10.0.0.1",
            "169.254.169.254",
            "100.64.1.2",
            "[::1]",
            "[::ffff:127.0.0.1]",
            "[2002:7f00:0001::1]",
        ] {
            let url = web_url(&format!("http://{address}/"))?;
            let ip: IpAddr = url.host_str().unwrap().trim_matches(['[', ']']).parse()?;
            assert!(!public(ip), "{address}");
        }
        assert!(public("1.1.1.1".parse()?));
        for address in ["198.18.1.103", "2001:2::18b"] {
            let ip = address.parse()?;
            assert!(synthetic(ip));
            assert!(!public(ip));
        }
        assert!(!synthetic("192.168.1.1".parse()?));
        assert!(web_url("https://user@example.org").is_err());
        let html = "<title>资料</title><body><nav>菜单</nav><main><p>项目 &amp; <b>证</b>据</p><script>无关</script><p>结论</p></main></body>";
        let (title, text, truncated, script_page) = page_text(html, true, false, true);
        assert_eq!(
            (title.as_str(), text.as_str(), truncated),
            ("资料", "项目 & 证据 结论", false)
        );
        assert_eq!(page_text(html, true, true, true).1, "项目 & 证据\n结论");
        assert!(!script_page);
        let shell = "<main></main><script type='module' src='/app.js'></script>";
        assert!(page_text(shell, true, false, true).3);
        assert!(!page_text(shell, true, false, false).3);
        assert!(!page_text("<script type='application/ld+json'>{}</script>", true, false, true).3);
        Ok(())
    }

    #[test]
    fn date_search_passes_exact_bounds_and_keeps_only_in_range_or_undated_hits() -> Result<()> {
        let recent = Freshness::Days { days: 3 }.range("2024-03-01".parse()?)?;
        assert_eq!(recent.from.to_string(), "2024-02-28");
        assert!(serde_json::from_value::<Freshness>(json!({
            "days":7, "from":"2024-02-28", "through":"2024-03-01"
        })).is_err());

        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async {
            let (output, _) = lookup_with_search(
                json!({"query":"storage & files","freshness":{"from":"2024-02-28","through":"2024-03-01"}}),
                None, false, false,
                async |query, range| {
                    let url = search_url(query, range)?;
                    assert!(url.query_pairs().any(|(name, value)| name == "q" && value == "storage & files"));
                    assert!(url.query_pairs().any(|(name, value)| name == "freshness" && value == "2024-02-28to2024-03-01"));
                    let hits: Vec<SearchHit> = serde_json::from_value(json!([
                        {"title":"Outside","url":"https://example.org/out","page_age":"2024-02-27T20:05:00"},
                        {"title":"Inside","url":"https://example.org/in","page_age":"2024-02-29T20:05:00"},
                        {"title":"Unknown","url":"https://example.org/unknown"}
                    ]))?;
                    Ok(format_results(query, hits, range))
                },
            ).await?;
            assert_eq!(output["freshness"], json!({"from":"2024-02-28","through":"2024-03-01"}));
            assert_eq!(output["results"].as_array().unwrap().len(), 2);
            assert_eq!(output["results"][0]["indexed_date"], "2024-02-29");
            assert!(output["results"][1]["indexed_date"].is_null());
            assert!(lookup(json!({"url":"https://example.org","freshness":{"days":7}}), None).await.is_err());
            assert!(lookup(json!({"query":"release","freshness":{"from":"2024-03-02","through":"2024-03-01"}}), None).await.is_err());
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn chromium_recovers_the_body_of_an_empty_script_page() -> Result<()> {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };

        async fn captured_response(status: &str, headers: &str, html: &str) -> Result<Response> {
            let listener = TcpListener::bind("127.0.0.1:0").await?;
            let address = listener.local_addr()?;
            let packet = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n{headers}\r\n{html}",
                html.len()
            );
            let serve = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await?;
                let mut request = [0; 1024];
                socket.read(&mut request).await?;
                socket.write_all(packet.as_bytes()).await
            });
            let response = client().build()?.get(format!("http://{address}/")).send().await?;
            serve.await??;
            Ok(response)
        }

        let directory = std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser = std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?
            .with_fallback_on_empty_html(true);
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(20), async {
            // Exercise the same response-processing path as public HTTP without using a live site.
            let url = public_url("https://render-fixture.example.org/")?;
            let dynamic = r#"<!doctype html><meta charset="utf-8"><link rel="icon" href="data:,">
                <title>Fixture</title><main id="main"></main>
                <script>document.getElementById('main').textContent = 'Text from JavaScript';</script>"#;
            let static_html = dynamic.replace(r#"<main id="main"></main>"#, r#"<main id="main">Text from HTTP</main>"#);
            let response = captured_response("200 OK", "", &static_html).await?;
            let (plain, preview) = read_response(url.clone(), response, true, Some(&renderer), true).await?;
            assert_eq!(plain["text"], "Text from HTTP");
            assert!(plain.get("rendered").is_none() && preview.is_none());

            let response = captured_response("200 OK", "", dynamic).await?;
            let (page, preview) = read_response(url.clone(), response, true, Some(&renderer), true).await?;
            assert_eq!(page["text"], "Text from JavaScript");
            assert_eq!(page["url"], url.as_str());
            assert_eq!(page["rendered"], true);
            render::decode_screenshot(&preview.context("缺少浏览器截图")?)?;

            let response = captured_response("200 OK", "", dynamic).await?;
            let (text_only, preview) = read_response(url.clone(), response, false, Some(&renderer), false).await?;
            assert_eq!(text_only["text"], page["text"]);
            assert_eq!(text_only["rendered"], true);
            assert_eq!(text_only["snapshot_available"], false);
            assert!(preview.is_none());

            let response = captured_response("200 OK", "Content-Security-Policy: script-src 'none'\r\n", dynamic).await?;
            let error = read_response(url.clone(), response, true, Some(&renderer), true).await.unwrap_err();
            assert!(format!("{error:#}").contains("渲染后的网页没有可读取的正文"));

            let response = captured_response("403 Forbidden", "", dynamic).await?;
            let error = read_response(url, response, true, Some(&renderer), true).await.unwrap_err();
            assert!(error.to_string().contains("HTTP 403"));
            Ok(())
            }).await?
        })
    }
}
