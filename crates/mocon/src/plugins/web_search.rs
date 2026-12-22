use super::mcp::McpServer;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
use url::Url;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    endpoint: String,
    bearer_token_env: Option<String>,
}

pub(super) fn load_parallel(path: &Path) -> Result<McpServer> {
    let bytes = super::plugin_file(&path.join("parallel-search.toml"), 4 * 1024)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "parallel-search",
        "不支持的 Parallel Search 清单"
    );
    McpServer::parallel_search(&manifest.endpoint, manifest.bearer_token_env)
}

pub(crate) fn available(server: Option<&McpServer>) -> bool {
    server.map_or_else(
        web_query::search_available,
        McpServer::has_search_credentials,
    )
}

pub(crate) fn supports_freshness(server: Option<&McpServer>) -> bool {
    server.is_none() || server.is_some_and(McpServer::is_stdio) && web_query::search_available()
}

#[derive(Deserialize)]
struct SearchResults {
    results: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    title: String,
    url: String,
    #[serde(default)]
    excerpts: Vec<String>,
    #[serde(default)]
    snippet: String,
}

pub(crate) async fn lookup(
    server: Option<&McpServer>,
    args: Value,
    renderer: Option<&web_query::Renderer>,
    lines: bool,
    snapshot: bool,
) -> Result<(Value, Option<String>)> {
    if let Some(server) = server.filter(|server| server.is_stdio())
        && args["render"] != true
    {
        // DRJ owns the normal search/read path. Date filtering is still served
        // by the local reader when a Brave key is configured because DRJ does
        // not expose that filter in its structured search contract.
        if args["freshness"].is_null() {
            return lookup_drj(server, args).await;
        }
        return web_query::lookup_with_lines(args, renderer, lines, snapshot).await;
    }
    let Some(server) = server else {
        return web_query::lookup_with_lines(args, renderer, lines, snapshot).await;
    };
    // ponytail: DRJ is local stdio and Parallel is HTTP. Give backends explicit
    // kinds if another provider shares either transport.
    let drj = server.is_stdio();
    let provider = if drj { "drj" } else { "parallel" };
    web_query::lookup_with_search(args, renderer, lines, snapshot, async |query, dates| {
        ensure!(dates.is_none(), "当前 Parallel 网页搜索不支持此日期筛选");
        let arguments = if drj {
            json!({"query":query, "limit":6})
        } else {
            json!({"objective":query, "search_queries":[query]})
        };
        let mut session = server
            .connect(Duration::from_secs(18))
            .await
            .with_context(|| format!("无法连接网页搜索后端 {provider}"))?;
        let response = session
            .call_object("web_search", &arguments, Duration::from_secs(18))
            .await
            .with_context(|| format!("{provider} 网页搜索失败"))?;
        search_output(query, provider, response)
    })
    .await
}

async fn lookup_drj(server: &McpServer, args: Value) -> Result<(Value, Option<String>)> {
    ensure!(args["freshness"].is_null(), "DRJ 网页搜索暂不支持日期筛选");
    let (query, url) = drj_request(&args)?;
    let mut session = server
        .connect(Duration::from_secs(18))
        .await
        .context("无法连接 DRJ 网页检索后端")?;
    if let Some(query) = query {
        let arguments = json!({"query": query, "limit": 6});
        let response = session
            .call_object("web_search", &arguments, Duration::from_secs(18))
            .await
            .context("DRJ 网页搜索失败")?;
        return Ok((search_output(&query, "drj", response)?, None));
    }
    let url = url.context("网页检索缺少有效 URL")?;
    let arguments = json!({"url": url.as_str()});
    let response = session
        .call_object("web_read", &arguments, Duration::from_secs(18))
        .await
        .context("DRJ 网页读取失败")?;
    Ok((drj_page_output(url.as_str(), response)?, None))
}

fn drj_request(args: &Value) -> Result<(Option<String>, Option<Url>)> {
    let object = args.as_object().context("网页检索参数必须是 JSON 对象")?;
    ensure!(
        object
            .keys()
            .all(|key| matches!(key.as_str(), "query" | "url" | "render" | "freshness")),
        "网页检索参数包含未知字段"
    );
    ensure!(
        args["render"].is_null() || args["render"] == false,
        "DRJ 网页检索不支持 render"
    );
    let query = args["query"]
        .as_str()
        .map(str::trim)
        .filter(|query| !query.is_empty());
    if let Some(query) = query {
        ensure!(
            (1..=400).contains(&query.chars().count()),
            "搜索词长度必须在 1–400 字符之间"
        );
    }
    let url = args["url"]
        .as_str()
        .map(web_query::public_url)
        .transpose()?;
    ensure!(
        query.is_some() ^ url.is_some(),
        "请提供 query 或 url 中的一项"
    );
    Ok((query.map(str::to_owned), url))
}

