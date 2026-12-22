use super::{egui};
use crate::plugins::ocr::{MAX_IMAGE_BYTES, Ocr};
use crate::run::{Document, DocumentFormat, MAX_LOCAL_TEXT};
use anyhow::Context as _;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    borrow::Cow,
    cell::RefCell,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use wry::{
    NewWindowResponse, Rect, RequestAsyncResponder, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
    http::{Method, Request, Response, StatusCode},
};

const SCHEME_ORIGIN: &str = "mocon-preview://localhost";
#[cfg(windows)]
const VIEW_ORIGIN: &str = "http://mocon-preview.localhost";
#[cfg(target_os = "macos")]
const VIEW_ORIGIN: &str = SCHEME_ORIGIN;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);
const POLICY: &str = concat!(
    "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; ",
    "style-src 'self' 'unsafe-inline'; connect-src 'self'; img-src 'self' data: blob:; ",
    "font-src 'self' data: blob:; worker-src 'self' blob:; frame-src 'self' blob:; ",
    "base-uri 'none'; form-action 'none'"
);

#[derive(Clone)]
pub(super) struct PreviewFile {
    id: u64,
    root: PathBuf,
    document: Document,
    location: Option<String>,
    pub(super) ocr: Option<Ocr>,
}

impl PreviewFile {
    pub(super) fn new(root: &Path, document: Document) -> Self {
        Self {
            id: NEXT_FILE.fetch_add(1, Ordering::Relaxed),
            root: root.into(),
            document,
            location: None,
            ocr: None,
        }
    }

    pub(super) fn can_extract_text(&self) -> bool {
        self.document.format.has_source_locations() && self.root.join("text.html").is_file()
    }

    pub(super) fn jump_to(&mut self, source_line: &str) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.root.join("citation.html").is_file(),
            "请更新 filens 预览组件"
        );
        self.location = Some(
            location_query(self.document.format, source_line)
                .context("该行没有页码、幻灯片编号或单元格地址")?,
        );
        Ok(())
    }
}

fn location_query(format: DocumentFormat, line: &str) -> Option<String> {
    use crate::run::SourceLocation;
    Some(match format.source_location(line)? {
        SourceLocation::Page { page } => format!("?page={page}"),
        SourceLocation::Slide { slide } => format!("?slide={slide}"),
        SourceLocation::Cell { sheet, cell } => {
            let encoded = url::form_urlencoded::Serializer::new(String::new())
                .append_pair("sheet", &sheet)
                .append_pair("cell", &cell)
                .finish();
            format!("?{encoded}")
        }
    })
}

#[derive(Default)]
pub(super) struct Viewer {
    selected: Rc<RefCell<Option<PreviewFile>>>,
    view: Option<WebView>,
    bounds: Option<[i32; 4]>,
    error: Option<String>,
    surface: Surface,
    thumbnail: Rc<RefCell<Option<Thumbnail>>>,
    text: Rc<RefCell<Option<ExtractedText>>>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Surface {
    #[default]
    Hidden,
    Preview,
    Thumbnail,
    Text,
}

impl Surface {
    fn page(self) -> &'static str {
        match self {
            Self::Preview => "index.html",
            Self::Thumbnail => "thumbnail.html",
            Self::Text => "text.html",
            Self::Hidden => unreachable!("a hidden view does not navigate"),
        }
    }
}

pub(super) struct Thumbnail {
    pub id: u64,
    pub png: Option<Vec<u8>>,
}

pub(super) struct ExtractedText {
    pub id: u64,
    pub result: Result<Option<String>, String>,
}

impl Viewer {
    pub(super) fn placeholder(&self, ui: &mut egui::Ui, file: &PreviewFile) -> egui::Rect {
        let rect = ui
            .allocate_exact_size(ui.available_size(), egui::Sense::hover())
            .0;
        ui.painter().rect_filled(rect, 4.0, crate::ui::theme::canvas());
        let failed = self.error.as_deref().filter(|_| self.is_selected(file));
        let (text, color) = match failed {
            Some(error) => (error, crate::ui::theme::red()),
            None => ("正在加载预览…", crate::ui::theme::muted()),
        };
        ui.put(
            rect,
            egui::Label::new(egui::RichText::new(text).color(color)),
        );
        rect.intersect(ui.clip_rect())
    }

    pub(super) fn hide(&mut self) {
        if self.surface == Surface::Preview {
            self.hide_surface();
        }
    }

