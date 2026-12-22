use super::state::{self, Snapshot, Store};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{
    collections::BTreeMap,
    io::{Cursor, Read},
    net::{Ipv4Addr, TcpListener},
    path::Path,
    sync::Arc,
};
use tokio::{runtime::Handle, task::JoinHandle};

const EXAMPLE: &str = "请输入“打开网页项目「项目.zip」”或“打开网页项目「项目.zip」在 8100 端口”";
const POLICY: &str = "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src data: blob:; font-src data:; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";
const STATE_CLIENT_PATH: &str = "_mocon/state-client.mjs";
const STATE_CLIENT: &str = include_str!("state-client.mjs");

struct Site {
    authority: String,
    files: BTreeMap<String, String>,
    state: Option<ProjectState>,
}

enum ProjectState {
    Local(Arc<Store>),
    #[cfg(any(feature = "desktop", feature = "foreground-worker"))]
    Paired(crate::edge::HomeConnection, String),
}

pub(crate) struct LocalProject {
    pub address: String,
    task: JoinHandle<std::io::Result<()>>,
}

impl LocalProject {
    #[cfg(feature = "desktop")]
    pub(crate) fn from_source(runtime: &Handle, source: &str, profile: &Path) -> Result<Self> {
        let files = super::files(source)?
            .into_iter()
            .map(|(path, text)| (path.to_owned(), text))
            .collect();
        Self::start(runtime, files, 0, Some(profile))
    }

    #[cfg(feature = "desktop")]
    pub(crate) fn from_peer(
        runtime: &Handle,
        source: &str,
        connection: crate::edge::HomeConnection,
        run: &str,
        number: usize,
    ) -> Result<Self> {
        ensure!(
            run.len() == 32 && run.bytes().all(|byte| byte.is_ascii_hexdigit()) && number > 0,
            "共享网页项目标识无效"
        );
        let files: BTreeMap<_, _> = super::files(source)?
            .into_iter()
            .map(|(path, text)| (path.to_owned(), text))
            .collect();
        let id = super::project_id(&files);
        let state = files.contains_key(state::FILE).then(|| {
            ProjectState::Paired(
                connection,
                format!("v1/runs/{run}/artifacts/{number}/project-state"),
            )
        });
        Self::serve(runtime, files, 0, &id, state)
    }

    #[cfg(feature = "foreground-worker")]
    pub(crate) async fn from_shared_archive(
        connection: crate::edge::HomeConnection,
        run: &str,
        number: u32,
    ) -> Result<Self> {
        use reqwest::Method;

        ensure!(
            run.len() == 32 && run.bytes().all(|byte| byte.is_ascii_hexdigit()) && number > 0,
            "共享网页项目标识无效"
        );
        let artifact = format!("v1/runs/{run}/artifacts/{number}");
        let mut response = connection
            .send(Method::GET, &artifact, |request| {
                request.timeout(std::time::Duration::from_secs(9))
            })
            .await?
            .error_for_status()?;
        ensure!(
            response
                .headers()
                .get(header::CONTENT_TYPE)
                .is_some_and(|mime| mime == "application/zip"),
            "此产物不是网页项目"
        );
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= MAX_ARCHIVE,
                "网页项目 ZIP 超过 64 KiB"
            );
            bytes.extend_from_slice(&chunk);
        }
        let files = zip_files(&bytes)?;
        ensure!(files.contains_key(state::FILE), "此网页项目没有共享数据");
        let state = ProjectState::Paired(connection, format!("{artifact}/project-state"));
        // Use an unpredictable host for each mobile preview. A local process guessing the port cannot read it.
        let mut nonce = [0_u8; 12];
        getrandom::fill(&mut nonce)
            .map_err(|error| anyhow::anyhow!("无法创建项目预览地址：{error}"))?;
        let origin = nonce
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        Self::serve(&Handle::current(), files, 0, &origin, Some(state))
    }

    pub(super) fn start(
        runtime: &Handle,
        files: BTreeMap<String, String>,
        port: u16,
        profile: Option<&Path>,
    ) -> Result<Self> {
        let id = super::project_id(&files);
        let state = files
            .get(state::FILE)
            .map(|initial| Store::open(profile.context("找不到项目数据目录")?, &id, initial))
            .transpose()?
            .map(|store| ProjectState::Local(Arc::new(store)));
        Self::serve(runtime, files, port, &id, state)
    }

    fn serve(
        runtime: &Handle,
        files: BTreeMap<String, String>,
        port: u16,
        id: &str,
        state: Option<ProjectState>,
    ) -> Result<Self> {
        let listener =
            TcpListener::bind((Ipv4Addr::LOCALHOST, port)).context("无法绑定网页项目的本机端口")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        // Isolate browser storage by project, including when a port is reused.
        let authority = format!("mocon-{}.localhost:{port}", &id[..24]);
        let address = format!("http://{authority}/index.html");
        let site = Arc::new(Site {
            authority,
            files,
            state,
        });
        let app = Router::new()
            .route("/", get(asset))
            .route("/_mocon/state", get(read_state).put(write_state))
            .route("/{*path}", get(asset))
            .layer(DefaultBodyLimit::max(state::LIMIT + 128))
            .with_state(site);
        let listener = {
            let _entered = runtime.enter();
            tokio::net::TcpListener::from_std(listener)?
        };
        let task = runtime.spawn(async move { axum::serve(listener, app).await });
        Ok(Self { address, task })
    }
}