fn drj_page_output(requested: &str, response: Value) -> Result<Value> {
    ensure!(
        response["status"] == "ok",
        "DRJ 没有返回可核对的网页正文：{}",
        response["reason"].as_str().unwrap_or("unavailable")
    );
    let text = response["markdown"]
        .as_str()
        .or_else(|| response["text"].as_str())
        .context("DRJ 网页读取缺少正文")?;
    ensure!(!text.trim().is_empty(), "DRJ 网页读取返回空正文");
    let url = response["citation_url"]
        .as_str()
        .or_else(|| response["url"].as_str())
        .unwrap_or(requested);
    let mut page = json!({
        "kind": "page",
        "provider": "drj",
        "url": url,
        "title": response["title"].as_str().unwrap_or_default(),
        "text": text,
        "truncated": response["truncated"].as_bool().unwrap_or(false),
        "rendered": false,
        "citation_url": url,
    });
    for key in [
        "source_id",
        "sha256",
        "retrieved_at",
        "published_at",
        "canonical_url",
        "content_type",
        "method",
        "content_truncated",
        "pdf",
        "next_offset",
        "attempts",
        "host_read",
    ] {
        if !response[key].is_null() {
            page[key] = response[key].clone();
        }
    }
    Ok(page)
}

fn search_output(query: &str, provider: &str, response: Value) -> Result<Value> {
    ensure!(
        provider != "drj" || response["status"] != "unavailable",
        "DRJ 搜索来源暂不可用"
    );
    let response: SearchResults = serde_json::from_value(response)
        .with_context(|| format!("{provider} 返回了无法解析的结果"))?;
    let mut output = web_query::search_output(
        query,
        response
            .results
            .into_iter()
            .map(|hit| web_query::SearchHit {
                title: hit.title,
                url: hit.url,
                description: if provider == "drj" {
                    hit.snippet
                } else {
                    hit.excerpts.join("\n\n")
                },
                page_age: None,
            }),
    );
    output["provider"] = json!(provider);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drj_results_are_public_search_snippets() -> Result<()> {
        let hit = json!({"title":"Example", "url":"https://example.org/", "snippet":"A lead"});
        let output = search_output(
            "example",
            "drj",
            json!({
                "status":"partial", "results":[hit.clone(), hit, {"title":"Local", "url":"http://127.0.0.1/"}],
                "host_search":{"grounded_answer":{"text":"Unverified"}}
            }),
        )?;
        assert_eq!(
            output,
            json!({"kind":"search", "provider":"drj", "query":"example", "results":[hit]})
        );
        assert!(
            search_output(
                "example",
                "drj",
                json!({"status":"unavailable", "results":[]})
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn drj_read_results_use_the_shared_page_shape() -> Result<()> {
        let page = drj_page_output(
            "https://example.org/",
            json!({
                "status":"ok", "citation_url":"https://example.org/",
                "title":"Example", "markdown":"正文", "source_id":"a1",
                "retrieved_at":"2026-12-08T00:00:00Z"
            }),
        )?;
        assert_eq!(page["kind"], "page");
        assert_eq!(page["text"], "正文");
        assert_eq!(page["source_id"], "a1");
        assert!(
            drj_page_output(
                "https://example.org/",
                json!({"status":"unavailable","reason":"timeout"})
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn drj_requests_validate_the_shared_public_web_contract() -> Result<()> {
        let (query, url) = drj_request(&json!({"query":"rust"}))?;
        assert_eq!(query.as_deref(), Some("rust"));
        assert!(url.is_none());

        let (query, url) = drj_request(&json!({"url":"https://example.org/"}))?;
        assert!(query.is_none());
        assert_eq!(url.as_ref().map(Url::as_str), Some("https://example.org/"));
        assert!(drj_request(&json!({"query":"rust", "url":"https://example.org/"})).is_err());
        assert!(drj_request(&json!({"query":"rust", "extra":true})).is_err());
        assert!(drj_request(&json!({"url":"http://127.0.0.1/"})).is_err());
        Ok(())
    }
}
