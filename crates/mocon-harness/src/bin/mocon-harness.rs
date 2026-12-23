//! Ultra-lightweight standalone headless Coding Harness binary (`mocon-harness`).
//!
//! Built without desktop GUI, SQLite, daemon, or WASM dependencies for fast container upload
//! and Harbor / Terminal-Bench / SWE-bench execution. Accepts an optional leading `--harness-run`
//! flag so it is drop-in compatible with `mocon --harness-run`.

fn main() {
    let mut args = std::env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--harness-run") {
        args.next();
    }
    if let Err(err) = mocon_harness::cli::launch_standalone(args) {
        eprintln!("mocon-harness error: {err:#}");
        std::process::exit(1);
    }
}
