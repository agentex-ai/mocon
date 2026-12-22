//! `mocon-plugin` Developer Ecosystem CLI:
//! `catalog`, `init`, `test`, `audit`, `keygen`, `sign`, `verify`, `publish`,
//! `install-bundle`, `import-skill`, `install`, `install-seed`, `migrate-legacy`, `list`, `rollback`.

use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    mocon_plugin_market::run_plugin_cli_from_args(args)
}
