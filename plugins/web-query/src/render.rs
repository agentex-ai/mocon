use super::{MAX_BODY, WebAcceptance, fetch_public, read_body, short_page_text, web_url};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Method, StatusCode, header};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    path::PathBuf,
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    process::Command,
};
use url::Url;

const SCRIPT: &str = include_str!("render.mjs");
const VERIFY_SOURCE: &str = include_str!("verify-source.mjs");
const MAX_SCREENSHOT: usize = 128 * 1024;

#[derive(Clone, Debug)]
pub struct Renderer {
    directory: PathBuf,
    browser: PathBuf,
    node: PathBuf,
    fallback_on_empty_html: bool,
}

impl Hash for Renderer {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.directory.hash(state);
        self.browser.hash(state);
        self.node.hash(state);
        if self.fallback_on_empty_html {
            "fallback-on-empty-html-v1".hash(state);
        }
    }
}

#[derive(Clone, Copy)]
pub enum PageAction<'a> {
    OpenLink(&'a str),
    Expand(&'a str),
}

pub struct PageObservation {
    pub start: Url,
    pub end: Url,
    pub title: String,
    pub text: String,
    pub truncated: bool,
    pub screenshot: Vec<u8>,
}

pub struct PageImage {
    pub page: Url,
    pub source: Url,
    pub bytes: Vec<u8>,
}

struct Page {
    url: Url,
    start: Option<String>,
    title: String,
    text: String,
    screenshot: Option<String>,
    accessibility: Option<Value>,
    forms: Option<Value>,
    image: Option<PageImage>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Message {
    Request {
        id: u32,
        method: String,
        url: String,
        origin: Option<String>,
        document: bool,
        #[serde(default)]
        image: bool,
    },
    Result {
        url: String,
        start: Option<String>,
        title: String,
        text: String,
        screenshot: Option<String>,
        accessibility: Option<Value>,
        forms: Option<Value>,
        image_source: Option<String>,
    },
    Error {
        message: String,
    },
}

impl Renderer {
    pub fn new(directory: PathBuf, browser: PathBuf, node: PathBuf) -> Result<Self> {
        ensure!(
            browser.is_absolute() && browser.is_file(),
            "请为网页渲染插件填写 Chromium 浏览器的可执行文件绝对路径"
        );
        ensure!(
            directory
                .join("node_modules/playwright-core/package.json")
                .is_file(),
            "请在网页渲染插件目录安装 playwright-core"
        );
        Ok(Self {
            directory,
            browser,
            node,
            fallback_on_empty_html: false,
            })
    }

    pub fn with_fallback_on_empty_html(mut self, enabled: bool) -> Self {
        self.fallback_on_empty_html = enabled;
        self
    }

    pub fn fallback_on_empty_html(&self) -> bool {
        self.fallback_on_empty_html
    }

    pub(super) async fn read(
        &self, url: Url, lines: bool, snapshot: bool,
    ) -> Result<(Value, Option<String>)> {
        self.read_page(url, lines, None, snapshot).await
    }

    pub(super) async fn read_document(
        &self,
        url: Url,
        lines: bool,
        headers: Vec<Value>,
        body: Vec<u8>,
        snapshot: bool,
    ) -> Result<(Value, Option<String>)> {
        self.read_page(url, lines, Some((headers, body)), snapshot).await
    }

    async fn read_page(
        &self,
        url: Url,
        lines: bool,
        document: Option<(Vec<Value>, Vec<u8>)>,
        snapshot: bool,
    ) -> Result<(Value, Option<String>)> {
        let args: &[&str] = if snapshot { &[] } else { &["text-only"] };
        let page = self.render_with_document(url, args, document).await?;
        let (text, truncated) = short_page_text(&page.text, lines);
        ensure!(!text.is_empty(), "渲染后的网页没有可读取的正文");
        let mut output = json!({"kind":"page", "url":page.url.as_str(), "title":page.title,
            "text":text, "truncated":truncated, "rendered":true});
        if !snapshot {
            output["snapshot_available"] = json!(false);
            return Ok((output, None));
        }
        let screenshot = page.screenshot.context("浏览器未返回网页截图")?;
        decode_screenshot(&screenshot)?;
        Ok((output, Some(screenshot)))
    }

    pub async fn screenshot(&self, address: &str) -> Result<Vec<u8>> {
        let url = browser_address(address)?;
        let page = tokio::time::timeout(Duration::from_secs(18), self.render(url, &[]))
            .await
            .context("网页截图超时")??;
        decode_screenshot(&page.screenshot.context("浏览器未返回网页截图")?)
    }

    pub async fn accessibility(&self, address: &str) -> Result<(Value, Option<String>)> {
        let url = super::public_url(address)?;
        let page = tokio::time::timeout(
            Duration::from_secs(18),
            self.render(url, &["accessibility"]),
        )
        .await
        .context("网页无障碍检查超时")??;
        let report = page.accessibility.context("浏览器未返回无障碍检查结果")?;
        if let Some(screenshot) = &page.screenshot {
            decode_screenshot(screenshot)?;
        }
        Ok((
            json!({"url": page.url.as_str(), "title": page.title, "accessibility": report,
                "snapshot_available": page.screenshot.is_some()}),
            page.screenshot,
        ))
    }

    pub async fn observe_action(
        &self,
        address: &str,
        action: PageAction<'_>,
        expected: Option<&str>,
    ) -> Result<PageObservation> {
        let (mode, label) = match action {
            PageAction::OpenLink(label) => ("open-link", label),
            PageAction::Expand(label) => ("expand", label),
        };
        let args = [mode, label, expected.unwrap_or_default()];
        let page = tokio::time::timeout(
            Duration::from_secs(30),
            self.render(browser_address(address)?, &args),
        )
        .await
        .context("网页操作超时")??;
        let (text, truncated) = short_page_text(&page.text, false);
        Ok(PageObservation {
            start: browser_address(page.start.as_deref().context("缺少操作前的页面地址")?)?,
            end: browser_address(page.url.as_str())?,
            title: page.title,
            text,
            truncated,
            screenshot: decode_screenshot(&page.screenshot.context("缺少操作后的网页截图")?)?,
        })
    }

    pub async fn extract_image(
        &self,
        address: &str,
        label: &str,
        expected: Option<&str>,
    ) -> Result<PageImage> {
        let page = tokio::time::timeout(
            Duration::from_secs(22),
            self.render(
                browser_address(address)?,
                &["extract-image", label, expected.unwrap_or_default()],
            ),
        )
        .await
        .context("提取网页图片超时")??;
        page.image.context("浏览器未返回指定图片")
    }

    pub async fn form_fields(&self, address: &str) -> Result<Value> {
        let page = tokio::time::timeout(
            Duration::from_secs(18),
            self.render(browser_address(address)?, &["form-fields"]),
        )
        .await
        .context("网页表单检查超时")??;
        let report = page.forms.context("浏览器未返回表单字段")?;
        Ok(json!({"url": page.url.as_str(), "title": page.title, "forms": report}))
    }

    pub async fn verify_source(
        &self,
        name: &str,
        source: &str,
        acceptance: Option<&WebAcceptance<'_>>,
    ) -> Result<()> {
        let kind = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase());
        let kind = match kind.as_deref() {
            Some("html") => "html",
            Some("js") => "js",
            _ => bail!("软件产物需要 .html 或 .js 文件名"),
        };
        ensure!(source.len() <= 24 * 1024, "源码超过 24 KiB");
        self.verify(kind, source, acceptance).await
    }

    pub async fn verify_project(
        &self,
        files: &BTreeMap<&str, String>,
        acceptance: Option<&WebAcceptance<'_>>,
    ) -> Result<()> {
        self.verify("project", files, acceptance).await
    }

    pub async fn verify_local_project(
        &self,
        address: &str,
        acceptance: Option<&WebAcceptance<'_>>,
    ) -> Result<()> {
        let url = Url::parse(address)?;
        let host = url.host_str().unwrap_or_default();
        let id = host
            .strip_prefix("mocon-")
            .and_then(|host| host.strip_suffix(".localhost"));
        ensure!(
            url.scheme() == "http"
                && id.is_some_and(
                    |id| id.len() == 24 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
                )
                && url.port().is_some_and(|port| port != 0)
                && url.username().is_empty()
                && url.password().is_none()
                && url.path() == "/index.html"
                && url.query().is_none()
                && url.fragment().is_none(),
            "网页验收需要 Mocon 本机项目地址"
        );
        self.verify("local-project", url.as_str(), acceptance).await
    }

    async fn verify(
        &self,
        kind: &str,
        source: impl Serialize,
        acceptance: Option<&WebAcceptance<'_>>,
    ) -> Result<()> {
        if let Some(checks) = acceptance {
            ensure!(
                checks.is_script() == (kind == "js"),
                "{}",
                if checks.is_script() {
                    "脚本验收需要 JavaScript 源码（.js）"
                } else {
                    "网页验收需要可操作的 HTML 或网页项目"
                }
            );
        }
        let payload = serde_json::to_vec(&(source, acceptance))?;
        ensure!(payload.len() <= 160 * 1024, "源码验证输入超过 160 KiB");
        let seconds = if acceptance.is_some() { 24 } else { 14 };
        let (success, report) = tokio::time::timeout(
            Duration::from_secs(seconds),
            self.run_offline(kind, &payload, 2048),
        )
        .await
        .context("源码运行验证超时")??;
        let report = std::str::from_utf8(&report)?.trim();
        ensure!(success && report == "ok", "源码运行验证失败：{report}");
        Ok(())
    }

    pub async fn print_pdf(&self, html: &str, limit: usize, timeout: Duration) -> Result<Vec<u8>> {
        ensure!(
            html.len() <= 4 * 1024 * 1024,
            "排版正文过长，请指定部分原页后重试"
        );
        let payload = serde_json::to_vec(&(html, Option::<()>::None))?;
        let (success, output) = tokio::time::timeout(
            timeout.min(Duration::from_secs(25)),
            self.run_offline("pdf", &payload, limit),
        )
        .await
        .context("PDF 排版超时")??;
        if !success {
            let reason = std::str::from_utf8(&output).unwrap_or("浏览器未返回可读的诊断");
            bail!("PDF 排版失败：{}", reason.trim());
        }
        ensure!(output.starts_with(b"%PDF-"), "浏览器未生成有效 PDF");
        Ok(output)
    }

    async fn run_offline(
        &self,
        kind: &str,
        payload: &[u8],
        limit: usize,
    ) -> Result<(bool, Vec<u8>)> {
        let mut child = self
            .command(VERIFY_SOURCE)
            .arg(kind)
            .spawn()
            .context("无法启动离线浏览器")?;
        let mut input = child.stdin.take().context("离线浏览器缺少输入")?;
        input.write_all(payload).await?;
        drop(input);
        let mut output = Vec::new();
        child
            .stdout
            .take()
            .context("离线浏览器缺少输出")?
            .take(limit as u64 + 1)
            .read_to_end(&mut output)
            .await?;
        ensure!(output.len() <= limit, "离线浏览器结果超过处理预算");
        Ok((child.wait().await?.success(), output))
    }

    fn command(&self, script: &str) -> Command {
        let mut command = Command::new(&self.node);
        command
            .current_dir(&self.directory)
            .args(["--input-type=module", "--eval", script, "--"])
            .arg(&self.browser)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .env_clear();
        for key in [
            "PATH",
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "LOCALAPPDATA",
            "HOME",
            "TMPDIR",
        ] {
            if let Some(value) = std::env::var_os(key) {
                command.env(key, value);
            }
        }
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        command
    }

    async fn render(&self, url: Url, args: &[&str]) -> Result<Page> {
        self.render_with_document(url, args, None).await
    }

    async fn render_with_document(
        &self,
        address: Url,
        args: &[&str],
        mut initial_document: Option<(Vec<Value>, Vec<u8>)>,
    ) -> Result<Page> {
        browser_url(address.clone())?;
        let mut command = self.command(SCRIPT);
        command.arg(address.as_str()).args(args);
        let mut child = command.spawn().context("无法启动网页渲染插件")?;
        let mut input = child.stdin.take();
        ensure!(input.is_some(), "网页渲染插件缺少输入");
        let mut output = BufReader::new(child.stdout.take().context("网页渲染插件缺少输出")?);
        let pages = if args.first() == Some(&"open-link") {
            2
        } else {
            1
        };
        let mut remaining = pages * 10 * MAX_BODY;
        let mut requests = 0;
        let extracting = args.first() == Some(&"extract-image");
        let mut images: BTreeMap<Url, Option<ImageResource>> = BTreeMap::new();
        loop {
            let mut line = Vec::new();
            (&mut output)
                .take(256 * 1024)
                .read_until(b'\n', &mut line)
                .await?;
            ensure!(line.ends_with(b"\n"), "网页渲染插件未返回完整结果");
            match serde_json::from_slice::<Message>(&line).context("网页渲染插件返回无效数据")?
            {
                Message::Request {
                    id,
                    method,
                    url,
                    origin,
                    document,
                    image,
                } => {
                    let Some(writer) = input.as_mut() else {
                        continue;
                    };
                    requests += 1;
                    let response = if requests <= pages * 32
                        && document && method == "GET" && url == address.as_str()
                        && let Some((headers, body)) =
                            initial_document.take().filter(|(_, body)| body.len() <= remaining)
                    {
                        remaining -= body.len();
                        Some(Resource {
                            url: address.clone(),
                            status: StatusCode::OK,
                            headers,
                            body,
                            redirect: None,
                            identity_encoding: true,
                        })
                    } else if requests <= pages * 32 && remaining > 0 {
                        tokio::time::timeout(
                            Duration::from_secs(3),
                            resource(
                                &method,
                                &url,
                                origin.as_deref(),
                                document,
                                &mut remaining,
                            ),
                        )
                        .await
                        .ok()
                        .and_then(Result::ok)
                    } else {
                        None
                    };
                    let response = response.map(|resource| {
                        let reply = resource.reply();
                        if extracting && image && method == "GET" {
                            let (url, asset) = resource.image();
                            match images.entry(url) {
                                std::collections::btree_map::Entry::Vacant(entry) => {
                                    entry.insert(asset);
                                }
                                std::collections::btree_map::Entry::Occupied(mut entry) => {
                                    if entry.get() != &asset {
                                        entry.insert(None);
                                    }
                                }
                            }
                        }
                        reply
                    });
                    let mut reply = serde_json::to_vec(&json!({"id": id, "response": response}))?;
                    reply.push(b'\n');
                    if writer.write_all(&reply).await.is_err() {
                        // The browser can finish while a resource is in flight. Read its terminal message.
                        input = None;
                    }
                }
                Message::Result {
                    url,
                    start,
                    title,
                    text,
                    screenshot,
                    accessibility,
                    forms,
                    image_source,
                } => {
                    let mut location = browser_url(web_url(&url)?)?;
                    location.set_fragment(url.split_once('#').map(|(_, value)| value));
                    let image = if extracting {
                        let source = image_source.context("网页没有可提取的图片来源")?;
                        Some(selected_image(location.clone(), &source, images)?)
                    } else {
                        None
                    };
                    return Ok(Page {
                        url: location,
                        start,
                        title: title.chars().take(200).collect(),
                        text,
                        screenshot,
                        accessibility,
                        forms,
                        image,
                    });
                }
                Message::Error { message } => bail!("{message}"),
            }
        }
    }
}

fn browser_address(address: &str) -> Result<Url> {
    let mut url = super::public_url(address)?;
    url.set_fragment(address.split_once('#').map(|(_, fragment)| fragment));
    Ok(url)
}

pub fn decode_screenshot(encoded: &str) -> Result<Vec<u8>> {
    ensure!(
        encoded.len() <= MAX_SCREENSHOT.div_ceil(3) * 4,
        "网页截图超过预览预算"
    );
    let jpeg = STANDARD.decode(encoded).context("网页截图格式无效")?;
    ensure!(
        jpeg.len() <= MAX_SCREENSHOT && jpeg.starts_with(&[0xff, 0xd8, 0xff]),
        "网页截图必须为 128 KiB 以内的 JPEG"
    );
    Ok(jpeg)
}

fn browser_url(url: Url) -> Result<Url> {
    ensure!(url.port().is_none(), "网页渲染仅允许 HTTP(S) 默认端口");
    Ok(url)
}

#[derive(PartialEq)]
enum ImageResource {
    Redirect(Url),
    File(Vec<u8>),
}

fn selected_image(
    page: Url,
    source: &str,
    mut images: BTreeMap<Url, Option<ImageResource>>,
) -> Result<PageImage> {
    let mut source = super::public_url(source).context("图片来源必须是公开的 HTTP(S) 地址")?;
    loop {
        match images.remove(&source).flatten() {
            Some(ImageResource::Redirect(next)) => source = next,
            Some(ImageResource::File(bytes)) => {
                return Ok(PageImage {
                    page,
                    source,
                    bytes,
                });
            }
            None => bail!("无法核对浏览器加载的图片原件"),
        }
    }
}

struct Resource {
    url: Url,
    status: StatusCode,
    headers: Vec<Value>,
    body: Vec<u8>,
    redirect: Option<Url>,
    identity_encoding: bool,
}

impl Resource {
    fn reply(&self) -> Value {
        json!({"status":self.status.as_u16(), "headers":self.headers, "body":STANDARD.encode(&self.body)})
    }

    fn image(self) -> (Url, Option<ImageResource>) {
        let image = if let Some(next) = self.redirect {
            Some(ImageResource::Redirect(next))
        } else if self.status == StatusCode::OK && self.identity_encoding && !self.body.is_empty() {
            Some(ImageResource::File(self.body))
        } else {
            None
        };
        (self.url, image)
    }
}

async fn resource(
    method: &str,
    url: &str,
    origin: Option<&str>,
    document: bool,
    remaining: &mut usize,
) -> Result<Resource> {
    let method = match method {
        "GET" => Method::GET,
        "HEAD" => Method::HEAD,
        _ => bail!("网页渲染只读取公开资源"),
    };
    let url = browser_url(web_url(url)?)?;
    let mut response = fetch_public(url.clone(), method.clone(), origin).await?;
    let status = response.status();
    let redirect = if status.is_redirection()
        && let Some(location) = response.headers().get(header::LOCATION)
    {
        Some(browser_url(web_url(
            url.join(location.to_str()?)?.as_str(),
        )?)?)
    } else {
        None
    };
    let identity_encoding = response
        .headers()
        .get(header::CONTENT_ENCODING)
        .is_none_or(|value| value.as_bytes().eq_ignore_ascii_case(b"identity"));
    let content = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    if document && status.is_success() {
        ensure!(
            content
                .and_then(|value| value.split(';').next())
                .is_some_and(|value| matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "text/html" | "application/xhtml+xml"
                )),
            "网页渲染仅支持 HTML"
        );
    }
    let headers = resource_headers(response.headers());
    let body = if method == Method::HEAD || status.is_redirection() {
        Vec::new()
    } else {
        read_body(&mut response, MAX_BODY.min(*remaining)).await?
    };
    *remaining -= body.len();
    Ok(Resource {
        url,
        status,
        headers,
        body,
        redirect,
        identity_encoding,
    })
}

