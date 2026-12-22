use rusqlite::{Connection, OpenFlags};
use std::{fs, path::Path, process::Command};

#[test]
fn restores_from_the_terminal_when_the_active_history_is_corrupt() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("home");
    fs::create_dir(&root)?;
    let backup = directory.path().join("history backup.sqlite3");
    let source = Connection::open(&backup)?;
    source.execute_batch(
        "CREATE TABLE tasks (id INTEGER PRIMARY KEY, title TEXT NOT NULL);
         CREATE TABLE turns (id INTEGER PRIMARY KEY, task_id INTEGER NOT NULL, data TEXT NOT NULL);
         CREATE TABLE pinned_tasks (task_id INTEGER PRIMARY KEY);
         CREATE TABLE edge_run_queue (turn INTEGER PRIMARY KEY REFERENCES turns(id), device TEXT);
         INSERT INTO tasks VALUES (1, 'from backup');",
    )?;
    source.execute(
        "INSERT INTO turns VALUES (1, 1, ?1)",
        [r#"{"prompt":"queued request","model":"offline","attachments":[],"reply":"","activities":[],"artifacts":[],"status":"Queued"}"#],
    )?;
    source.execute("INSERT INTO edge_run_queue (turn) VALUES (1)", [])?;
    drop(source);

    let active = root.join("history.active");
    let old_name = "restored-damaged.sqlite3";
    let damaged = root.join(old_name);
    fs::write(&active, old_name)?;
    fs::write(&damaged, b"broken history")?;

    let restore = |source: &Path| {
        Command::new(env!("CARGO_BIN_EXE_mocon"))
            .env("MOCON_HOME", &root)
            .arg("--restore-history")
            .arg(source)
            .output()
    };
    let writer = Connection::open(root.join("execution.sqlite3"))?;
    writer.execute_batch("BEGIN EXCLUSIVE")?;
    let blocked = restore(&backup)?;
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("无法取得历史恢复锁"));
    assert_eq!(fs::read_to_string(&active)?, old_name);
    drop(writer);

    assert!(!restore(&damaged)?.status.success());
    assert_eq!(fs::read_to_string(&active)?, old_name);

    let result = restore(&backup)?;
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let new_name = fs::read_to_string(&active)?;
    assert_ne!(new_name, old_name);
    let restored =
        Connection::open_with_flags(root.join(new_name), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let title: String =
        restored.query_row("SELECT title FROM tasks WHERE id = 1", [], |row| row.get(0))?;
    assert_eq!(title, "from backup");
    let turn: (String, String) = restored.query_row(
        "SELECT json_extract(data, '$.prompt'), json_extract(data, '$.status') FROM turns WHERE id = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!(turn, ("queued request".into(), "Stopped".into()));
    assert!(
        !restored
            .prepare("SELECT 1 FROM edge_run_queue")?
            .exists([])?
    );
    assert_eq!(fs::read(&damaged)?, b"broken history");
    Ok(())
}
