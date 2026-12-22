use anyhow::Result;
use serde_json::Value;
use std::process::Command;

#[test]
fn main_mocon_binary_wires_and_unwires_external_coding_agents_losslessly() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let wiring_home = tmp.path().join("user-home");
    std::fs::create_dir_all(&wiring_home)?;

    let status_out = Command::new(env!("CARGO_BIN_EXE_mocon"))
        .env("MOCON_WIRING_HOME", &wiring_home)
        .env("MOCON_GATEWAY_URL", "http://127.0.0.1:3425")
        .arg("--wiring-status")
        .output()?;
    assert!(status_out.status.success());
    let list: Value = serde_json::from_slice(&status_out.stdout)?;
    assert_eq!(list.as_array().unwrap().len(), 7);

    let wire_out = Command::new(env!("CARGO_BIN_EXE_mocon"))
        .env("MOCON_WIRING_HOME", &wiring_home)
        .env("MOCON_GATEWAY_URL", "http://127.0.0.1:3425")
        .args(["--wire", "cursor-ide"])
        .output()?;
    assert!(wire_out.status.success());
    let wired: Value = serde_json::from_slice(&wire_out.stdout)?;
    assert_eq!(wired["wired_to_mocon"], true);
    assert_eq!(wired["virtual_key_id"], "mk_cursor_ide");

    let unwire_out = Command::new(env!("CARGO_BIN_EXE_mocon"))
        .env("MOCON_WIRING_HOME", &wiring_home)
        .env("MOCON_GATEWAY_URL", "http://127.0.0.1:3425")
        .args(["--unwire", "cursor-ide"])
        .output()?;
    assert!(unwire_out.status.success());
    let unwired: Value = serde_json::from_slice(&unwire_out.stdout)?;
    assert_eq!(unwired["wired_to_mocon"], false);

    Ok(())
}