    pub(super) fn finish_thumbnail(&mut self) {
        self.finish_background(Surface::Thumbnail);
    }

    pub(super) fn finish_text(&mut self) {
        self.finish_background(Surface::Text);
    }

    fn finish_background(&mut self, surface: Surface) {
        if self.surface == surface {
            self.hide_surface();
            self.selected.replace(None);
        }
    }

    fn hide_surface(&mut self) {
        if let Some(view) = &self.view
            && view.set_visible(false).is_err()
        {
            self.view = None;
            self.bounds = None;
        }
        self.surface = Surface::Hidden;
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        window: &eframe::Frame,
        rect: egui::Rect,
        file: &mut PreviewFile,
    ) {
        if rect.width() < 1.0 || rect.height() < 1.0 {
            self.hide();
            return;
        }
        let changed = !self.is_selected(file) || file.location.is_some();
        if changed {
            self.error = None;
            self.selected.replace(Some(file.clone()));
        }
        if self.error.is_none()
            && let Err(err) = self.position(
                window,
                rect,
                ctx.pixels_per_point(),
                file,
                changed,
                Surface::Preview,
            )
        {
            self.view = None;
            self.bounds = None;
            self.surface = Surface::Hidden;
            self.error = Some(format!("无法打开 filens 预览：{err}"));
            ctx.request_repaint();
        }
        file.location = None;
    }

    pub(super) fn take_thumbnail(&self) -> Option<Thumbnail> {
        self.thumbnail.take()
    }

    pub(super) fn take_text(&self) -> Option<ExtractedText> {
        self.text.take()
    }

    pub(super) fn start_thumbnail(
        &mut self,
        window: &eframe::Frame,
        file: PreviewFile,
    ) -> Option<u64> {
        self.start_background(window, file, Surface::Thumbnail)
    }

    pub(super) fn start_text(&mut self, window: &eframe::Frame, file: PreviewFile) -> Option<u64> {
        self.start_background(window, file, Surface::Text)
    }

    fn start_background(
        &mut self,
        window: &eframe::Frame,
        file: PreviewFile,
        surface: Surface,
    ) -> Option<u64> {
        let id = file.id;
        self.error = None;
        self.selected.replace(Some(file.clone()));
        // Keep the child outside its parent's clip area so the renderer can work
        // without putting a web surface over the chat or suspending its canvas.
        let rect =
            egui::Rect::from_min_size(egui::pos2(-184.0, -234.0), egui::Vec2::new(180.0, 230.0));
        if self
            .position(window, rect, 1.0, &file, true, surface)
            .is_err()
        {
            self.view = None;
            self.bounds = None;
            self.surface = Surface::Hidden;
            return None;
        }
        Some(id)
    }

    fn is_selected(&self, file: &PreviewFile) -> bool {
        self.selected
            .borrow()
            .as_ref()
            .is_some_and(|selected| selected.id == file.id)
    }