impl Drop for LocalProject {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn asset(State(site): State<Arc<Site>>, headers: HeaderMap, uri: Uri) -> Response {
    if !matches_host(&site, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let path = match uri.path() {
        "/" => "index.html",
        path => path.strip_prefix('/').unwrap_or(path),
    };
    let body =
        site.files.get(path).map(String::as_str).or_else(|| {
            (path == STATE_CLIENT_PATH && site.state.is_some()).then_some(STATE_CLIENT)
        });
    let Some(body) = body else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mime = match path.rsplit_once('.').map(|(_, extension)| extension) {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CONTENT_SECURITY_POLICY, POLICY),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::REFERRER_POLICY, "no-referrer"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.to_owned(),
    )
        .into_response()
}

fn matches_host(site: &Site, headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .is_some_and(|host| host.as_bytes() == site.authority.as_bytes())
}

async fn read_state(State(site): State<Arc<Site>>, headers: HeaderMap) -> Response {
    if !matches_host(&site, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    project_state(&site, None).await
}

async fn write_state(
    State(site): State<Arc<Site>>,
    headers: HeaderMap,
    Json(snapshot): Json<Snapshot>,
) -> Response {
    if !matches_host(&site, &headers) {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    let origin = format!("http://{}", site.authority);
    if !headers
        .get(header::ORIGIN)
        .is_some_and(|value| value == origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let data = match snapshot.update_data() {
        Ok(data) => data,
        Err(error) => return error.into_response(),
    };
    project_state(&site, Some((snapshot, data))).await
}

async fn project_state(site: &Site, update: Option<(Snapshot, String)>) -> Response {
    match &site.state {
        Some(ProjectState::Local(store)) => {
            let store = store.clone();
            match tokio::task::spawn_blocking(move || match update {
                Some((snapshot, data)) => store.update(snapshot, &data),
                None => Ok((StatusCode::OK, store.read()?)),
            })
            .await
            {
                Ok(Ok((status, snapshot))) => snapshot_response(status, snapshot),
                _ => (StatusCode::INTERNAL_SERVER_ERROR, "无法读取或保存项目数据").into_response(),
            }
        }
        #[cfg(any(feature = "desktop", feature = "foreground-worker"))]
        Some(ProjectState::Paired(connection, path)) => {
            paired_state(connection, path, update.map(|(snapshot, _)| snapshot)).await
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) fn snapshot_response(status: StatusCode, snapshot: Snapshot) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        Json(snapshot),
    )
        .into_response()
}

#[cfg(any(feature = "desktop", feature = "foreground-worker"))]
async fn paired_state(
    connection: &crate::edge::HomeConnection,
    path: &str,
    update: Option<Snapshot>,
) -> Response {
    use reqwest::Method;
    use std::time::Duration;

    let method = if update.is_some() {
        Method::PUT
    } else {
        Method::GET
    };
    let response = connection
        .send(method, path, |request| {
            let request = request.timeout(Duration::from_secs(9));
            if let Some(snapshot) = &update {
                request.json(snapshot)
            } else {
                request
            }
        })
        .await;
    let Ok(response) = response else {
        return (StatusCode::BAD_GATEWAY, "无法连接家庭节点").into_response();
    };
    let status = response.status();
    if !matches!(status, StatusCode::OK | StatusCode::CONFLICT) {
        return (status, "家庭节点未返回项目数据").into_response();
    }
    match crate::run::portable::read_json_body::<Snapshot>(response, state::LIMIT + 128).await {
        Ok(snapshot) => snapshot_response(status, snapshot),
        Err(_) => (StatusCode::BAD_GATEWAY, "家庭节点返回的项目数据无效").into_response(),
    }
}

fn request(instruction: &str) -> Result<(&Path, u16)> {
    let text = instruction.trim();
    let text = text.strip_prefix('请').unwrap_or(text).trim_start();
    let text = text.strip_prefix("帮我").unwrap_or(text).trim_start();
    let (filename, rest) = text
        .strip_prefix("打开网页项目")
        .and_then(|text| text.trim_start().strip_prefix('「'))
        .and_then(|text| text.split_once('」'))
        .context(EXAMPLE)?;
    let path = Path::new(filename);
    ensure!(
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
            && !filename.chars().any(char::is_control),
        "请选择网页项目 ZIP"
    );
    let rest = rest.trim().trim_end_matches(['。', '！', '!']).trim();
    let port = if rest.is_empty() {
        0
    } else {
        rest.strip_prefix('在')
            .and_then(|text| text.strip_suffix("端口"))
            .and_then(|text| text.trim().parse::<u16>().ok())
            .filter(|&port| port != 0)
            .context(EXAMPLE)?
    };
    Ok((path, port))
}

const MAX_ARCHIVE: usize = 64 * 1024;

fn read_zip(path: &Path) -> Result<BTreeMap<String, String>> {
    let bytes =
        super::super::plugin_file(path, MAX_ARCHIVE as u64).context("无法读取网页项目 ZIP")?;
    zip_files(&bytes)
}

fn zip_files(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("网页项目需要有效的 ZIP")?;
    ensure!(
        (2..=super::MAX_FILES).contains(&zip.len()),
        "网页项目需要 2–12 个文件"
    );
    let mut files = BTreeMap::new();
    let mut remaining = super::MAX_SOURCE;
    for index in 0..zip.len() {
        let file = zip.by_index(index)?;
        let path = file.name().to_owned();
        ensure!(
            file.is_file()
                && !file.is_symlink()
                && super::valid_path(&path)
                && !files.contains_key(&path),
            "网页项目文件路径无效或重复：{path}"
        );
        let mut content = String::new();
        file.take(remaining as u64 + 1)
            .read_to_string(&mut content)?;
        ensure!(!content.trim().is_empty(), "网页项目文件为空：{path}");
        remaining = remaining
            .checked_sub(content.len())
            .context("项目源码超过 24 KiB")?;
        files.insert(path, content);
    }
    ensure!(
        files.contains_key("index.html"),
        "项目需要 index.html 作为入口"
    );
    Ok(files)
}

pub(crate) fn run(instruction: &str, directory: &Path, profile: Option<&Path>) -> Result<()> {
    let (path, port) = request(instruction)?;
    let files = read_zip(&directory.join(path))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut site = LocalProject::start(runtime.handle(), files, port, profile)?;
    println!("{}", site.address);
    runtime.block_on(async {
        tokio::select! {
            result = &mut site.task => result??,
            signal = tokio::signal::ctrl_c() => signal?,
        }
        Ok(())
    })
}

#[cfg(test)]
#[tokio::test]
async fn exported_project_runs_on_an_isolated_local_origin() -> Result<()> {
    const SOURCE: &str = "```index.html\n<main>项目</main><script type=module src='scripts/main.js'></script>\n```\n```scripts/main.js\nconsole.log(42);\n```";
    let directory = tempfile::tempdir()?;
    let (file, port) = request("请帮我打开网页项目「项目.zip」在 8100 端口")?;
    assert_eq!(port, 8100);
    let path = directory.path().join(file);
    std::fs::write(&path, super::archive(SOURCE)?)?;
    let site = LocalProject::start(&Handle::current(), read_zip(&path)?, 0, None)?;
    let address = url::Url::parse(&site.address)?;
    let host = address.host_str().context("缺少网页项目主机名")?;
    let port = address.port().context("缺少网页项目端口")?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .resolve(host, (Ipv4Addr::LOCALHOST, port).into())
        .build()?;
    let page = client
        .get(address.clone())
        .send()
        .await?
        .error_for_status()?;
    assert!(page.headers().contains_key(header::CONTENT_SECURITY_POLICY));
    assert!(page.text().await?.contains("<main>项目</main>"));
    let module = client
        .get(address.join("scripts/main.js")?)
        .send()
        .await?
        .error_for_status()?;
    assert_eq!(
        module.headers()[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(module.text().await?, "console.log(42);\n");
    let wrong_host = client
        .get(format!("http://127.0.0.1:{port}/"))
        .send()
        .await?;
    assert_eq!(wrong_host.status(), StatusCode::MISDIRECTED_REQUEST);
    let absent = client.get(address.join("edge-admin.token")?).send().await?;
    assert_eq!(absent.status(), StatusCode::NOT_FOUND);
    Ok(())
}

#[cfg(test)]
#[tokio::test]
async fn shared_project_state_is_atomic_and_survives_reopening() -> Result<()> {
    use serde_json::{Value, json};

    let profile = tempfile::tempdir()?;
    let files = BTreeMap::from([
        ("index.html".into(), "<main>台账</main>".into()),
        (state::FILE.into(), r#"{"records":[]}"#.into()),
    ]);
    let runtime = Handle::current();
    let site = LocalProject::start(&runtime, files.clone(), 0, Some(profile.path()))?;
    let address = url::Url::parse(&site.address)?;
    let origin = address.origin().ascii_serialization();
    let endpoint = address.join("_mocon/state")?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .resolve(
            address.host_str().context("缺少网页项目主机名")?,
            (Ipv4Addr::LOCALHOST, address.port().context("缺少端口")?).into(),
        )
        .build()?;
    let module = client.get(address.join(STATE_CLIENT_PATH)?).send().await?;
    assert_eq!(module.status(), StatusCode::OK);
    assert_eq!(
        module.headers()[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8"
    );
    assert_eq!(module.text().await?, STATE_CLIENT);
    let put = |record: &str| {
        client
            .put(endpoint.clone())
            .header(header::ORIGIN, &origin)
            .json(&json!({"revision":0,"data":{"records":[record]}}))
    };
    assert_eq!(
        client
            .put(endpoint.clone())
            .header(header::ORIGIN, "https://example.invalid")
            .json(&json!({"revision":0,"data":{"records":["未经批准"]}}))
            .send()
            .await?
            .status(),
        StatusCode::FORBIDDEN
    );
    let (first, second) = tokio::try_join!(put("SP-42").send(), put("QA-18").send())?;
    let (saved, conflict) = if first.status() == StatusCode::OK {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(saved.status(), StatusCode::OK);
    assert_eq!(conflict.status(), StatusCode::CONFLICT);
    let saved: Value = saved.json().await?;
    assert_eq!(conflict.json::<Value>().await?, saved);
    assert_eq!(saved["revision"], 1);
    assert_eq!(saved["data"]["records"].as_array().unwrap().len(), 1);
    drop(site);

    let reopen = |files| LocalProject::start(&runtime, files, 0, Some(profile.path()));
    for (files, expected) in [
        (files.clone(), saved),
        (
            BTreeMap::from([
                ("index.html".into(), "<main>另一份台账</main>".into()),
                (state::FILE.into(), r#"{"records":[]}"#.into()),
            ]),
            json!({"revision":0,"data":{"records":[]}}),
        ),
    ] {
        let reopened = reopen(files)?;
        let address = url::Url::parse(&reopened.address)?;
        let client = reqwest::Client::builder()
            .no_proxy()
            .resolve(
                address.host_str().context("缺少网页项目主机名")?,
                (Ipv4Addr::LOCALHOST, address.port().context("缺少端口")?).into(),
            )
            .build()?;
        let restored: Value = client
            .get(address.join("_mocon/state")?)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        assert_eq!(restored, expected);
    }
    Ok(())
}
