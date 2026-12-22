fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=assets/mocon.ico");
    println!("cargo:rerun-if-changed=assets/Info.plist");
    if std::env::var_os("CARGO_FEATURE_DESKTOP").is_none() {
        return Ok(());
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/mocon.ico")
            .set("ProductName", "Mocon")
            .compile()?;
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let info = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/Info.plist");
        for argument in [
            "-sectcreate",
            "__TEXT",
            "__info_plist",
            &info.to_string_lossy(),
        ] {
            println!("cargo:rustc-link-arg=-Xlinker");
            println!("cargo:rustc-link-arg={argument}");
        }
    }
    Ok(())
}
