//! Lightweight native desktop Menu-Bar / System Tray Quick-Switcher HUD & Console shell
//! powered by `winit` + `wry`, operating in **100% Zero-Inbound-Port IPC Mode** by default:
//! proxies embedded WebView UI (`/` and `/hud`) and RPC directly over Unix Domain Sockets (`0600`)
//! or Windows Named Pipes (`\\.\pipe\agentex-hub`).

use anyhow::{Context, Result};
use mocon_daemon::{
    IpcEndpoint, default_ipc_endpoint, ipc_http_request, ipc_http_request_raw, ipc_rpc_call,
};
use mocon_protocol::JsonRpcRequest;
use serde_json::json;
use std::{sync::Arc, thread, time::Duration};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, KeyEvent, Modifiers, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId, WindowLevel},
};

#[cfg(windows)]
const IPC_WEBVIEW_ORIGIN: &str = "http://agentex.localhost";
#[cfg(target_os = "macos")]
const IPC_WEBVIEW_ORIGIN: &str = "agentex://localhost";
#[cfg(not(any(windows, target_os = "macos")))]
const IPC_WEBVIEW_ORIGIN: &str = "agentex://localhost";

#[derive(Clone, Debug)]
enum DaemonTransportTarget {
    ZeroPortIpc(IpcEndpoint),
    RemoteHttp(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShellMode {
    CompactHud,
    FullConsole,
}

impl ShellMode {
    fn dimensions(self) -> (f64, f64) {
        match self {
            Self::CompactHud => (440.0, 680.0),
            Self::FullConsole => (1280.0, 840.0),
        }
    }

    fn url(self, target: &DaemonTransportTarget) -> String {
        let base = match target {
            DaemonTransportTarget::ZeroPortIpc(_) => IPC_WEBVIEW_ORIGIN,
            DaemonTransportTarget::RemoteHttp(u) => u.trim_end_matches('/'),
        };
        match self {
            Self::CompactHud => format!("{base}/hud"),
            Self::FullConsole => format!("{base}/"),
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::CompactHud => "Agentex × Mocon 快切浮窗 · 零端口 IPC (按 F2 切换完整工作台)",
            Self::FullConsole => "Agentex 家庭 AI 中枢 × Mocon 六大场景工作台 · 零端口 IPC (按 F2 切换浮窗)",
        }
    }
}

#[cfg(windows)]
mod win_tray {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{
                NIF_ICON, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{IDI_APPLICATION, LoadIconW},
        },
    };
    use winit::window::Window;

    pub struct TrayIconGuard {
        hwnd_raw: isize,
    }

    impl TrayIconGuard {
        pub fn register(window: &Window) -> Option<Self> {
            let handle = window.window_handle().ok()?;
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return None;
            };
            let hwnd_raw = win32.hwnd.get();
            let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
            unsafe {
                let icon = LoadIconW(None, IDI_APPLICATION).ok()?;
                let mut nid = NOTIFYICONDATAW {
                    cbSize: core::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: hwnd,
                    uID: 1,
                    uFlags: NIF_ICON | NIF_TIP,
                    hIcon: icon,
                    ..Default::default()
                };
                let tip = "Agentex AI 中枢 × Mocon 工作台 (零入站端口 IPC)";
                for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16()) {
                    *dst = src;
                }
                if Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                    Some(Self { hwnd_raw })
                } else {
                    None
                }
            }
        }

        pub fn raw_hwnd(&self) -> isize {
            self.hwnd_raw
        }

        pub fn update_tooltip_for_hwnd(hwnd_raw: isize, tip: &str) {
            unsafe {
                let mut nid = NOTIFYICONDATAW {
                    cbSize: core::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: HWND(hwnd_raw as *mut core::ffi::c_void),
                    uID: 1,
                    uFlags: NIF_TIP,
                    ..Default::default()
                };
                for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16().take(120)) {
                    *dst = src;
                }
                let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
            }
        }

        pub fn update_tooltip(&self, tip: &str) {
            Self::update_tooltip_for_hwnd(self.hwnd_raw, tip);
        }
    }

    impl Drop for TrayIconGuard {
        fn drop(&mut self) {
            unsafe {
                let nid = NOTIFYICONDATAW {
                    cbSize: core::mem::size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: HWND(self.hwnd_raw as *mut core::ffi::c_void),
                    uID: 1,
                    ..Default::default()
                };
                let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            }
        }
    }
}

struct TrayShellApp {
    target: DaemonTransportTarget,
    mode: ShellMode,
    modifiers: Modifiers,
    window: Option<Arc<Window>>,
    #[cfg(any(windows, target_os = "macos"))]
    webview: Option<wry::WebView>,
    #[cfg(windows)]
    _tray_guard: Option<win_tray::TrayIconGuard>,
}

impl TrayShellApp {
    fn new(target: DaemonTransportTarget, mode: ShellMode) -> Self {
        Self {
            target,
            mode,
            modifiers: Modifiers::default(),
            window: None,
            #[cfg(any(windows, target_os = "macos"))]
            webview: None,
            #[cfg(windows)]
            _tray_guard: None,
        }
    }

