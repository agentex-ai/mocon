use anyhow::{Result, ensure};
use std::{fs, process::Command};

#[test]
fn terminal_preflights_webhook_dependencies_without_starting_edge() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("home");
    let check = |secret: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mocon"));
        command
            .env("MOCON_HOME", &root)
            .env_remove("MOCON_EDGE_TOKEN")
            .env_remove("MOCON_INTAKE_WEBHOOK_TOKEN")
            .args(["--plugins", "check"]);
        if let Some(secret) = secret {
            command.env("MOCON_INTAKE_WEBHOOK_TOKEN", secret);
        }
        command.output()
    };
    assert!(check(None)?.status.success());
    assert!(!root.exists());

    let hook = root.join("plugins/workflow-webhook");
    let target = root.join("plugins/intake");
    fs::create_dir_all(&hook)?;
    fs::create_dir(&target)?;
    fs::write(
        hook.join("webhook.toml"),
        include_str!("../../../examples/workflow-webhook/webhook.toml").replace(
            "# workflow = \"interactive-table\"",
            "workflow = \"intake\"",
        ),
    )?;
    fs::write(
        target.join("plugin.toml"),
        "version=1\ntitle='Intake'\ndescription='Read incoming items'\ninstructions='Read the event.'\n",
    )?;
    fs::write(target.join(".mocon-disabled"), "")?;
    let failed = check(None)?;
    assert!(!failed.status.success());
    assert!(
        String::from_utf8(failed.stderr)?.contains("Webhook intake 引用的工作流「intake」不可用")
    );
    fs::remove_file(target.join(".mocon-disabled"))?;
    let failed = check(None)?;
    assert!(!failed.status.success());
    assert!(String::from_utf8(failed.stderr)?.contains("MOCON_INTAKE_WEBHOOK_TOKEN"));

    let secret = "a".repeat(32);
    let token = root.join("edge-admin.token");
    fs::write(&token, &secret)?;
    let failed = check(Some(&secret))?;
    assert!(!failed.status.success());
    let error = String::from_utf8(failed.stderr)?;
    assert!(error.contains("需要独立"));
    assert!(!error.contains(&secret));
    fs::remove_file(&token)?;

    let usage = root.join("plugins/model-usage");
    fs::create_dir(&usage)?;
    fs::write(
        usage.join("model-usage.toml"),
        include_str!("../../../examples/model-usage/model-usage.toml"),
    )?;
    fs::write(
        root.join("models.toml"),
        "[providers.local]\nbase_url='http://127.0.0.1:12345/v1'\n[routes]\nlocal=[{provider='local',model='fixture',tools=true}]\n",
    )?;
    let passed = check(Some(&secret))?;
    ensure!(
        passed.status.success(),
        "{}",
        String::from_utf8_lossy(&passed.stderr)
    );
    for file in [
        "edge-admin.token",
        "execution.sqlite3",
        "model-usage.sqlite3",
    ] {
        assert!(!root.join(file).exists(), "预检创建了 {file}");
    }
    Ok(())
}

#[test]
fn terminal_checks_a_saved_history_without_switching_profiles() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let backup = directory.path().join("copied.sqlite3");
    let profile = directory.path().join("home");
    let db = rusqlite::Connection::open(&backup)?;
    db.execute_batch(
        "CREATE TABLE tasks(id INTEGER PRIMARY KEY, title TEXT NOT NULL);
         CREATE TABLE pinned_tasks(task_id INTEGER PRIMARY KEY);
         CREATE TABLE turns(id INTEGER PRIMARY KEY, task_id INTEGER REFERENCES tasks(id), data TEXT);
         INSERT INTO tasks VALUES (1, 'Old task');",
    )?;
    db.execute(
        "INSERT INTO turns VALUES (42, 1, ?)",
        [r#"{"prompt":"Check delivery","model":"test","attachments":[],"reply":"Ready","activities":[],"artifacts":[],"status":"Complete"}"#],
    )?;
    drop(db);

    let verify = || {
        Command::new(env!("CARGO_BIN_EXE_mocon"))
            .env("MOCON_HOME", &profile)
            .arg("--verify-history-backup")
            .arg(&backup)
            .output()
    };
    let original = fs::read(&backup)?;
    let passed = verify()?;
    ensure!(
        passed.status.success(),
        "{}",
        String::from_utf8_lossy(&passed.stderr)
    );
    assert_eq!(fs::read(&backup)?, original);
    assert!(!profile.exists());

    rusqlite::Connection::open(&backup)?.execute("UPDATE turns SET data = '{}'", [])?;
    let failed = verify()?;
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("无法读取记录 42"));
    assert!(!profile.exists());
    Ok(())
}