    fn position(
        &mut self,
        window: &eframe::Frame,
        rect: egui::Rect,
        scale: f32,
        file: &PreviewFile,
        changed: bool,
        surface: Surface,
    ) -> wry::Result<()> {
        let [left, top, width, height] = [rect.left(), rect.top(), rect.width(), rect.height()]
            .map(|points| (points * scale).round() as i32);
        let next = [left, top, width, height];
        if self.surface == surface && self.bounds == Some(next) && !changed {
            return Ok(());
        }
        let bounds = Rect {
            position: PhysicalPosition::new(left, top).into(),
            size: PhysicalSize::new(width as u32, height as u32).into(),
        };
        let id = file.id;
        let page = if file.location.is_some() {
            "citation.html"
        } else {
            surface.page()
        };
        let query = file.location.as_deref().unwrap_or_default();
        if let Some(view) = &self.view {
            if self.bounds != Some(next) {
                view.set_bounds(bounds)?;
            }
            if self.surface == Surface::Hidden {
                view.set_visible(true)?;
            }
            if changed {
                view.load_url(&format!("{VIEW_ORIGIN}/{id}/{page}{query}"))?;
            }
        } else {
            let selected = Rc::clone(&self.selected);
            let ipc_file = Rc::clone(&self.selected);
            let thumbnail = Rc::clone(&self.thumbnail);
            let text = Rc::clone(&self.text);
            // ponytail: reuse the preview controller. Concurrent background jobs would
            // need a separate renderer that can initialize off the GUI thread.
            self.view = Some(
                WebViewBuilder::new()
                    .with_incognito(true)
                    .with_focused(false)
                    .with_bounds(bounds)
                    .with_navigation_handler(allowed_page)
                    .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                    .with_download_started_handler(|_, _| false)
                    .with_asynchronous_custom_protocol(
                        "mocon-preview".into(),
                        move |_, request, responder| {
                            let selected = selected.borrow();
                            if let Some(ocr) = ocr_route(selected.as_ref(), &request) {
                                serve_ocr(ocr, request, responder);
                            } else {
                                responder.respond(serve(selected.as_ref(), &request));
                            }
                        },
                    )
                    .with_ipc_handler(move |request| {
                        let Some((id, surface)) = preview_page(&request.uri().to_string()) else {
                            return;
                        };
                        if ipc_file.borrow().as_ref().is_none_or(|file| file.id != id) {
                            return;
                        }
                        match surface {
                            Surface::Thumbnail => {
                                let png = request
                                    .body()
                                    .strip_prefix("data:image/png;base64,")
                                    .filter(|payload| payload.len() <= 180_000)
                                    .and_then(|payload| STANDARD.decode(payload).ok());
                                thumbnail.replace(Some(Thumbnail { id, png }));
                            }
                            Surface::Text => {
                                let result = match request.body().split_once('\n') {
                                    Some(("text", value))
                                        if value.len() <= MAX_LOCAL_TEXT
                                            && !value.contains('\0') =>
                                    {
                                        Ok((!value.trim().is_empty()).then(|| value.to_owned()))
                                    }
                                    Some(("error", detail)) => {
                                        Err(detail.chars().take(256).collect())
                                    }
                                    _ => Err("正文响应格式无效或超过预算".into()),
                                };
                                text.replace(Some(ExtractedText { id, result }));
                            }
                            _ => {}
                        }
                    })
                    .with_url(format!("{SCHEME_ORIGIN}/{id}/{page}{query}"))
                    .build_as_child(window)?,
            );
        }
        self.bounds = Some(next);
        self.surface = surface;
        Ok(())
    }
}

fn allowed_page(url: String) -> bool {
    preview_page(&url).is_some()
}

fn preview_page(url: &str) -> Option<(u64, Surface)> {
    for origin in [VIEW_ORIGIN, SCHEME_ORIGIN] {
        if let Some(path) = url.strip_prefix(origin)
            && let Some((id, page)) = tab_path(path)
        {
            match page {
                "/index.html" => return Some((id, Surface::Preview)),
                page if page.strip_prefix("/citation.html?").is_some_and(|query| {
                    query.len() <= 512
                        && (query.starts_with("page=")
                            || query.starts_with("sheet=")
                            || query.strip_prefix("slide=").is_some_and(|value| {
                                value.parse::<u32>().is_ok_and(|slide| slide > 0)
                            }))
                }) =>
                {
                    return Some((id, Surface::Preview));
                }
                "/thumbnail.html" => return Some((id, Surface::Thumbnail)),
                "/text.html" => return Some((id, Surface::Text)),
                _ => {}
            }
        }
    }
    None
}

fn tab_path(path: &str) -> Option<(u64, &str)> {
    let path = path.strip_prefix('/')?;
    let slash = path.find('/')?;
    Some((path[..slash].parse().ok()?, &path[slash..]))
}

fn serve(
    selected: Option<&PreviewFile>,
    request: &Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let result = if request.method() == Method::GET {
        selected_resource(selected, request)
            .and_then(|(file, path)| resource(&file.root, &file.document, path))
    } else {
        None
    };
    let response = response_builder(request);
    match result {
        Some((kind, bytes)) => response
            .header("Content-Type", kind)
            .body(bytes.into())
            .unwrap(),
        None => response
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Borrowed(&[][..]))
            .unwrap(),
    }
}

fn selected_resource<'a>(
    selected: Option<&'a PreviewFile>,
    request: &'a Request<Vec<u8>>,
) -> Option<(&'a PreviewFile, &'a str)> {
    let route = request.uri();
    if route.scheme_str() != Some("mocon-preview") || route.authority()?.as_str() != "localhost" {
        return None;
    }
    let (id, path) = tab_path(route.path())?;
    Some((selected.filter(|file| file.id == id)?, path))
}