    fn switch_profile_shortcut(&self, profile_slug: &'static str) {
        let target = self.target.clone();
        #[cfg(windows)]
        if let Some(guard) = &self._tray_guard {
            guard.update_tooltip(&format!("Agentex × Mocon · 策略: {profile_slug}"));
        }
        thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            match target {
                DaemonTransportTarget::ZeroPortIpc(ep) => {
                    let _ = rt.block_on(ipc_rpc_call(
                        &ep,
                        "profile.set",
                        json!({ "profile": profile_slug }),
                        None,
                    ));
                }
                DaemonTransportTarget::RemoteHttp(base) => {
                    if let Ok(client) = reqwest::Client::builder().no_proxy().build() {
                        let endpoint = format!("{}/rpc", base.trim_end_matches('/'));
                        let req = JsonRpcRequest::new(
                            json!(1),
                            "profile.set",
                            Some(json!({ "profile": profile_slug })),
                        );
                        let _ = rt.block_on(client.post(&endpoint).json(&req).send());
                    }
                }
            }
        });
    }

    fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            ShellMode::CompactHud => ShellMode::FullConsole,
            ShellMode::FullConsole => ShellMode::CompactHud,
        };
        if let Some(win) = &self.window {
            let (w, h) = self.mode.dimensions();
            win.set_title(self.mode.title());
            win.set_window_level(if self.mode == ShellMode::CompactHud {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            });
            let _ = win.request_inner_size(LogicalSize::new(w, h));
        }
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(view) = &self.webview {
            let _ = view.load_url(&self.mode.url(&self.target));
        }
    }
}

impl ApplicationHandler for TrayShellApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let (w, h) = self.mode.dimensions();
        let level = if self.mode == ShellMode::CompactHud {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        let attrs = Window::default_attributes()
            .with_title(self.mode.title())
            .with_inner_size(LogicalSize::new(w, h))
            .with_window_level(level);

        let Ok(window) = event_loop.create_window(attrs) else {
            event_loop.exit();
            return;
        };
        let window = Arc::new(window);

        #[cfg(windows)]
        {
            self._tray_guard = win_tray::TrayIconGuard::register(&window);
            if let Some(ref guard) = self._tray_guard {
                let hwnd_raw = guard.raw_hwnd();
                let target_clone = self.target.clone();
                thread::spawn(move || {
                    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    else {
                        return;
                    };
                    loop {
                        let val_opt: Option<serde_json::Value> = match &target_clone {
                            DaemonTransportTarget::ZeroPortIpc(ep) => rt
                                .block_on(ipc_http_request(ep, "GET", "/api/v1/state", None, None))
                                .ok()
                                .and_then(|r| r.json().ok()),
                            DaemonTransportTarget::RemoteHttp(base) => reqwest::Client::builder()
                                .no_proxy()
                                .timeout(Duration::from_secs(3))
                                .build()
                                .ok()
                                .and_then(|c| {
                                    let u = format!("{}/api/v1/state", base.trim_end_matches('/'));
                                    rt.block_on(c.get(&u).send())
                                        .ok()
                                        .and_then(|r| rt.block_on(r.json()).ok())
                                }),
                        };
                        if let Some(val) = val_opt {
                            let runs = val["portable_runs"].as_array().map_or(0, Vec::len);
                            let devs = val["paired_devices"].as_array().map_or(1, Vec::len);
                            let pending = val["pending_approvals"].as_array().map_or(0, Vec::len)
                                + val["pending_knocks"].as_array().map_or(0, Vec::len);
                            let tip = format!(
                                "Agentex AI 中枢 (零端口 IPC) · 会话 {runs} · 自有端 {devs} · 待确认 {pending}"
                            );
                            win_tray::TrayIconGuard::update_tooltip_for_hwnd(hwnd_raw, &tip);
                        }
                        thread::sleep(Duration::from_secs(8));
                    }
                });
            }
        }

        #[cfg(any(windows, target_os = "macos"))]
        {
            let target_url = self.mode.url(&self.target);
            let mut builder = wry::WebViewBuilder::new();
            if let DaemonTransportTarget::ZeroPortIpc(ref ep) = self.target {
                let ipc_ep = ep.clone();
                builder = builder.with_asynchronous_custom_protocol(
                    "agentex".into(),
                    move |_, request, responder| {
                        let ep_inner = ipc_ep.clone();
                        let method = request.method().as_str().to_owned();
                        let pq = request
                            .uri()
                            .path_and_query()
                            .map(|x| x.as_str().to_owned())
                            .unwrap_or_else(|| "/".to_owned());
                        let ct = request
                            .headers()
                            .get("content-type")
                            .and_then(|v| v.to_str().ok())
                            .map(str::to_owned);
                        let body = request.body().to_vec();
                        thread::spawn(move || {
                            let http_resp = tokio::runtime::Builder::new_current_thread()
                                .enable_all()
                                .build()
                                .ok()
                                .and_then(|rt| {
                                    rt.block_on(ipc_http_request_raw(
                                        &ep_inner,
                                        &method,
                                        &pq,
                                        ct.as_deref(),
                                        None,
                                        body,
                                    ))
                                    .ok()
                                });
                            let reply = match http_resp {
                                Some(r) => wry::http::Response::builder()
                                    .status(r.status)
                                    .header("content-type", r.content_type)
                                    .body(r.body)
                                    .unwrap_or_else(|_| {
                                        wry::http::Response::new(b"IPC bridge error".to_vec())
                                    }),
                                None => wry::http::Response::builder()
                                    .status(502)
                                    .header("content-type", "text/plain; charset=utf-8")
                                    .body(b"Agentex local IPC unreachable".to_vec())
                                    .unwrap(),
                            };
                            responder.respond(reply);
                        });
                    },
                );
            }
            if let Ok(view) = builder.with_url(&target_url).build(&window) {
                self.webview = Some(view);
            }
        }

        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::ModifiersChanged(mods) => {
                self.modifiers = mods;
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key,
                        state: ElementState::Pressed,
                        repeat: false,
                        ..
                    },
                ..
            } => match &logical_key {
                Key::Named(NamedKey::F2) => self.toggle_mode(),
                Key::Named(NamedKey::F5) => {
                    #[cfg(any(windows, target_os = "macos"))]
                    if let Some(view) = &self.webview {
                        let _ = view.load_url(&self.mode.url(&self.target));
                    }
                }
                Key::Character(ch) if self.modifiers.state().alt_key() => match ch.as_str() {
                    "1" => self.switch_profile_shortcut("privacy-strict"),
                    "2" => self.switch_profile_shortcut("saver-waterfall"),
                    "3" => self.switch_profile_shortcut("pace-balanced"),
                    "4" => self.switch_profile_shortcut("latency-race"),
                    "5" => self.switch_profile_shortcut("max-frontier"),
                    _ => {}
                },
                _ => {}
            },
            _ => {}
        }
    }
}