#[test]
fn terminal_restores_one_task_with_rebased_sources_and_payloads() -> Result<()> {
    use sha2::{Digest, Sha256};

    let directory = tempfile::tempdir()?;
    let backup = directory.path().join("copy.sqlite3");
    let profile = directory.path().join("home");
    let image = include_bytes!("../assets/mocon-emoji.png").as_slice();
    let pdf =
        include_bytes!("../../../examples/research/fixtures/acceptance-report.pdf").as_slice();
    let schema = "CREATE TABLE tasks(id INTEGER PRIMARY KEY, title TEXT NOT NULL);
         CREATE TABLE pinned_tasks(task_id INTEGER PRIMARY KEY);
         CREATE TABLE turns(id INTEGER PRIMARY KEY, task_id INTEGER REFERENCES tasks(id), data TEXT);";
    let turn = r#"{"prompt":"Check delivery","model":"test","attachments":[],"reply":"Ready","activities":[],"artifacts":[],"status":"Complete"}"#;
    let snapshot = rusqlite::Connection::open(&backup)?;
    snapshot.execute_batch(schema)?;
    snapshot.execute_batch(
        "INSERT INTO tasks VALUES (1, 'Selected'), (2, 'Other task');
         CREATE TABLE turn_texts(turn_id INTEGER, attachment INTEGER, content TEXT);
         CREATE TABLE turn_images(turn_id INTEGER, attachment INTEGER, data BLOB);
         CREATE TABLE turn_documents(turn_id INTEGER, attachment INTEGER, format TEXT, data BLOB);
         CREATE TABLE turn_artifact_images(turn_id INTEGER, artifact INTEGER, data BLOB);
         INSERT INTO turn_texts VALUES (1, 0, 'Saved text');",
    )?;
    snapshot.execute("INSERT INTO turn_images VALUES (1, 1, ?1)", [image])?;
    snapshot.execute("INSERT INTO turn_documents VALUES (1, 2, 'pdf', ?1)", [pdf])?;
    snapshot.execute(
        "INSERT INTO turn_artifact_images VALUES (1, 0, ?1)",
        [image],
    )?;
    let mut first: serde_json::Value = serde_json::from_str(turn)?;
    first["attachments"] = serde_json::json!(["notes.txt", "image.png", "preview.pdf"]);
    first["images"] = serde_json::json!([1]);
    first["documents"] = serde_json::json!([2]);
    first["artifacts"] = serde_json::json!([{
        "name":"result.png", "content":"",
        "image":{"mime":"image/png","sha256":format!("{:x}", Sha256::digest(image)),"length":image.len()}
    }]);
    let mut second: serde_json::Value = serde_json::from_str(turn)?;
    let reply = "[source](mocon-conversation:1/reply/1)";
    second["reply"] = serde_json::json!(reply);
    second["retry_of"] = serde_json::json!(1);
    second["status"] = serde_json::json!("WaitingInput");
    second["activities"] = serde_json::json!([{
        "elapsed_ms":10, "reply_offset":reply.len(),
        "kind":{"Tool":{"title":"Find source","ok":true,"preview":{"ConversationHits":[{
            "reference":{"record":1,"reply":true,"line":1},"text":"Ready","truncated":false
        }]}}}
    }]);
    second["checkpoint"] = serde_json::json!({
        "version":4, "scope":1, "deadline_ms":2000000000000u64, "rounds":1, "tools":1,
        "quote_checks":0, "tool_bytes":0, "sent_images":[], "messages":[],
        "reply_len":reply.len(), "history_artifacts":[{"turn":1,"index":0,"name":"result.png"}]
    });
    for (id, task, data) in [
        (1, 1, first.to_string()),
        (2, 1, second.to_string()),
        (3, 2, turn.into()),
    ] {
        snapshot.execute(
            "INSERT INTO turns VALUES (?1, ?2, ?3)",
            rusqlite::params![id, task, data],
        )?;
    }
    drop(snapshot);
    let original = fs::read(&backup)?;

    let terminal = |args: &[&str], source: &std::path::Path| -> Result<std::process::Output> {
        Ok(Command::new(env!("CARGO_BIN_EXE_mocon"))
            .env("MOCON_HOME", &profile)
            .arg(args[0])
            .arg(source)
            .args(&args[1..])
            .output()?)
    };
    let listed = terminal(&["--list-backup-tasks"], &backup)?;
    ensure!(
        listed.status.success(),
        "{}",
        String::from_utf8_lossy(&listed.stderr)
    );
    let listed: serde_json::Value = serde_json::from_slice(&listed.stdout)?;
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|task| task["id"] == 1 && task["title"] == "Selected")
    );
    assert!(!profile.exists());

    fs::create_dir(&profile)?;
    let destination = profile.join("history.sqlite3");
    let db = rusqlite::Connection::open(&destination)?;
    db.execute_batch(schema)?;
    db.execute("INSERT INTO tasks VALUES (1, 'Local task')", [])?;
    db.execute("INSERT INTO turns VALUES (9, 1, ?1)", [turn])?;
    drop(db);
    let restore = ["--restore-history", "--task", "1"];
    let result = terminal(&restore, &backup)?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read(&backup)?, original);
    assert!(!profile.join("history.active").exists());
    let db = rusqlite::Connection::open(&destination)?;
    let restored: String = db.query_row(
        "SELECT data FROM turns WHERE id=11 AND task_id=2",
        [],
        |row| row.get(0),
    )?;
    let restored: serde_json::Value = serde_json::from_str(&restored)?;
    assert_eq!(restored["reply"], "[source](mocon-conversation:10/reply/1)");
    assert_eq!(restored["activities"][0]["reply_offset"], reply.len() + 1);
    assert_eq!(
        restored["activities"][0]["kind"]["Tool"]["preview"]["ConversationHits"][0]["reference"]["record"],
        10
    );
    assert_eq!(restored["retry_of"], 10);
    assert_eq!(restored["status"], "Stopped");
    assert_eq!(restored["checkpoint"]["restored"], true);
    assert_eq!(restored["checkpoint"]["history_artifacts"][0]["turn"], 10);
    let payloads: (String, Vec<u8>, Vec<u8>, Vec<u8>) = db.query_row(
        "SELECT txt.content, img.data, doc.data, a.data
         FROM turn_texts txt JOIN turn_images img USING(turn_id)
         JOIN turn_documents doc USING(turn_id) JOIN turn_artifact_images a USING(turn_id)
         WHERE turn_id=10 AND doc.sha256 IS NULL",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    assert_eq!(
        payloads,
        (
            "Saved text".into(),
            image.to_vec(),
            pdf.to_vec(),
            image.to_vec()
        )
    );
    assert_eq!(
        db.query_row("SELECT data FROM turns WHERE id=9", [], |row| row
            .get::<_, String>(0))?,
        turn
    );

    rusqlite::Connection::open(&backup)?.execute(
        "UPDATE turn_artifact_images SET data=zeroblob(length(data))",
        [],
    )?;
    let broken = terminal(&restore, &backup)?;
    assert!(!broken.status.success());
    assert!(String::from_utf8_lossy(&broken.stderr).contains("result.png"));
    assert!(String::from_utf8_lossy(&broken.stderr).contains("SHA-256"));
    assert_eq!(
        db.query_row("SELECT count(*) FROM tasks", [], |row| row.get::<_, i64>(0))?,
        2
    );
    assert_eq!(
        db.query_row("SELECT count(*) FROM turns", [], |row| row.get::<_, i64>(0))?,
        3
    );
    Ok(())
}