fn ocr_route(selected: Option<&PreviewFile>, request: &Request<Vec<u8>>) -> Option<Ocr> {
    let (file, path) = selected_resource(selected, request)?;
    if path != "/ocr"
        || file.document.format != DocumentFormat::Pdf
        || !matches!(*request.method(), Method::GET | Method::POST)
        || request.headers().get("Origin").is_some_and(|origin| {
            !matches!(
                origin.to_str(),
                Ok("mocon-preview://localhost" | "http://mocon-preview.localhost" | "null")
            )
        })
    {
        return None;
    }
    file.ocr.clone()
}

fn serve_ocr(ocr: Ocr, request: Request<Vec<u8>>, responder: RequestAsyncResponder) {
    let response = response_builder(&request).header("Content-Type", "text/plain; charset=utf-8");
    if request.method() == Method::GET {
        responder.respond(
            response
                .status(StatusCode::NO_CONTENT)
                .body(Vec::new())
                .unwrap(),
        );
        return;
    }
    if request.body().is_empty() || request.body().len() > MAX_IMAGE_BYTES {
        responder.respond(
            response
                .status(StatusCode::BAD_REQUEST)
                .body(b"invalid OCR image length".to_vec())
                .unwrap(),
        );
        return;
    }
    let permit = match ocr.reserve() {
        Ok(permit) => permit,
        Err(error) => {
            responder.respond(
                response
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .body(error.to_string().into_bytes())
                    .unwrap(),
            );
            return;
        }
    };
    // A single OCR request can run independently of the WebView event loop.
    let _ = std::thread::Builder::new()
        .name("mocon-ocr".into())
        .spawn(move || {
            let (status, text) = match ocr.recognize(request.body(), &permit) {
                Ok(text) => (StatusCode::OK, text),
                Err(error) => (StatusCode::UNPROCESSABLE_ENTITY, format!("{error:#}")),
            };
            responder.respond(response.status(status).body(text.into_bytes()).unwrap());
        });
}

fn response_builder(request: &Request<Vec<u8>>) -> wry::http::response::Builder {
    let mut response = Response::builder()
        .header("Content-Security-Policy", POLICY)
        .header("Cache-Control", "no-store")
        .header("Referrer-Policy", "no-referrer")
        .header("X-Content-Type-Options", "nosniff");
    if let Some(origin) = request.headers().get("Origin")
        && matches!(
            origin.to_str(),
            Ok("mocon-preview://localhost" | "http://mocon-preview.localhost" | "null")
        )
    {
        response = response.header("Access-Control-Allow-Origin", origin);
    }
    response
}

