use crate::edge::{
    HomeConnection, LocalHome, Pairing, WorkerExit, foreground_embedded, foreground_worker,
};
use std::{
    ffi::{CStr, c_char},
    panic::{AssertUnwindSafe, catch_unwind},
    path::PathBuf,
    ptr,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle},
};
use tokio::sync::oneshot;

enum State {
    Active,
    Offline,
    LeaseExpiry,
    Failed(String),
}

pub struct MoconWorker {
    stop: Mutex<Option<oneshot::Sender<()>>>,
    state: Arc<Mutex<State>>,
    join: JoinHandle<()>,
}

impl MoconWorker {
    fn stop(&self) {
        if let Ok(mut stop) = self.stop.lock()
            && let Some(signal) = stop.take()
        {
            let _ = signal.send(());
        }
    }
}

pub(crate) unsafe fn own_utf8(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    // SAFETY: the caller owns a NUL-terminated string for this call.
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_start(
    directory: *const c_char,
    endpoint: *const c_char,
    token: *const c_char,
) -> *mut MoconWorker {
    // SAFETY: the original entry point uses the platform trust store.
    unsafe { mocon_worker_start_pinned(directory, endpoint, token, ptr::null(), 0) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_start_pinned(
    directory: *const c_char,
    endpoint: *const c_char,
    token: *const c_char,
    certificate: *const u8,
    length: usize,
) -> *mut MoconWorker {
    // SAFETY: see mocon_foreground.h. The worker thread owns copies of all inputs.
    let (Some(directory), Some(endpoint), Some(token)) =
        (unsafe { (own_utf8(directory), own_utf8(endpoint), own_utf8(token)) })
    else {
        return ptr::null_mut();
    };
    if directory.is_empty() || endpoint.is_empty() || token.is_empty() {
        return ptr::null_mut();
    }
    let certificate = match length {
        0 => None,
        1..=4096 if !certificate.is_null() => {
            // SAFETY: the caller owns length readable bytes for this call.
            Some(unsafe { std::slice::from_raw_parts(certificate, length) }.to_vec())
        }
        _ => return ptr::null_mut(),
    };
    spawn_worker(directory, move || {
        HomeConnection::open_with_certificate(&endpoint, token, certificate.as_deref())
    })
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_start_routes(
    directory: *const c_char,
    routes: *const c_char,
    token: *const c_char,
) -> *mut MoconWorker {
    // SAFETY: the caller keeps each NUL-terminated argument valid until we copy it.
    let (Some(directory), Some(routes), Some(token)) =
        (unsafe { (own_utf8(directory), own_utf8(routes), own_utf8(token)) })
    else {
        return ptr::null_mut();
    };
    if directory.is_empty() || routes.is_empty() || routes.len() > 2048 || token.is_empty() {
        return ptr::null_mut();
    }
    spawn_worker(directory, move || {
        HomeConnection::open_with_routes(&routes, token)
    })
}

fn spawn_worker(
    directory: String,
    connection: impl FnOnce() -> anyhow::Result<HomeConnection> + Send + 'static,
) -> *mut MoconWorker {
    spawn(move |stop| foreground_worker(PathBuf::from(directory), connection, stop))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_local_home_open(
    directory: *const c_char,
    token: *const c_char,
) -> *mut LocalHome {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: both inputs are live, NUL-terminated strings for this call.
        let directory = unsafe { own_utf8(directory) }?;
        let token = unsafe { own_utf8(token) }?;
        if directory.is_empty() {
            return None;
        }
        LocalHome::start(PathBuf::from(directory), &token).ok()
    }))
    .ok()
    .flatten()
    .map_or(ptr::null_mut(), |home| Box::into_raw(Box::new(home)))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_local_home_port(home: *const LocalHome) -> u16 {
    // SAFETY: the caller keeps the handle alive for this call.
    unsafe { home.as_ref() }.map_or(0, |home| home.port)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_local_home_set_model(
    home: *mut LocalHome,
    port: u16,
    bearer: *const c_char,
) -> bool {
    catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the caller serializes workspace setup and owns the handle and string.
        let Some(home) = (unsafe { home.as_mut() }) else {
            return false;
        };
        let bearer = if port == 0 {
            String::new()
        } else {
            let Some(bearer) = (unsafe { own_utf8(bearer) }) else {
                return false;
            };
            bearer
        };
        home.model(port, &bearer).is_ok()
    }))
    .unwrap_or(false)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_local_home_close(home: *mut LocalHome) {
    if !home.is_null() {
        // SAFETY: close takes ownership once, after every other user has finished.
        drop(unsafe { Box::from_raw(home) });
    }
}

#[cfg(target_os = "android")]
mod system {
    use super::*;
    use std::ffi::c_void;

    type Generate = unsafe extern "C" fn(*mut c_void, *const u8, usize, *mut u8, usize) -> usize;
    type Release = unsafe extern "C" fn(*mut c_void);

    struct Platform {
        context: *mut c_void,
        generate: Generate,
        release: Release,
    }

    // SAFETY: Android retains a JNI global reference and attaches each Rust thread before use.
    unsafe impl Send for Platform {}
    unsafe impl Sync for Platform {}

    impl Platform {
        fn reply(&self, prompt: String) -> anyhow::Result<String> {
            let mut reply = vec![0; 32 * 1024];
            // SAFETY: both buffers remain valid for the callback and context outlives it.
            let size = unsafe {
                (self.generate)(
                    self.context,
                    prompt.as_ptr(),
                    prompt.len(),
                    reply.as_mut_ptr(),
                    reply.len(),
                )
            };
            anyhow::ensure!(
                (1..=reply.len()).contains(&size),
                "系统端侧模型未返回有效结果"
            );
            reply.truncate(size);
            Ok(String::from_utf8(reply)?)
        }
    }

    impl Drop for Platform {
        fn drop(&mut self) {
            // SAFETY: the context was transferred to this object and is released once.
            unsafe { (self.release)(self.context) };
        }
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mocon_local_home_set_system(
        home: *mut LocalHome,
        context: *mut c_void,
        generate: Option<Generate>,
        release: Option<Release>,
    ) -> bool {
        let (Some(generate), Some(release)) = (generate, release) else {
            return false;
        };
        let platform = Platform {
            context,
            generate,
            release,
        };
        catch_unwind(AssertUnwindSafe(|| {
            // SAFETY: setup is serialized by the application and the handle is live.
            let Some(home) = (unsafe { home.as_mut() }) else {
                return false;
            };
            home.system_model(move |prompt| platform.reply(prompt))
                .is_ok()
        }))
        .unwrap_or(false)
    }

    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn mocon_worker_start_system(
        directory: *const c_char,
        routes: *const c_char,
        token: *const c_char,
        alias: *const c_char,
        context: *mut c_void,
        generate: Option<Generate>,
        release: Option<Release>,
    ) -> *mut MoconWorker {
        let (Some(generate), Some(release)) = (generate, release) else {
            return ptr::null_mut();
        };
        let platform = Platform {
            context,
            generate,
            release,
        };
        // SAFETY: the caller keeps each string valid for this call.
        let (Some(directory), Some(routes), Some(token), Some(alias)) = (unsafe {
            (
                own_utf8(directory),
                own_utf8(routes),
                own_utf8(token),
                own_utf8(alias),
            )
        }) else {
            return ptr::null_mut();
        };
        if directory.is_empty() || routes.is_empty() || routes.len() > 2048 || token.is_empty() {
            return ptr::null_mut();
        }
        spawn(move |stop| {
            crate::edge::foreground_system(
                PathBuf::from(directory),
                move || HomeConnection::open_with_routes(&routes, token),
                alias,
                move |prompt| platform.reply(prompt),
                stop,
            )
        })
    }
}

pub(crate) fn spawn_embedded_worker(
    directory: String,
    pairing: Pairing,
    port: u16,
    alias: String,
    bearer: String,
) -> *mut MoconWorker {
    spawn(move |stop| {
        foreground_embedded(
            PathBuf::from(directory),
            move || pairing.connection(),
            port,
            alias,
            bearer,
            stop,
        )
    })
}

fn spawn(
    run: impl FnOnce(oneshot::Receiver<()>) -> anyhow::Result<WorkerExit> + Send + 'static,
) -> *mut MoconWorker {
    let (stop, stopped) = oneshot::channel();
    let state = Arc::new(Mutex::new(State::Active));
    let worker_state = Arc::clone(&state);
    let Ok(join) = thread::Builder::new()
        .name("mocon-worker".into())
        .spawn(move || {
            // The worker owns its runtime and receiver. A panic drops both.
            let end = catch_unwind(AssertUnwindSafe(move || run(stopped)));
            let state = match end {
                Ok(Ok(WorkerExit::Offline)) => State::Offline,
                Ok(Ok(WorkerExit::LeaseExpiry)) => State::LeaseExpiry,
                Ok(Err(error)) => State::Failed(format!("{error:#}")),
                Err(_) => State::Failed("执行节点意外停止".into()),
            };
            if let Ok(mut current) = worker_state.lock() {
                *current = state;
            }
        })
    else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(MoconWorker {
        stop: Mutex::new(Some(stop)),
        state,
        join,
    }))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_stop(handle: *const MoconWorker) {
    // SAFETY: the caller must keep the handle alive until all calls return.
    if let Some(worker) = unsafe { handle.as_ref() } {
        worker.stop();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_status(handle: *const MoconWorker) -> i32 {
    // SAFETY: the caller must keep the handle alive until all calls return.
    let Some(worker) = (unsafe { handle.as_ref() }) else {
        return -2;
    };
    match worker.state.lock().as_deref() {
        Ok(State::Active) => 0,
        Ok(State::Offline) => 1,
        Ok(State::LeaseExpiry) => 2,
        Ok(State::Failed(_)) | Err(_) => -1,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_error(
    handle: *const MoconWorker,
    output: *mut c_char,
    capacity: usize,
) -> usize {
    // SAFETY: the caller must keep the handle alive until all calls return.
    let Some(worker) = (unsafe { handle.as_ref() }) else {
        return 0;
    };
    let Ok(state) = worker.state.lock() else {
        return 0;
    };
    let State::Failed(error) = &*state else {
        return 0;
    };
    let required = error.len() + 1;
    if !output.is_null() && capacity >= required {
        // SAFETY: output must refer to at least capacity writable bytes.
        unsafe {
            ptr::copy_nonoverlapping(error.as_ptr(), output.cast(), error.len());
            *output.add(error.len()) = 0;
        }
    }
    required
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mocon_worker_destroy(handle: *mut MoconWorker) {
    if !handle.is_null() {
        // SAFETY: destroy takes ownership of a handle once, after the caller stops using it.
        let worker = unsafe { Box::from_raw(handle) };
        worker.stop();
        let _ = worker.join.join();
    }
}
