use super::{Activation, Link};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{cell::Cell, path::Path, rc::Rc};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{
            Shell::{
                DefSubclassProc, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD,
                NIM_DELETE, NIM_MODIFY, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT, NIN_BALLOONUSERCLICK,
                NOTIFYICONDATAW, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                HICON, ICON_SMALL2, IDI_APPLICATION, IsIconic, LoadIconW, RegisterWindowMessageW,
                SW_RESTORE, SendMessageW, SetForegroundWindow, ShowWindow, WM_GETICON,
                WM_NCDESTROY,
            },
        },
    },
    core::w,
};

pub(super) struct Notifier {
    window: HWND,
    state: Rc<State>,
    next_id: u32,
}

struct State {
    activation: Activation,
    message: u32,
    current: Cell<Option<(u32, Link)>>,
    destroyed: Cell<bool>,
    #[cfg(test)]
    shown: Cell<Option<usize>>,
}

impl Notifier {
    pub(super) fn install(
        creation: &eframe::CreationContext<'_>,
        _: &Path,
        activation: Activation,
    ) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = creation.window_handle().ok()?.as_raw() else {
            return None;
        };
        Self::bind(HWND(handle.hwnd.get() as *mut _), activation)
    }

    fn bind(window: HWND, activation: Activation) -> Option<Self> {
        let message = unsafe { RegisterWindowMessageW(w!("ai.agentex.mocon.RunCompleted")) };
        if message == 0 {
            return None;
        }
        let state = Rc::new(State {
            activation,
            message,
            current: Cell::new(None),
            destroyed: Cell::new(false),
            #[cfg(test)]
            shown: Cell::new(None),
        });
        // The HWND owns a reference until its subclass is removed.
        let window_reference = Rc::into_raw(Rc::clone(&state));
        if !unsafe { SetWindowSubclass(window, Some(window_proc), 0, window_reference as usize) }
            .as_bool()
        {
            drop(unsafe { Rc::from_raw(window_reference) });
            return None;
        }
        Some(Self {
            window,
            state,
            next_id: 0,
        })
    }

    pub(super) fn set_enabled(&mut self, enabled: bool) {
        if !enabled {
            self.state.clear(self.window);
        }
    }

    pub(super) fn show(&mut self, link: Link, title: &str, body: &str) -> bool {
        if self.state.destroyed.get() {
            return false;
        }
        self.state.clear(self.window);
        // ponytail: one active shell balloon per window. A fresh ID makes delayed clicks harmless.
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let id = self.next_id;
        let mut data = identity(self.window, id);
        let icon = HICON(
            unsafe {
                SendMessageW(
                    self.window,
                    WM_GETICON,
                    Some(WPARAM(ICON_SMALL2 as usize)),
                    None,
                )
            }
            .0 as *mut _,
        );
        data.hIcon = if icon.0.is_null() {
            let Ok(icon) = (unsafe { LoadIconW(None, IDI_APPLICATION) }) else {
                return false;
            };
            icon
        } else {
            icon
        };
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = self.state.message;
        copy_text("Mocon", &mut data.szTip);
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            #[cfg(test)]
            eprintln!("NIM_ADD failed: {}", std::io::Error::last_os_error());
            return false;
        }
        self.state.current.set(Some((id, link)));
        data.uFlags = NIF_INFO;
        data.dwInfoFlags = NIIF_INFO;
        copy_text(title, &mut data.szInfoTitle);
        copy_text(body, &mut data.szInfo);
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
            return true;
        }
        #[cfg(test)]
        eprintln!("NIM_MODIFY failed: {}", std::io::Error::last_os_error());
        self.state.clear(self.window);
        false
    }
}

impl Drop for Notifier {
    fn drop(&mut self) {
        if !self.state.destroyed.get() {
            self.state.clear(self.window);
            if unsafe { RemoveWindowSubclass(self.window, Some(window_proc), 0) }.as_bool() {
                drop(unsafe { Rc::from_raw(Rc::as_ptr(&self.state)) });
            }
        }
    }
}

impl State {
    fn clear(&self, window: HWND) {
        if let Some((id, _)) = self.current.take() {
            let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &identity(window, id)) };
        }
    }
}

fn copy_text(text: &str, output: &mut [u16]) {
    for (destination, code) in output.iter_mut().zip(text.encode_utf16().chain([0])) {
        *destination = code;
    }
}

fn identity(window: HWND, id: u32) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: id,
        ..Default::default()
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let pointer = data as *const State;
    // Keep the callback state alive if a shell or window API reenters WM_NCDESTROY.
    unsafe { Rc::increment_strong_count(pointer) };
    let state = unsafe { Rc::from_raw(pointer) };
    if message == WM_NCDESTROY {
        state.destroyed.set(true);
        state.clear(window);
        if unsafe { RemoveWindowSubclass(window, Some(window_proc), id) }.as_bool() {
            drop(unsafe { Rc::from_raw(pointer) });
        }
    } else if message == state.message {
        let event = lparam.0 as u32;
        #[cfg(test)]
        if event == windows::Win32::UI::Shell::NIN_BALLOONSHOW {
            state.shown.set(Some(wparam.0));
        }
        // The legacy callback layout puts the full icon ID in wParam.
        if let Some((current, link)) = state.current.get()
            && wparam.0 == current as usize
            && matches!(
                event,
                NIN_BALLOONUSERCLICK | NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT
            )
        {
            state.clear(window);
            if event == NIN_BALLOONUSERCLICK {
                if unsafe { IsIconic(window) }.as_bool() {
                    let _ = unsafe { ShowWindow(window, SW_RESTORE) };
                }
                let _ = unsafe { SetForegroundWindow(window) };
                state.activation.open(link);
            }
        }
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(window, message, wparam, lparam) }
}

#[cfg(test)]
#[test]
fn shell_callback_opens_only_the_current_balloon() -> anyhow::Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    let window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!("Mocon notification test"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            None,
            None,
        )?
    };
    let (send, receive) = std::sync::mpsc::channel();
    let activation = Activation {
        send,
        context: eframe::egui::Context::default(),
    };
    let Some(mut notifier) = Notifier::bind(window, activation) else {
        unsafe { DestroyWindow(window)? };
        anyhow::bail!("无法安装 Windows 通知回调");
    };
    let link = Link::Shared(super::SharedRunLink {
        device: 2,
        task: 3,
        run: 7,
    });
    let current = if std::env::var_os("MOCON_TEST_NATIVE_NOTIFICATION").is_some() {
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
        };
        assert!(
            notifier.show(link, "Mocon 到期提醒", "复检到期"),
            "Windows Shell 拒绝显示通知"
        );
        let id = notifier.state.current.get().unwrap().0 as usize;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while notifier.state.shown.get() != Some(id) && std::time::Instant::now() < deadline {
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, Some(window), 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(
            notifier.state.shown.get(),
            Some(id),
            "未收到系统的横幅显示回执"
        );
        id
    } else {
        notifier.state.current.set(Some((2, link)));
        2
    };
    let click = |id| unsafe {
        SendMessageW(
            window,
            notifier.state.message,
            Some(WPARAM(id)),
            Some(LPARAM(NIN_BALLOONUSERCLICK as isize)),
        )
    };
    click(current + 1);
    assert!(receive.try_recv().is_err());
    click(current);
    assert_eq!(receive.try_recv()?, link);
    click(current);
    assert!(receive.try_recv().is_err());
    unsafe { DestroyWindow(window)? };
    assert!(notifier.state.destroyed.get());
    Ok(())
}