fn resource(root: &Path, document: &Document, route: &str) -> Option<(&'static str, Vec<u8>)> {
    match route {
        "/document" => return Some(("application/octet-stream", document.bytes.to_vec())),
        "/format" => {
            return Some((
                "text/plain; charset=utf-8",
                document.format.extension().as_bytes().to_vec(),
            ));
        }
        "/index.html" | "/thumbnail.html" | "/text.html" | "/citation.html" => {}
        _ => {
            let file = route.strip_prefix("/assets/")?;
            if file.starts_with('.')
                || !file
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b".-_".contains(&c))
            {
                return None;
            }
        }
    }
    // ponytail: Vite writes one index and flat, hashed assets. Audit this allowlist
    // when adding a renderer that needs nested resources.
    let path = root.join(route.strip_prefix('/')?).canonicalize().ok()?;
    if !path.starts_with(root) || !path.is_file() {
        return None;
    }
    let kind = match path.extension()?.to_str()? {
        "html"
            if matches!(
                route,
                "/index.html" | "/thumbnail.html" | "/text.html" | "/citation.html"
            ) =>
        {
            "text/html; charset=utf-8"
        }
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        _ => return None,
    };
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= 4 * 1024 * 1024).then_some((kind, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::DocumentFormat;

    #[test]
    fn attachment_citations_resolve_only_saved_document_locations() {
        assert_eq!(
            crate::run::attachment_citation("mocon-attachment:2/37"),
            Some((1, 36))
        );
        for invalid in [
            "mocon-attachment:0/37",
            "mocon-attachment:2/0",
            "mocon-attachment:2/1?path=secret",
        ] {
            assert_eq!(crate::run::attachment_citation(invalid), None);
        }
        assert_eq!(
            location_query(DocumentFormat::Pdf, "[第 12 页] 原文").as_deref(),
            Some("?page=12")
        );
        let slide = location_query(DocumentFormat::Pptx, "[第 3 张幻灯片] 决议").unwrap();
        assert_eq!(slide, "?slide=3");
        assert!(allowed_page(format!(
            "{SCHEME_ORIGIN}/7/citation.html{slide}"
        )));
        assert!(!allowed_page(format!(
            "{SCHEME_ORIGIN}/7/citation.html?slide=0"
        )));
        assert_eq!(
            location_query(DocumentFormat::Pptx, "[第 0 张幻灯片] 决议"),
            None
        );
        let line = "[工作表 \"采购] & 复核\"] B5001\t\"证据\"";
        let query = location_query(DocumentFormat::Xlsx, line).unwrap();
        assert_eq!(
            url::form_urlencoded::parse(query[1..].as_bytes()).collect::<Vec<_>>(),
            [
                ("sheet".into(), "采购] & 复核".into()),
                ("cell".into(), "B5001".into())
            ],
        );
        assert_eq!(location_query(DocumentFormat::Docx, line), None);
        assert_eq!(
            location_query(DocumentFormat::Xlsx, "[工作表 \"Sheet\"] B0\t\"证据\""),
            None
        );
        assert!(allowed_page(format!(
            "{SCHEME_ORIGIN}/7/citation.html{query}"
        )));
        assert!(!allowed_page(format!("{SCHEME_ORIGIN}/7/text.html{query}")));
    }

    #[test]
    fn preview_serves_only_its_own_document_and_bundle() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        let directory = root.path().canonicalize()?;
        std::fs::write(directory.join("index.html"), "<main></main>")?;
        std::fs::write(directory.join("text.html"), "<main hidden></main>")?;
        std::fs::write(directory.join("citation.html"), "<main></main>")?;
        std::fs::write(directory.join("private.js"), "unrelated file")?;
        let file = PreviewFile {
            id: 7,
            root: directory,
            document: Document::new(DocumentFormat::Pdf, b"%PDF-1.4\n".to_vec())?,
            location: None,
            ocr: None,
        };
        for (uri, expected) in [
            ("mocon-preview://localhost/7/index.html", StatusCode::OK),
            ("mocon-preview://localhost/7/text.html", StatusCode::OK),
            (
                "mocon-preview://localhost/7/citation.html?page=12",
                StatusCode::OK,
            ),
            ("mocon-preview://localhost/7/document", StatusCode::OK),
            (
                "mocon-preview://localhost/6/document",
                StatusCode::NOT_FOUND,
            ),
            (
                "mocon-preview://localhost/7/private.js",
                StatusCode::NOT_FOUND,
            ),
            (
                "mocon-preview://localhost/7/assets/../private.js",
                StatusCode::NOT_FOUND,
            ),
            (
                "mocon-preview://untrusted/7/document",
                StatusCode::NOT_FOUND,
            ),
        ] {
            let response = serve(Some(&file), &Request::get(uri).body(Vec::new())?);
            assert_eq!(response.status(), expected, "{uri}");
            assert_eq!(response.headers()["Content-Security-Policy"], POLICY);
        }
        assert_eq!(
            preview_page("mocon-preview://localhost/7/thumbnail.html"),
            Some((7, Surface::Thumbnail))
        );
        assert_eq!(
            preview_page("mocon-preview://localhost/7/text.html"),
            Some((7, Surface::Text))
        );
        assert_eq!(
            preview_page("mocon-preview://localhost.example/7/thumbnail.html"),
            None
        );
        Ok(())
    }

    #[test]
    fn ocr_bridge_requires_the_enabled_pdf_import() -> anyhow::Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("native-ocr");
        std::fs::create_dir(&plugin)?;
        std::fs::write(
            plugin.join("ocr.toml"),
            "version = 1\nkind = \"native-ocr\"\n",
        )?;
        let mut file = PreviewFile::new(
            root.path(),
            Document::new(DocumentFormat::Pdf, b"%PDF-1.4\n".to_vec())?,
        );
        let address = format!("{SCHEME_ORIGIN}/{}/ocr", file.id);
        let request = Request::post(address.as_str()).body(vec![1])?;
        assert!(ocr_route(Some(&file), &request).is_none());
        file.ocr = crate::plugins::load(root.path()).ocr;
        assert!(ocr_route(Some(&file), &request).is_some());
        let foreign_origin = Request::post(address.as_str())
            .header("Origin", "https://example.com")
            .body(vec![1])?;
        assert!(ocr_route(Some(&file), &foreign_origin).is_none());
        assert!(ocr_route(None, &request).is_none());
        Ok(())
    }
}