#[test]
fn terminal_plugin_switches_control_services_and_native_file_commands() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path().join("home");
    let files = directory.path().join("files");
    fs::create_dir(&files)?;
    let invoke = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mocon"))
            .current_dir(&files)
            .env("MOCON_HOME", &root)
            .args(args)
            .output()
    };
    let run = |args: &[&str]| -> Result<String> {
        let result = invoke(args)?;
        ensure!(
            result.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(String::from_utf8(result.stdout)?)
    };
    let reject = |args: &[&str], message: &str| -> Result<()> {
        let result = invoke(args)?;
        assert!(!result.status.success(), "命令意外成功：{args:?}");
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(error.contains(message), "{args:?}: {error}");
        Ok(())
    };

    assert!(run(&["--plugins"])?.is_empty());
    assert!(!root.exists());
    assert!(run(&["--plugins", "catalog"])?.contains("scheduler\t计划任务"));
    run(&["--plugins", "install", "scheduler"])?;
    let scheduler = root.join("plugins/scheduler/scheduler.toml");
    let config = fs::read(&scheduler)?;
    reject(&["--plugins", "install", "scheduler"], "已有同名插件目录")?;
    run(&["--plugins", "disable", "scheduler"])?;
    assert!(run(&["--plugins", "list"])?.contains("scheduler\tscheduler.toml\tdisabled"));
    run(&["--plugins", "enable", "scheduler"])?;
    assert!(run(&["--plugins"])?.contains("scheduler\tscheduler.toml\tenabled"));
    assert_eq!(fs::read(&scheduler)?, config);
    reject(&["--plugins", "disable", "../scheduler"], "无效的插件标识")?;

    let plate = [
        "--cad-plate",
        "生成矩形板：120×80 mm，四角孔直径 5 mm，孔中心距相邻边 10 mm",
    ];
    reject(&plate, "生成板件 DXF")?;
    run(&["--plugins", "install", "cad-plate"])?;
    run(&["--plugins", "disable", "cad-plate"])?;
    reject(&plate, "生成板件 DXF")?;
    assert_eq!(fs::read_dir(&files)?.count(), 0);
    run(&["--plugins", "enable", "cad-plate"])?;
    let output = run(&plate)?;
    let text = fs::read_to_string(output.trim())?;
    assert!(text.contains("ENTITIES") && text.contains("CIRCLE"));
    assert_eq!(fs::read_dir(&files)?.count(), 1);

    for (arguments, title) in [
        (&["--calendar-event", "测试"][..], "创建日程文件"),
        (&["--knowledge-site", "测试"][..], "创建知识库网页"),
        (
            &["--replace-word", "不存在.docx", "测试"][..],
            "替换 Word 文字",
        ),
        (
            &["--edit-excel", "不存在.xlsx", "测试"][..],
            "修改 Excel 单元格",
        ),
        (&["--pcb-board", "测试"][..], "生成 KiCad 板框"),
        (
            &["--fill-pdf", "不存在.pdf", "列出表单字段"][..],
            "填写 PDF 表单",
        ),
    ] {
        reject(arguments, title)?;
    }

    let source = files.join("整理样本");
    fs::create_dir(&source)?;
    fs::write(source.join("现场.TXT"), "复检记录")?;
    let organize = ["--organize-files", "按扩展名整理文件夹「整理样本」"];
    reject(&organize, "按扩展名整理文件")?;
    run(&["--plugins", "install", "organize-files"])?;
    run(&["--plugins", "disable", "organize-files"])?;
    reject(&organize, "已停用")?;
    assert_eq!(fs::read_to_string(source.join("现场.TXT"))?, "复检记录");
    assert_eq!(fs::read_dir(&source)?.count(), 1);
    run(&["--plugins", "enable", "organize-files"])?;
    run(&organize)?;
    let results = fs::read_dir(&source)?.collect::<std::io::Result<Vec<_>>>()?;
    assert_eq!(results.len(), 1);
    let result = results[0].path();
    assert_eq!(
        fs::read_to_string(result.join("ext-txt/现场.TXT"))?,
        "复检记录"
    );
    assert!(fs::read_to_string(result.join("整理记录.txt"))?.contains("已完成\t1"));

    let web = ["--web-action", "打开 https://example.com/，展开「说明」"];
    reject(&web, "请安装「操作公开网页」插件")?;
    run(&["--plugins", "install", "web-action"])?;
    run(&["--plugins", "disable", "web-action"])?;
    reject(&web, "「操作公开网页」插件已停用")?;
    reject(
        &["--web-screenshot", "截图 https://example.com/"],
        "请先安装公开网页渲染插件",
    )?;
    run(&["--plugins", "enable", "web-action"])?;
    reject(&web, "请先安装公开网页渲染插件")?;

    #[cfg(windows)]
    {
        let window = ["--window-action", "测试非法动作"];
        reject(&window, "操作 Windows 窗口")?;
        run(&["--plugins", "install", "window-action"])?;
        run(&["--plugins", "disable", "window-action"])?;
        reject(&window, "已停用")?;
        run(&["--plugins", "enable", "window-action"])?;
        reject(&window, "查看窗口")?;
        assert!(files.read_dir()?.all(|entry| entry.is_ok_and(|entry| {
            !entry
                .file_name()
                .to_string_lossy()
                .starts_with("window-action-")
        })));
    }
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "requires an interactive Windows desktop for a test-owned WPF window"]
fn native_window_plugin_verifies_actions_in_a_test_window() -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use std::{
        os::windows::process::CommandExt,
        path::PathBuf,
        process::Child,
        thread,
        time::{Duration, Instant},
    };

    struct Fixture(Child);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    let directory = tempfile::tempdir()?;
    let root = directory.path().join("home");
    let ready = directory.path().join("ready");
    let selection_state = directory.path().join("selection.json");
    let title = format!("Mocon UI Automation 验收 {}", std::process::id());
    // Use WPF as an independent UI Automation provider in the test fixture.
    let script = r#"
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName PresentationFramework
$window = [Windows.Window]::new()
$window.Title = $env:MOCON_TEST_UIA_TITLE
$window.Width = 300
$window.Height = 390
$window.ShowInTaskbar = $false
$window.ShowActivated = $false
$stack = [Windows.Controls.StackPanel]::new()
$window.Content = $stack
$box = [Windows.Controls.TextBox]::new()
$box.Text = '初始内容'
[Windows.Automation.AutomationProperties]::SetName($box, '可编辑输入')
[Windows.Automation.AutomationProperties]::SetAutomationId($box, 'test-input')
$null = $stack.Children.Add($box)
$secret = [Windows.Controls.PasswordBox]::new()
[Windows.Automation.AutomationProperties]::SetName($secret, '测试密码')
$null = $stack.Children.Add($secret)
$check = [Windows.Controls.CheckBox]::new()
$check.Content = '待复核'
[Windows.Automation.AutomationProperties]::SetAutomationId($check, 'test-check')
$null = $stack.Children.Add($check)
$other = [Windows.Controls.CheckBox]::new()
$other.Content = '待复核'
$other.IsChecked = $true
[Windows.Automation.AutomationProperties]::SetAutomationId($other, 'other-check')
$null = $stack.Children.Add($other)
$mixed = [Windows.Controls.CheckBox]::new()
$mixed.Content = '三态选项'
$mixed.IsThreeState = $true
$mixed.IsChecked = $true
$null = $stack.Children.Add($mixed)
$disabled = [Windows.Controls.CheckBox]::new()
$disabled.Content = '已锁定'
$disabled.IsEnabled = $false
$null = $stack.Children.Add($disabled)
$combo = [Windows.Controls.ComboBox]::new()
[Windows.Automation.AutomationProperties]::SetName($combo, '验收状态')
[Windows.Automation.AutomationProperties]::SetAutomationId($combo, 'test-status')
foreach ($row in @('pending|未验收', 'passed|通过', 'follow-up-a|复验', 'follow-up-b|复验', 'locked-choice|归档')) {
    $id, $name = $row.Split('|', 2)
    $item = [Windows.Controls.ComboBoxItem]::new()
    $item.Content = $name
    [Windows.Automation.AutomationProperties]::SetAutomationId($item, $id)
    $item.IsEnabled = $id -ne 'locked-choice'
    $null = $combo.Items.Add($item)
}
$combo.SelectedIndex = 0
$null = $stack.Children.Add($combo)
$otherCombo = [Windows.Controls.ComboBox]::new()
[Windows.Automation.AutomationProperties]::SetName($otherCombo, '复核状态')
$null = $otherCombo.Items.Add('通过')
$null = $otherCombo.Items.Add('归档')
$otherCombo.SelectedIndex = 0
$null = $stack.Children.Add($otherCombo)
$script:selections = 0
$publishSelection = {
    if (!$env:MOCON_TEST_UIA_SELECTION_STATE) { return }
    $state = @{index = $combo.SelectedIndex; other = $otherCombo.SelectedIndex;
        open = $combo.IsDropDownOpen; changes = $script:selections} | ConvertTo-Json -Compress
    [IO.File]::WriteAllText($env:MOCON_TEST_UIA_SELECTION_STATE, $state)
}
$combo.Add_SelectionChanged({ $script:selections++; & $publishSelection })
$combo.Add_DropDownOpened($publishSelection)
$combo.Add_DropDownClosed($publishSelection)
$confirm = [Windows.Controls.Button]::new()
$confirm.Content = '确认'
$null = $stack.Children.Add($confirm)
$feedback = [Windows.Controls.TextBlock]::new()
$null = $stack.Children.Add($feedback)
$confirm.Add_Click({ $feedback.Text = '核对通过' })
$window.Add_ContentRendered({ & $publishSelection; [IO.File]::WriteAllText($env:MOCON_TEST_UIA_READY, 'ready') })
$window.Show()
[Windows.Threading.Dispatcher]::Run()
"#;
    let code: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap());
    let fixture = Command::new(system.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .creation_flags(0x0800_0000)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-EncodedCommand",
        ])
        .arg(STANDARD.encode(code))
        .env("MOCON_TEST_UIA_TITLE", &title)
        .env("MOCON_TEST_UIA_READY", &ready)
        .env("MOCON_TEST_UIA_SELECTION_STATE", &selection_state)
        .spawn()?;
    let mut fixture = Fixture(fixture);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.is_file() && Instant::now() < deadline && fixture.0.try_wait()?.is_none() {
        thread::sleep(Duration::from_millis(50));
    }
    ensure!(ready.is_file(), "WPF 测试窗口未创建");

    let mocon = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_mocon"))
            .current_dir(directory.path())
            .env("MOCON_HOME", &root)
            .args(args)
            .output()
    };
    let install = mocon(&["--plugins", "install", "window-action"])?;
    ensure!(
        install.status.success(),
        "{}",
        String::from_utf8_lossy(&install.stderr)
    );
    let read_receipt = |instruction: String| -> Result<String> {
        let result = mocon(&["--window-action", &instruction])?;
        ensure!(
            result.status.success(),
            "{instruction}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(fs::read_to_string(
            String::from_utf8(result.stdout)?.trim(),
        )?)
    };
    let inspect = read_receipt(format!("查看窗口「{title}」"))?;
    assert!(inspect.contains("自动化 ID「test-input」") && !inspect.contains("测试密码"));
    let read = || read_receipt(format!("在窗口「{title}」读取自动化 ID「test-input」的值"));
    assert!(read()?.contains("控件的值 初始内容"));
    let write = read_receipt(format!("在窗口「{title}」把「可编辑输入」填写为「待复核」"))?;
    assert!(write.contains("已回读核对同一窗口的同一文本框"));
    assert!(read()?.contains("控件的值 待复核"));
    read_receipt(format!("在窗口「{title}」清空自动化 ID「test-input」"))?;
    assert!(read()?.lines().any(|line| line == "控件的值 "));

    let read_check =
        |selector: &str| read_receipt(format!("在窗口「{title}」读取{selector}的勾选状态"));
    assert!(inspect.contains("CheckBox 待复核 自动化 ID「test-check」"));
    let ambiguous = mocon(&[
        "--window-action",
        &format!("在窗口「{title}」勾选「待复核」"),
    ])?;
    assert!(
        !ambiguous.status.success()
            && String::from_utf8_lossy(&ambiguous.stderr).contains("实际匹配 2 个")
    );
    assert!(read_check("自动化 ID「test-check」")?.contains("勾选状态 未勾选"));
    let select = format!("在窗口「{title}」勾选自动化 ID「test-check」");
    let selected = read_receipt(select.clone())?;
    assert!(
        selected.contains("勾选状态 已勾选") && selected.contains("已回读核对同一窗口的同一复选框")
    );
    assert!(read_receipt(select)?.contains("复选框已在请求状态"));
    let cleared = read_receipt(format!("在窗口「{title}」取消勾选自动化 ID「test-check」"))?;
    assert!(cleared.contains("勾选状态 未勾选"));
    assert!(read_check("自动化 ID「other-check」")?.contains("勾选状态 已勾选"));
    let cleared = read_receipt(format!("在窗口「{title}」取消勾选「三态选项」"))?;
    assert!(cleared.contains("回读中间状态 部分勾选") && cleared.contains("勾选状态 未勾选"));
    assert!(read_check("「已锁定」")?.contains("勾选状态 未勾选"));
    for (name, why) in [("已锁定", "当前不可用"), ("可编辑输入", "实际匹配 0 个")]
    {
        let result = mocon(&[
            "--window-action",
            &format!("在窗口「{title}」勾选「{name}」"),
        ])?;
        assert!(!result.status.success() && String::from_utf8_lossy(&result.stderr).contains(why));
    }

    let selection_snapshot = || -> Result<serde_json::Value> {
        Ok(serde_json::from_slice(&fs::read(&selection_state)?)?)
    };
    let expect_selection = |expected: &serde_json::Value| -> Result<()> {
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if selection_snapshot().is_ok_and(|actual| actual == *expected) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(&selection_snapshot()?, expected);
        Ok(())
    };
    assert!(inspect.contains("ComboBox 验收状态 自动化 ID「test-status」"));
    let read_selection = || read_receipt(format!("在窗口「{title}」读取「验收状态」的选中项"));
    assert!(read_selection()?.contains("选中项 「未验收」"));
    let initial = serde_json::json!({"index": 0, "other": 0, "open": false, "changes": 0});
    expect_selection(&initial)?;
    for (option, reason) in [
        ("归档", "当前不可用"),
        ("复验", "实际匹配 2 个"),
        ("不存在", "实际匹配 0 个"),
    ] {
        let result = mocon(&[
            "--window-action",
            &format!("在窗口「{title}」把「验收状态」选为「{option}」"),
        ])?;
        assert!(
            !result.status.success() && String::from_utf8_lossy(&result.stderr).contains(reason),
            "{option}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        expect_selection(&initial)?;
    }
    let choose = format!("在窗口「{title}」把自动化 ID「test-status」选为「通过」");
    assert!(read_receipt(choose.clone())?.contains("已回读核对同一窗口的同一下拉框"));
    assert!(read_receipt(choose)?.contains("下拉框已选中请求的选项"));
    assert!(read_selection()?.contains("选中项 「通过」"));
    expect_selection(&serde_json::json!({"index": 1, "other": 0, "open": false, "changes": 1}))?;
    let choose = format!("在窗口「{title}」把「验收状态」选为自动化 ID「follow-up-b」");
    assert!(read_receipt(choose)?.contains("选中项 「复验」"));
    expect_selection(&serde_json::json!({"index": 3, "other": 0, "open": false, "changes": 2}))?;

    let click = format!("在窗口「{title}」点击「确认」，应看到「核对通过」");
    assert!(read_receipt(click.clone())?.contains("已核对同一窗口出现「核对通过」"));
    let repeat = mocon(&["--window-action", &click])?;
    assert!(
        !repeat.status.success()
            && String::from_utf8_lossy(&repeat.stderr).contains("操作前已看到")
    );
    Ok(())
}