pub(super) fn resource_headers(headers: &header::HeaderMap) -> Vec<Value> {
    [
        "location",
        "content-type",
        "content-encoding",
        "access-control-allow-origin",
        "access-control-expose-headers",
        "content-security-policy",
        "x-content-type-options",
    ]
    .into_iter()
    .filter_map(|name| Some((name, headers.get(name)?.to_str().ok()?.to_owned())))
    .map(|(name, value)| json!({"name": name, "value": value}))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn chromium_reports_accessible_names_from_the_rendered_main_frame() -> Result<()> {
        let directory =
            std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser =
            std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            tokio::time::timeout(Duration::from_secs(18), async {
                const URL: &str = "https://example.org/";
                let mut child = renderer.command(SCRIPT).args([URL, "accessibility"]).spawn()?;
                let mut input = child.stdin.take().context("缺少渲染输入")?;
                let mut output = BufReader::new(child.stdout.take().context("缺少渲染输出")?).lines();
                let request: Value = serde_json::from_str(&output.next_line().await?.context("缺少页面请求")?)?;
                assert_eq!(request["url"], URL);
                assert_eq!(request["method"], "GET");
                // Serve fixed HTML through the renderer's resource protocol so the browser needs no network.
                let html = r#"<!doctype html><html lang="en"><head><title>Fixture</title></head><body>
                    <nav><a href="/next">Next</a></nav><main><h1>Workbench</h1><h3>Options</h3>
                    <button id="unnamed"><span aria-hidden="true">+</span></button>
                    <button id="explicit" aria-label="Add task">+</button><button hidden></button>
                    <label for="query">Search</label><input id="query"><button id="dynamic"></button>
                    <script>document.getElementById('dynamic').setAttribute('aria-label', 'Loaded');</script>
                    </main></body></html>"#;
                let reply = json!({"id": request["id"], "response": {
                    "status": 200, "headers": [{"name":"content-type", "value":"text/html; charset=utf-8"}],
                    "body": STANDARD.encode(html)
                }});
                input.write_all(format!("{reply}\n").as_bytes()).await?;
                let result: Value = serde_json::from_str(&output.next_line().await?.context("缺少检查结果")?)?;
                assert_eq!(result["kind"], "result", "{result}");
                let report = &result["accessibility"];
                assert_eq!(report["partial"], false, "{report}");
                assert_eq!(report["main_landmarks"], 1);
                assert_eq!(report["navigation_landmarks"], 1);
                assert_eq!(report["headings"], json!([{"level":1,"name":"Workbench"},{"level":3,"name":"Options"}]));
                assert_eq!(report["unnamed_control_count"], 1, "{report}");
                assert_eq!(report["unnamed_controls"], json!([{"role":"button","tag":"button","id":"unnamed"}]));
                assert_eq!(result["text"], "");
                decode_screenshot(result["screenshot"].as_str().context("缺少检查截图")?)?;
                drop(input);
                assert!(child.wait().await?.success());
                Ok(())
            }).await?
        })
    }

    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn chromium_reads_form_fields_and_keeps_current_values_out_of_the_report() -> Result<()> {
        let directory =
            std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser =
            std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async { tokio::time::timeout(Duration::from_secs(18), async {
            const URL: &str = "https://example.org/";
            let mut child = renderer.command(SCRIPT).args([URL, "form-fields"]).spawn()?;
            let mut input = child.stdin.take().context("缺少渲染输入")?;
            let mut output = BufReader::new(child.stdout.take().context("缺少渲染输出")?).lines();
            let request: Value = serde_json::from_str(&output.next_line().await?.context("缺少页面请求")?)?;
            assert_eq!(request["url"], URL);
            assert_eq!(request["method"], "GET");
            let html = r#"<!doctype html><meta charset="utf-8"><title>Contact form</title>
                <form id="application"><label for="email">电子邮箱</label>
                <input id="email" name="contact" autocomplete="section-delivery email" required value="PRIVATE_EMAIL">
                <input type="hidden" name="csrf" value="PRIVATE_TOKEN">
                <input id="css-hidden" style="display:none" value="PRIVATE_HIDDEN">
                <label>Notes<textarea id="notes" readonly>PRIVATE_NOTE</textarea></label>
                <fieldset disabled><legend>Optional</legend><label for="tier">Tier</label>
                <select id="tier"><option value="PRIVATE_OPTION">Standard</option><option disabled>Archived</option></select>
                </fieldset></form><input id="password" type="password" form="application" value="PRIVATE_PASSWORD">
                <script>
                  document.getElementById('password').setAttribute('aria-label', 'Access key');
                  document.querySelectorAll = () => { throw new Error('inspect in isolated world'); };
                </script>"#;
            let reply = json!({"id": request["id"], "response": {
                "status":200, "headers":[{"name":"content-type","value":"text/html; charset=utf-8"}],
                "body":STANDARD.encode(html)
            }});
            input.write_all(format!("{reply}\n").as_bytes()).await?;
            let raw = output.next_line().await?.context("缺少表单报告")?;
            assert!(!raw.contains("PRIVATE_"), "{raw}");
            let result: Value = serde_json::from_str(&raw)?;
            assert_eq!(result["kind"], "result", "{result}");
            assert!(result.get("screenshot").is_none());
            assert_eq!(result["text"], "");
            assert_eq!(result["forms"]["form_count"], 1);
            assert_eq!(result["forms"]["field_count"], 4);
            let fields = result["forms"]["fields"].as_array().unwrap();
            assert_eq!(fields[0]["label"], "电子邮箱");
            assert_eq!(fields[0]["purpose"], "email");
            assert_eq!(fields[0]["purpose_source"], "autocomplete");
            assert_eq!(fields[0]["required"], true);
            assert_eq!(fields[1]["label"], "Notes");
            assert_eq!(fields[1]["readonly"], true);
            assert_eq!(fields[2]["disabled"], true);
            assert_eq!(fields[2]["options"], json!([{"label":"Standard","disabled":true},{"label":"Archived","disabled":true}]));
            assert_eq!(fields[3]["label"], "Access key");
            assert_eq!(fields[3]["form"], 1);
            assert_eq!(fields[3]["purpose"], "password");
            drop(input);
            assert!(child.wait().await?.success());
            Ok(())
        }).await? })
    }

    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn browser_actions_observe_the_loaded_link_and_expanded_details() -> Result<()> {
        let directory =
            std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser =
            std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async { tokio::time::timeout(Duration::from_secs(35), async {
            const START: &str = "https://example.org/";
            const GUIDE: &str = "https://example.org/guide";
            const ENTRY: &str = r#"<main><a href="/guide">Read guide</a>
                <details><summary><span>Application FAQ</span></summary><p>Submit the form.</p></details></main>"#;
            const DESTINATION: &str = "<main><h1>Guide contents</h1></main>";
            for (mode, label, expected, end) in [
                ("open-link", "Read guide", "Guide contents", Some(GUIDE)),
                ("expand", "Application FAQ", "Submit the form.", Some(START)),
                ("expand", "Application FAQ", "Different words", None),
            ] {
                let mut child = renderer.command(SCRIPT).args([START, mode, label, expected]).spawn()?;
                let mut input = child.stdin.take().context("缺少操作输入")?;
                let mut output = BufReader::new(child.stdout.take().context("缺少操作输出")?).lines();
                let observation = loop {
                    let value: Value = serde_json::from_str(&output.next_line().await?.context("缺少操作结果")?)?;
                    if value["kind"] != "request" {
                        break value;
                    }
                    let body = match value["url"].as_str() {
                        Some(START) => Some(ENTRY),
                        Some(GUIDE) => Some(DESTINATION),
                        _ => None,
                    };
                    let response = body.map(|body| json!({
                        "status": 200,
                        "headers": [{"name":"content-type","value":"text/html; charset=utf-8"}],
                        "body": STANDARD.encode(body),
                    }));
                    let reply = json!({"id":value["id"], "response":response});
                    input.write_all(format!("{reply}\n").as_bytes()).await?;
                };
                if let Some(end) = end {
                    assert_eq!(observation["kind"], "result", "{observation}");
                    assert_eq!(observation["start"], START);
                    assert_eq!(observation["url"], end);
                    assert!(observation["text"].as_str().unwrap_or_default().contains(expected));
                    decode_screenshot(observation["screenshot"].as_str().context("缺少操作截图")?)?;
                } else {
                    assert_eq!(observation["kind"], "error", "{observation}");
                    assert!(observation["message"].as_str().unwrap_or_default().contains("未看到指定文字"));
                }
                drop(input);
                child.wait().await?;
            }
            Ok(())
        }).await? })
    }

    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn offline_browser_verifies_runnable_source() -> Result<()> {
        let directory =
            std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser =
            std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            renderer
                .verify_source("page.html", "<main>Ready</main>", None)
                .await?;
            renderer
                .verify_source("total.js", "console.log(2 + 3)", None)
                .await?;
            let script = WebAcceptance::parse(
                "验收：调用「total」传入「[[2,3], 6]」，应返回「{\"total\":11,\"count\":2}」\n验收：调用「total」传入「[[], 0]」，应返回「{\"total\":0,\"count\":0}」",
            )?.context("缺少脚本验收")?;
            let correct = "async function total(values, fee) { return {count: values.length, total: values.reduce((a,b)=>a+b,0)+fee}; }";
            renderer.verify_source("total.js", correct, Some(&script)).await?;
            let constant = "function total() { return {total: 11, count: 2}; }";
            let error = renderer.verify_source("total.js", constant, Some(&script)).await.unwrap_err();
            assert!(error.to_string().contains("第 2 条脚本验收") && error.to_string().contains("实际返回"), "{error}");
            let error = renderer.verify_source("total.html", "<main>完成</main>", Some(&script)).await.unwrap_err();
            assert!(error.to_string().contains("（.js）"), "{error}");
            let builtin = WebAcceptance::parse("验收：调用「String」传入「[2]」，应返回「\"2\"」")?
                .context("缺少内置函数用例")?;
            let error = renderer.verify_source("total.js", "console.log('2')", Some(&builtin)).await.unwrap_err();
            assert!(error.to_string().contains("需要公开自定义函数"), "{error}");
            let invalid_json = WebAcceptance::parse("验收：调用「value」传入「[]」，应返回「null」")?
                .context("缺少 null 用例")?;
            let error = renderer.verify_source("total.js", "function value(){ return NaN; }", Some(&invalid_json)).await.unwrap_err();
            assert!(error.to_string().contains("可序列化的 JSON"), "{error}");
            assert!(
                renderer
                    .verify_source("broken.js", "console.log(5); throw new Error('ok')", None)
                    .await
                    .is_err()
            );
            assert!(
                renderer
                    .verify_source(
                        "external.html",
                        "<main>Ready</main><img src='https://example.com/test.png'>",
                        None,
                    )
                    .await
                    .is_err()
            );
            let mut project = BTreeMap::from([
                ("index.html", "<main>Ready</main><link rel='stylesheet' href='styles/theme.css'><script type='module' src='scripts/app.js'></script>".into()),
                ("styles/theme.css", "main { color: rgb(12, 34, 56) }".into()),
                ("scripts/app.js", "import { expected } from './theme.js'; if (getComputedStyle(document.querySelector('main')).color !== expected) throw new Error('Style not loaded');".into()),
                ("scripts/theme.js", "export const expected = 'rgb(12, 34, 56)';".into()),
            ]);
            renderer.verify_project(&project, None).await?;
            project.remove("scripts/theme.js");
            let error = renderer.verify_project(&project, None).await.unwrap_err();
            assert!(error.to_string().contains("缺失的资源"), "{error}");
            let acceptance = WebAcceptance::parse(
                "验收：在「项目」输入「SP-42」，点击「检索」，应出现「SP-42 已找到」\n验收：点击「清除」，应消失「SP-42 已找到」",
            )?.context("缺少验收")?;
            let html = r#"<label for="query">项目：</label><input id="query">
                <button id="search">检索</button><button id="reset">清除</button>
                <output id="result"></output><script>
                const result = document.getElementById('result');
                document.getElementById('search').onclick = () => {
                    result.textContent = document.getElementById('query').value + ' 已找到';
                };
                document.getElementById('reset').onclick = () => { result.textContent = ''; };
                </script>"#;
            renderer.verify_source("page.html", html, Some(&acceptance)).await?;
            let inert = html.split("<script>").next().context("缺少示例页面")?;
            let error = renderer.verify_source("page.html", inert, Some(&acceptance)).await.unwrap_err();
            assert!(error.to_string().contains("第 1 条网页验收未看到「SP-42 已找到」"), "{error:#}");
            let prefilled = html.replace("<output id=\"result\"></output>", "<output id=\"result\">SP-42 已找到</output>");
            let error = renderer.verify_source("page.html", &prefilled, Some(&acceptance)).await.unwrap_err();
            assert!(error.to_string().contains("操作后才出现"), "{error:#}");
            Ok(())
        })
    }

    #[test]
    fn browser_resource_cannot_reach_private_addresses_or_send_write_methods() -> Result<()> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            let mut remaining = MAX_BODY;
            for (method, address) in [
                ("POST", "https://example.org/"),
                ("GET", "http://127.0.0.1/"),
                ("GET", "http://169.254.169.254/"),
                ("HEAD", "http://[::ffff:127.0.0.1]/"),
                ("GET", "https://example.org:8443/"),
                ("GET", "file:///tmp/source.html"),
            ] {
                assert!(
                    resource(method, address, None, false, &mut remaining)
                        .await
                        .is_err()
                );
            }
            assert_eq!(remaining, MAX_BODY);
            Ok(())
        })
    }

    #[test]
    #[ignore = "requires Playwright Core and a configured Chromium executable"]
    fn browser_extracts_the_unique_loaded_image_and_reports_its_source() -> Result<()> {
        let directory =
            std::env::var_os("MOCON_BROWSER_TEST_DIR").context("请设置 MOCON_BROWSER_TEST_DIR")?;
        let browser =
            std::env::var_os("MOCON_BROWSER_TEST_EXE").context("请设置 MOCON_BROWSER_TEST_EXE")?;
        let renderer = Renderer::new(directory.into(), browser.into(), "node".into())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async { tokio::time::timeout(Duration::from_secs(26), async {
            const PAGE: &str = "https://example.org/";
            const PICKED: &str = "https://example.org/picked.png";
            const ORIGINAL: &str = "https://example.net/file.png";
            const HTML: &str = r#"<!doctype html><meta charset="utf-8"><main><h1>Image fixture</h1>
                <picture><source media="(min-width:1px)" srcset="/picked.png">
                  <img alt="Wanted" src="/fallback.png" width="1" height="1" loading="lazy">
                </picture>
                <img hidden alt="Wanted" src="/fallback.png">
                <img alt="Ambiguous" src="/fallback.png"><img alt="Ambiguous" src="/fallback.png">
                </main>"#;
            const PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
            for (label, accepted) in [("Wanted", true), ("Ambiguous", false)] {
                let mut child = renderer.command(SCRIPT)
                    .args([PAGE, "extract-image", label, "Image fixture"]).spawn()?;
                let mut input = child.stdin.take().context("缺少渲染输入")?;
                let mut output = BufReader::new(child.stdout.take().context("缺少渲染输出")?).lines();
                let mut images = BTreeMap::new();
                let observation = loop {
                    let value: Value = serde_json::from_str(&output.next_line().await?.context("缺少提取结果")?)?;
                    if value["kind"] != "request" {
                        break value;
                    }
                    let address = value["url"].as_str().unwrap();
                    let response = match address {
                        PAGE => json!({"status":200, "headers":[{"name":"content-type","value":"text/html; charset=utf-8"}], "body":STANDARD.encode(HTML)}),
                        PICKED => {
                            assert_eq!(value["image"], true);
                            images.insert(Url::parse(PICKED)?, Some(ImageResource::Redirect(Url::parse(ORIGINAL)?)));
                            json!({"status":302,"headers":[{"name":"location","value":ORIGINAL}],"body":""})
                        }
                        ORIGINAL | "https://example.org/fallback.png" => {
                            assert_eq!(value["image"], true);
                            images.insert(Url::parse(address)?, Some(ImageResource::File(STANDARD.decode(PNG)?)));
                            json!({"status":200,"headers":[{"name":"content-type","value":"image/png"}],"body":PNG})
                        }
                        _ => Value::Null,
                    };
                    let reply = json!({"id": value["id"], "response": response});
                    input.write_all(format!("{reply}\n").as_bytes()).await?;
                };
                if accepted {
                    assert_eq!(observation["kind"], "result", "{observation}");
                    assert_eq!(observation["image_source"], PICKED);
                    assert!(observation.get("screenshot").is_none());
                    let source = selected_image(Url::parse(PAGE)?, PICKED, images)?;
                    assert_eq!(source.source.as_str(), ORIGINAL);
                    assert_eq!(source.bytes, STANDARD.decode(PNG)?);
                } else {
                    assert_eq!(observation["kind"], "error", "{observation}");
                    assert!(observation["message"].as_str().unwrap_or_default().contains("唯一可见"));
                }
                drop(input);
                assert!(child.wait().await?.success());
            }
            Ok(())
        }).await? })
    }
}