fn ensure_zero_port_ipc_daemon_running(custom_ipc: Option<&str>) -> Result<IpcEndpoint> {
    let (data_dir, home_dir) = mocon_daemon::default_paths()?;
    let endpoint = match custom_ipc {
        Some(raw) => IpcEndpoint::parse(raw)?,
        None => default_ipc_endpoint(&data_dir),
    };
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;

    let already_up = rt
        .block_on(ipc_http_request(
            &endpoint,
            "GET",
            "/api/v1/state",
            None,
            None,
        ))
        .is_ok_and(|r| (200..300).contains(&r.status));
    if already_up {
        return Ok(endpoint);
    }

    let bg_ep = endpoint.clone();
    thread::spawn(move || {
        if let Ok(bg_rt) = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
        {
            let _ = bg_rt.block_on(mocon_daemon::bind_and_run_ipc(bg_ep, data_dir, home_dir));
        }
    });

    for _ in 0..30 {
        if rt
            .block_on(ipc_http_request(
                &endpoint,
                "GET",
                "/api/v1/state",
                None,
                None,
            ))
            .is_ok_and(|r| (200..300).contains(&r.status))
        {
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    Ok(endpoint)
}

fn main() -> Result<()> {
    let mut mode = ShellMode::CompactHud;
    let mut custom_ipc: Option<String> = None;
    let mut remote_daemon_url: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--console" => mode = ShellMode::FullConsole,
            "--hud" => mode = ShellMode::CompactHud,
            "--ipc" => {
                let raw = args.next().context("--ipc requires <UDS_OR_NAMED_PIPE>")?;
                custom_ipc = Some(raw);
            }
            "--daemon" => {
                let raw = args
                    .next()
                    .context("--daemon requires <IPC_URI_OR_HTTP_URL>")?;
                if raw.starts_with("http://") || raw.starts_with("https://") {
                    remote_daemon_url = Some(raw);
                } else {
                    custom_ipc = Some(raw);
                }
            }
            "--help" | "-h" => {
                println!(
                    "Usage: mocon-desktop-tray [--hud | --console] [--ipc <UDS_OR_NAMED_PIPE>]\n\
                     Zero-Inbound-Port IPC Default: proxies embedded WebView directly over UDS / Windows Named Pipe.\n\
                     Hotkeys: F2 toggle HUD/Console | F5 reload"
                );
                return Ok(());
            }
            other => anyhow::bail!("unknown argument '{other}'"),
        }
    }

    let target = match remote_daemon_url {
        Some(url) => DaemonTransportTarget::RemoteHttp(url),
        None => DaemonTransportTarget::ZeroPortIpc(ensure_zero_port_ipc_daemon_running(
            custom_ipc.as_deref(),
        )?),
    };
    let event_loop = EventLoop::new().context("failed to initialize native desktop event loop")?;
    let mut app = TrayShellApp::new(target, mode);
    event_loop
        .run_app(&mut app)
        .context("desktop tray HUD loop exited with error")
}
