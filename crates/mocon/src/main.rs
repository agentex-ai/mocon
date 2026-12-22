#![cfg_attr(
    all(not(debug_assertions), feature = "desktop"),
    windows_subsystem = "windows"
)]

fn main() -> anyhow::Result<()> {
    // The Windows release uses the GUI subsystem, including when invoked from a terminal.
    #[cfg(all(windows, not(debug_assertions), feature = "desktop"))]
    if std::env::args_os().nth(1).is_some_and(|arg| {
        arg != "--window-action-worker" && arg.to_string_lossy().starts_with("--")
    }) {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: ATTACH_PARENT_PROCESS is the documented sentinel for the caller's terminal.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    mocon::launch()
}
