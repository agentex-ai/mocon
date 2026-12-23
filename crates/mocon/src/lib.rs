mod edge;
mod eval_compare;
#[cfg(feature = "foreground-worker")]
mod foreground;
mod harness_cli;
#[cfg(feature = "foreground-worker")]
mod mobile_workspace;
mod plugins;
mod run;
#[cfg(feature = "desktop")]
mod speech;
mod store;
#[cfg(feature = "desktop")]
mod ui;

pub fn launch() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    if let Some(mode) = args.next() {
        if mode == "--harness-run" || mode == "harness-run" {
            let root = data_root();
            return harness_cli::launch(args, root.as_deref());
        }
        if mode == "--byoc-daemon" || mode == "daemon" {
            use anyhow::Context;
            let (default_data, home_dir) = mocon_daemon::default_paths()?;
            let mut data_dir = data_root()
                .map(|r| r.join("byoc"))
                .unwrap_or(default_data);
            let mut explicit_listen: Option<std::net::SocketAddr> = None;
            let mut custom_ipc: Option<String> = None;
            let mut enable_tls = false;

            while let Some(flag) = args.next() {
                if flag == "--ipc" {
                    let raw = args
                        .next()
                        .context("用法：mocon --byoc-daemon [--ipc <UDS或具名管道>] [--data-dir <目录>]")?;
                    custom_ipc = Some(raw.to_string_lossy().into_owned());
                } else if flag == "--listen" {
                    let raw = args
                        .next()
                        .context("用法：mocon --byoc-daemon [--ipc <UDS或具名管道>] [--listen <IP:PORT>] [--data-dir <目录>] [--tls]")?;
                    explicit_listen = Some(
                        raw.to_string_lossy()
                            .parse()
                            .context("无效的 --listen 监听地址")?,
                    );
                } else if flag == "--data-dir" {
                    let raw = args
                        .next()
                        .context("用法：mocon --byoc-daemon [--ipc <UDS或具名管道>] [--data-dir <目录>]")?;
                    data_dir = std::path::PathBuf::from(raw);
                } else if flag == "--tls" {
                    enable_tls = true;
                } else {
                    anyhow::bail!(
                        "用法：mocon --byoc-daemon [--ipc <UDS或具名管道>] [--data-dir <目录>]"
                    );
                }
            }

            let legacy_root = data_root();
            let ipc_ep = match custom_ipc {
                Some(ref raw) => mocon_daemon::IpcEndpoint::parse(raw)?,
                None => mocon_daemon::default_ipc_endpoint(&data_dir),
            };
            let bootstrap_gw = match explicit_listen {
                Some(addr) => {
                    let scheme = if enable_tls { "https" } else { "http" };
                    format!("{scheme}://{addr}")
                }
                None => ipc_ep.to_uri(),
            };
            return tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()?
                .block_on(async move {
                    if let Some(root) = legacy_root {
                        let legacy_models = root.join("models.toml");
                        let db_path = data_dir.join("byoc-control.sqlite3");
                        if legacy_models.is_file() && !db_path.exists() {
                            if let Ok(store) = mocon_store::ByocStore::open(&db_path)
                                && let Ok(svc) = mocon_daemon::DaemonService::new(
                                    store,
                                    home_dir.clone(),
                                    bootstrap_gw,
                                )
                            {
                                let _ = svc
                                    .dispatch_rpc(
                                        "pool.import_models_toml",
                                        serde_json::json!({
                                            "path": legacy_models.to_string_lossy()
                                        }),
                                    )
                                    .await;
                            }
                        }
                    }
                    if let Some(listen) = explicit_listen {
                        mocon_daemon::bind_and_run_with_options(
                            listen, data_dir, home_dir, enable_tls,
                        )
                        .await
                    } else {
                        mocon_daemon::bind_and_run_ipc(ipc_ep, data_dir, home_dir).await
                    }
                });
        }
        if mode == "--mcp-server" {
            let (default_data, _) = mocon_daemon::default_paths()?;
            let data_dir = match args.next() {
                None => data_root().map(|r| r.join("byoc")).unwrap_or(default_data),
                Some(flag) if flag == "--data-dir" => {
                    let p = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("用法：mocon --mcp-server [--data-dir <目录>]"))?;
                    anyhow::ensure!(
                        args.next().is_none(),
                        "用法：mocon --mcp-server [--data-dir <目录>]"
                    );
                    std::path::PathBuf::from(p)
                }
                _ => anyhow::bail!("用法：mocon --mcp-server [--data-dir <目录>]"),
            };
            return tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(mocon_daemon::run_mcp_stdio_server(data_dir));
        }
        if mode == "--wiring-status"
            || mode == "--wire"
            || mode == "--unwire"
            || mode == "--wiring-heal"
            || mode == "wiring-status"
            || mode == "wire"
            || mode == "unwire"
            || mode == "wiring-heal"
        {
            use anyhow::Context;
            let (_, default_home) = mocon_daemon::default_paths()?;
            let home_dir = std::env::var_os("MOCON_WIRING_HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or(default_home);
            let gw_url = std::env::var("MOCON_GATEWAY_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:9527".to_owned());
            let mgr = mocon_agent_wiring::AgentWiringManager::new(home_dir);

            if mode == "--wiring-status" || mode == "wiring-status" {
                anyhow::ensure!(args.next().is_none(), "用法：mocon wiring-status");
                println!("{}", serde_json::to_string_pretty(&mgr.inspect_all(&gw_url))?);
                return Ok(());
            }
            if mode == "--wiring-heal" || mode == "wiring-heal" {
                anyhow::ensure!(args.next().is_none(), "用法：mocon wiring-heal");
                let healed = mgr.heal_drifted(&gw_url)?;
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({
                        "healed_count": healed.len(),
                        "healed": healed,
                    }))?
                );
                return Ok(());
            }
            let (Some(raw_agent), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon wire <agent> | mocon unwire <agent>");
            };
            let slug = raw_agent.to_str().context("Agent 名称需要 UTF-8")?;
            let kind = mocon_agent_wiring::ExternalAgentKind::parse(slug)?;
            let status = if mode == "--wire" || mode == "wire" {
                mgr.wire(kind, &gw_url, kind.default_virtual_key_id())?
            } else {
                mgr.unwire(kind, &gw_url)?
            };
            println!("{}", serde_json::to_string_pretty(&status)?);
            return Ok(());
        }
        if mode == "--byoc-plugin" || mode == "plugin" {
            let sub_args: Vec<String> = args
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
            return mocon_plugin_market::run_plugin_cli_from_args(sub_args);
        }
        if mode == "--byoc-migrate-legacy-plugins" {
            let (_, home_dir) = mocon_daemon::default_paths()?;
            let mut plugins_dir = std::path::PathBuf::from("plugins");
            let mut market_root = home_dir.join(".mocon-marketplace");
            while let Some(flag) = args.next() {
                if flag == "--plugins-dir" {
                    let p = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--plugins-dir 需要 <目录>"))?;
                    plugins_dir = std::path::PathBuf::from(p);
                } else if flag == "--market-dir" {
                    let m = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--market-dir 需要 <目录>"))?;
                    market_root = std::path::PathBuf::from(m);
                } else {
                    anyhow::bail!(
                        "用法：mocon --byoc-migrate-legacy-plugins [--plugins-dir plugins] [--market-dir <目录>]"
                    );
                }
            }
            let mgr = mocon_plugin_market::PluginRegistryManager::new(&market_root)?;
            let summary = mgr.migrate_legacy_plugins_dir(&plugins_dir, None)?;
            println!("{}", serde_json::to_string_pretty(&summary)?);
            return Ok(());
        }
        if mode == "--byoc-status" || mode == "status" || mode == "pair-code" {
            let is_pair_code = mode == "pair-code";
            let (default_data, _) = mocon_daemon::default_paths()?;
            let mut daemon_target = std::env::var("MOCON_DAEMON_URL")
                .or_else(|_| std::env::var("AGENTEX_IPC"))
                .unwrap_or_else(|_| mocon_daemon::default_ipc_endpoint(&default_data).to_uri());
            if let Some(flag) = args.next() {
                anyhow::ensure!(
                    flag == "--daemon" || flag == "--ipc",
                    "用法：mocon status|pair-code [--ipc <UDS或具名管道>]"
                );
                let u = args
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("{flag:?} 需要参数"))?;
                daemon_target = u.to_string_lossy().into_owned();
            }
            return tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async move {
                    if daemon_target.starts_with("http://") || daemon_target.starts_with("https://")
                    {
                        let client = reqwest::Client::builder().no_proxy().build()?;
                        if is_pair_code {
                            let resp: serde_json::Value = client
                                .post(format!("{}/rpc", daemon_target.trim_end_matches('/')))
                                .json(&serde_json::json!({
                                    "jsonrpc": "2.0",
                                    "id": 1,
                                    "method": "fabric.pair.create_short_code",
                                    "params": {}
                                }))
                                .send()
                                .await?
                                .json()
                                .await?;
                            println!("{}", serde_json::to_string_pretty(&resp["result"])?);
                        } else {
                            let st: serde_json::Value = client
                                .get(format!(
                                    "{}/api/v1/state",
                                    daemon_target.trim_end_matches('/')
                                ))
                                .send()
                                .await?
                                .json()
                                .await?;
                            println!("{}", serde_json::to_string_pretty(&st)?);
                        }
                    } else {
                        let ep = mocon_daemon::IpcEndpoint::parse(&daemon_target)?;
                        if is_pair_code {
                            let res = mocon_daemon::ipc_rpc_call(
                                &ep,
                                "fabric.pair.create_short_code",
                                serde_json::json!({}),
                                None,
                            )
                            .await?;
                            println!("{}", serde_json::to_string_pretty(&res)?);
                        } else {
                            let resp = mocon_daemon::ipc_http_request(
                                &ep,
                                "GET",
                                "/api/v1/state",
                                None,
                                None,
                            )
                            .await?;
                            let st: serde_json::Value = resp.json()?;
                            println!("{}", serde_json::to_string_pretty(&st)?);
                        }
                    }
                    Ok(())
                });
        }
        if mode == "audit-export" || mode == "backup-encrypted" {
            let is_audit = mode == "audit-export";
            let (default_data, _) = mocon_daemon::default_paths()?;
            let mut daemon_target = std::env::var("MOCON_DAEMON_URL")
                .or_else(|_| std::env::var("AGENTEX_IPC"))
                .unwrap_or_else(|_| mocon_daemon::default_ipc_endpoint(&default_data).to_uri());
            let mut passphrase: Option<String> = None;
            let mut out_path: Option<std::path::PathBuf> = None;
            while let Some(flag) = args.next() {
                if flag == "--daemon" || flag == "--ipc" {
                    let u = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--ipc / --daemon 需要参数"))?;
                    daemon_target = u.to_string_lossy().into_owned();
                } else if flag == "--passphrase" && !is_audit {
                    let p = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--passphrase 需要 <口令>"))?;
                    passphrase = Some(p.to_string_lossy().into_owned());
                } else if flag == "--out" {
                    let f = args
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("--out 需要 <文件路径>"))?;
                    out_path = Some(std::path::PathBuf::from(f));
                } else {
                    anyhow::bail!(
                        "用法：mocon audit-export [--ipc <端点>] [--out <文件>] | mocon backup-encrypted [--ipc <端点>] [--passphrase <口令>] [--out <文件>]"
                    );
                }
            }
            return tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(async move {
                    let is_http = daemon_target.starts_with("http://")
                        || daemon_target.starts_with("https://");
                    if is_audit {
                        let resp_json: serde_json::Value = if is_http {
                            let client = reqwest::Client::builder().no_proxy().build()?;
                            client
                                .get(format!(
                                    "{}/api/v1/audit/export",
                                    daemon_target.trim_end_matches('/')
                                ))
                                .send()
                                .await?
                                .json()
                                .await?
                        } else {
                            let ep = mocon_daemon::IpcEndpoint::parse(&daemon_target)?;
                            mocon_daemon::ipc_http_request(
                                &ep,
                                "GET",
                                "/api/v1/audit/export",
                                None,
                                None,
                            )
                            .await?
                            .json()?
                        };
                        let bundle: mocon_store::VerifiableAuditExportBundle =
                            serde_json::from_value(resp_json["verifiable_bundle"].clone())?;
                        let report = mocon_store::verify_exported_audit_bundle(&bundle);
                        anyhow::ensure!(
                            report.valid,
                            "导出审计包离线 SHA-256 链校验失败 (broken_at_id={:?})",
                            report.broken_at_id
                        );
                        let formatted = serde_json::to_string_pretty(&bundle)?;
                        if let Some(p) = out_path {
                            std::fs::write(&p, &formatted)?;
                        }
                        println!("{formatted}");
                    } else {
                        let res_val: serde_json::Value = if is_http {
                            let client = reqwest::Client::builder().no_proxy().build()?;
                            let rpc_resp: serde_json::Value = client
                                .post(format!("{}/rpc", daemon_target.trim_end_matches('/')))
                                .json(&serde_json::json!({
                                    "jsonrpc": "2.0",
                                    "id": 1,
                                    "method": "system.backup.export_encrypted",
                                    "params": { "passphrase": passphrase }
                                }))
                                .send()
                                .await?
                                .json()
                                .await?;
                            if let Some(err) = rpc_resp.get("error").filter(|e| !e.is_null()) {
                                anyhow::bail!("加密灾备导出失败: {err}");
                            }
                            rpc_resp["result"].clone()
                        } else {
                            let ep = mocon_daemon::IpcEndpoint::parse(&daemon_target)?;
                            mocon_daemon::ipc_rpc_call(
                                &ep,
                                "system.backup.export_encrypted",
                                serde_json::json!({ "passphrase": passphrase }),
                                None,
                            )
                            .await?
                        };
                        let formatted = serde_json::to_string_pretty(&res_val)?;
                        if let Some(p) = out_path {
                            std::fs::write(&p, &formatted)?;
                        }
                        println!("{formatted}");
                    }
                    Ok(())
                });
        }
        if mode == "--plugins" {
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return plugins::cli::launch(&root, args);
        }
        if mode == "--verify-history-backup" {
            let (Some(source), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --verify-history-backup <备份.sqlite3>");
            };
            store::History::verify_backup(std::path::Path::new(&source))?;
            println!("任务历史备份校验通过");
            return Ok(());
        }
        if mode == "--list-backup-tasks" {
            let (Some(source), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --list-backup-tasks <备份.sqlite3>");
            };
            let snapshot = store::HistoryBackup::open(std::path::Path::new(&source))?;
            let tasks: Vec<_> = snapshot
                .tasks()?
                .into_iter()
                .map(|task| serde_json::json!({"id":task.id,"title":task.title}))
                .collect();
            println!("{}", serde_json::to_string_pretty(&tasks)?);
            return Ok(());
        }
        if mode == "--preview-history-restore" {
            let (Some(source), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --preview-history-restore <备份.sqlite3 | --previous>");
            };
            let source = if source == "--previous" {
                use anyhow::Context;
                let root = data_root().context("找不到应用数据目录")?;
                store::History::restore_point(&root)?
                    .context("没有可用的恢复前历史库")?
                    .path()
                    .to_owned()
            } else {
                std::path::PathBuf::from(source)
            };
            let backup = store::HistoryBackup::open(&source)?;
            println!("{}", serde_json::to_string_pretty(&backup.preview_restore()?)?);
            return Ok(());
        }
        if mode == "--restore-history" {
            use anyhow::Context;

            let usage = "用法：mocon --restore-history <备份.sqlite3> [--task <任务编号>] | mocon --restore-history --previous";
            let source = args.next().context(usage)?;
            let task = match (args.next(), args.next(), args.next()) {
                (None, None, None) => None,
                (Some(flag), Some(task), None) if flag == "--task" => Some(
                    task.to_str()
                        .and_then(|id| id.parse::<i64>().ok())
                        .filter(|&id| id > 0)
                        .context("任务编号须为正整数")?,
                ),
                _ => anyhow::bail!(usage),
            };
            let root = data_root().context("找不到应用数据目录")?;
            if source == "--previous" {
                anyhow::ensure!(task.is_none(), "{usage}");
                store::History::restore_previous(&root)?;
                println!("已恢复先前的历史。请重新启动 Mocon。");
                return Ok(());
            }
            let source = std::path::Path::new(&source);
            if let Some(task) = task {
                let id = store::History::restore_task(source, &root, task)?;
                println!("已恢复为新任务 {id}");
            } else {
                std::fs::create_dir_all(&root)?;
                store::History::restore(source, &root)?;
                println!("已切换到恢复后的历史库。请重新启动 Mocon。");
            }
            return Ok(());
        }
        if mode == "--inspect-skill" {
            let (Some(source), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --inspect-skill <SKILL.md、ZIP 或 GitHub 链接>");
            };
            let preview =
                if let Some(link) = source.to_str().filter(|source| source.contains("://")) {
                    plugins::market::GithubSkill::parse(link)?.preview_blocking()?
                } else {
                    plugins::market::inspect_skill(std::path::Path::new(&source))?
                };
            if data_root().is_some_and(|root| plugins::load(&root.join("plugins")).skill_audit) {
                let mut details = serde_json::to_value(&preview)?;
                details["inspection"] = serde_json::to_value(preview.inspect_details()?)?;
                println!("{}", serde_json::to_string_pretty(&details)?);
            } else {
                println!("{}", serde_json::to_string_pretty(&preview)?);
            }
            return Ok(());
        }
        if mode == "--install-skill" || mode == "--update-skill" || mode == "--rollback-skill" {
            use anyhow::Context;

            let usage = "用法：mocon (--install-skill | --update-skill) <文件或 GitHub 链接> [--sha256 <预览摘要>] | mocon --rollback-skill <技能标识>";
            let argument = args.next().context(usage)?;
            let link = argument
                .to_str()
                .filter(|source| mode != "--rollback-skill" && source.contains("://"));
            let remote = if let Some(link) = link {
                let (Some(flag), Some(digest), None) = (args.next(), args.next(), args.next())
                else {
                    anyhow::bail!("请先预览 GitHub 技能，再提供 --sha256 <预览摘要>")
                };
                anyhow::ensure!(flag == "--sha256", "{usage}");
                let digest = digest
                    .to_str()
                    .filter(|digest| {
                        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
                    })
                    .context("请输入 mocon --inspect-skill 返回的 SHA-256 摘要")?;
                let preview = plugins::market::GithubSkill::parse(link)?.preview_blocking()?;
                anyhow::ensure!(
                    preview.sha256.eq_ignore_ascii_case(digest),
                    "下载内容与已预览的摘要不符，请重新预览"
                );
                Some(preview)
            } else {
                anyhow::ensure!(args.next().is_none(), "{usage}");
                None
            };
            let root = data_root().context("找不到应用数据目录")?;
            if mode == "--install-skill" {
                std::fs::create_dir_all(root.join("plugins"))?;
            }
            let _lock = store::History::execution_lock(&root.join("execution.sqlite3"))
                .context("请先退出使用该数据目录的桌面或边缘服务")?;
            if let Some(preview) = remote {
                let update = mode == "--update-skill";
                preview.apply(&root, update)?;
                let action = if update { "更新" } else { "导入" };
                println!("已{action}技能「{}」", preview.id);
            } else if mode == "--install-skill" {
                let id = plugins::market::install_skill(&root, std::path::Path::new(&argument))?;
                println!("已导入技能「{id}」");
            } else if mode == "--update-skill" {
                let id =
                    plugins::market::update_skill(&root, None, std::path::Path::new(&argument))?;
                println!("已更新技能「{id}」");
            } else {
                let id = argument.to_str().context("技能标识需要 UTF-8")?;
                plugins::market::rollback_skill(&root, id)?;
                println!("已将技能「{id}」切换到上一版");
            }
            return Ok(());
        }
        if mode == "--run-text-plugin" {
            let (Some(id), Some(text), None) = (args.next(), args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --run-text-plugin <插件标识> <自然语言文本>");
            };
            let id = id
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("插件标识需要 UTF-8"))?;
            let text = text
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("插件输入需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            print!(
                "{}",
                plugins::run_text_tool(&root.join("plugins"), id, text)?
            );
            return Ok(());
        }
        if mode == "--web-action" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --web-action <自然语言网页操作>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("网页操作请求需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            let path = plugins::web_action::save(
                instruction,
                &root.join("plugins"),
                &std::env::current_dir()?,
            )?;
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--window-action" {
            #[cfg(windows)]
            {
                let (Some(instruction), None) = (args.next(), args.next()) else {
                    anyhow::bail!("用法：mocon --window-action <自然语言窗口操作>");
                };
                let instruction = instruction
                    .to_str()
                    .ok_or_else(|| anyhow::anyhow!("窗口操作请求需要 UTF-8"))?;
                let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
                let path = plugins::window_action::save(
                    instruction,
                    &root.join("plugins"),
                    &std::env::current_dir()?,
                )?;
                println!("{}", path.display());
                return Ok(());
            }
            #[cfg(not(windows))]
            anyhow::bail!("此窗口操作入口需要 Windows UI Automation");
        }
        #[cfg(windows)]
        if mode == "--window-action-worker" {
            let (Some(plugins), Some(receipt), None) = (args.next(), args.next(), args.next())
            else {
                anyhow::bail!("窗口操作进程缺少插件目录或记录路径");
            };
            return plugins::window_action::worker(
                std::path::Path::new(&plugins),
                std::path::Path::new(&receipt),
            );
        }
        if mode == "--web-screenshot" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --web-screenshot <自然语言截图请求>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("截图请求需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            let path = plugins::web_capture::save(
                instruction,
                &root.join("plugins"),
                &std::env::current_dir()?,
            )?;
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--open-project" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --open-project <自然语言网页项目请求>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("网页项目请求需要 UTF-8"))?;
            return plugins::software::host::run(
                instruction,
                &std::env::current_dir()?,
                data_root().as_deref(),
            );
        }
        if mode == "--organize-files" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --organize-files <自然语言整理请求>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("整理请求需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            plugins::local_command::Kind::OrganizeFiles.require(&root.join("plugins"))?;
            match plugins::organize_files::organize(instruction, &std::env::current_dir()?)? {
                Some(report) => println!(
                    "已核对 {} 份文件。操作记录位于 {}",
                    report.moved,
                    report.receipt.display()
                ),
                None => println!("所选文件夹没有需要整理的普通文件。"),
            }
            return Ok(());
        }
        if mode == "--mail" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --mail <自然语言邮件指令>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("邮件请求需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            let result = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?
                .block_on(plugins::mail::run(&root, instruction))?;
            println!("{result}");
            return Ok(());
        }
        if mode == "--calendar-event" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon --calendar-event <自然语言日程请求>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("日程请求需要 UTF-8"))?;
            cli_workflow(plugins::WorkflowKind::CalendarEvent)?;
            let path = plugins::calendar_event::save(instruction, &std::env::current_dir()?)?;
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--knowledge-site" {
            let instruction = args.next().ok_or_else(|| {
                anyhow::anyhow!("用法：mocon --knowledge-site <自然语言指令> [文本文件…]")
            })?;
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("知识库网页请求需要 UTF-8"))?;
            if let Some(title) = plugins::library_site::export_title(instruction) {
                anyhow::ensure!(args.next().is_none(), "导出已建知识库时请只提供知识库名称");
                let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
                let installed = plugins::load(&root.join("plugins"));
                anyhow::ensure!(
                    installed
                        .workflows
                        .iter()
                        .any(|workflow| workflow.kind == plugins::WorkflowKind::LocalSearch),
                    "请启用本地资料检索插件"
                );
                let history = store::History::open_read_only(&store::History::path(&root)?)?;
                let path = plugins::library_site::save_library(
                    &history,
                    title,
                    &std::env::current_dir()?,
                )?;
                println!("{}", path.display());
                return Ok(());
            }
            cli_workflow(plugins::WorkflowKind::LibrarySite)?;
            let paths: Vec<_> = args.take(run::MAX_ATTACHMENTS + 1).collect();
            let directory = std::env::current_dir()?;
            let path = if paths.is_empty() {
                plugins::library_site::save_folder(instruction, &directory)?
            } else {
                anyhow::ensure!(
                    paths.len() <= run::MAX_ATTACHMENTS,
                    "请选择 1–{} 份资料",
                    run::MAX_ATTACHMENTS
                );
                let files = paths
                    .iter()
                    .map(|file| run::Attachment::read(std::path::Path::new(file)))
                    .collect::<anyhow::Result<Vec<_>>>()?;
                plugins::library_site::save(instruction, &files, &directory)?
            };
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--fill-pdf" {
            use anyhow::Context;

            let (Some(file), Some(instruction), None) = (args.next(), args.next(), args.next())
            else {
                anyhow::bail!("用法：mocon --fill-pdf <PDF 原件> <自然语言填写请求>");
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("PDF 表单请求需要 UTF-8"))?;
            let workflow = cli_workflow(plugins::WorkflowKind::PdfForm)?;
            let backend = workflow
                .pdf_forms
                .as_ref()
                .context("请启用 filens 并配置 PDF 表单组件")?;
            let result = plugins::pdf_forms::local(
                instruction,
                std::path::Path::new(&file),
                backend,
                &std::env::current_dir()?,
            )?;
            println!("{result}");
            return Ok(());
        }
        if mode == "--replace-word" || mode == "--fill-word-template" || mode == "--edit-excel" {
            let (format, workflow) = if mode == "--edit-excel" {
                (run::DocumentFormat::Xlsx, plugins::WorkflowKind::ExcelEdit)
            } else {
                (
                    run::DocumentFormat::Docx,
                    plugins::WorkflowKind::WordReplace,
                )
            };
            let (Some(file), Some(instruction), None) = (args.next(), args.next(), args.next())
            else {
                anyhow::bail!(
                    "用法：mocon {} <.{} 原件> <自然语言修改请求>",
                    mode.to_string_lossy(),
                    format.extension()
                );
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("修改请求需要 UTF-8"))?;
            let fill_instruction;
            let instruction = if mode == "--fill-word-template"
                && plugins::office::word_template_instruction(instruction).is_none()
            {
                fill_instruction =
                    format!("{}：{instruction}", plugins::office::WORD_TEMPLATE_COMMAND);
                &fill_instruction
            } else {
                instruction
            };
            cli_workflow(workflow)?;
            let path = plugins::office::save_original_edit(
                instruction,
                std::path::Path::new(&file),
                &std::env::current_dir()?,
                format,
            )?;
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--cad-plate" || mode == "--pcb-board" {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon {} <自然语言板件请求>", mode.to_string_lossy());
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("板件请求需要 UTF-8"))?;
            let directory = std::env::current_dir()?;
            let path = if mode == "--cad-plate" {
                cli_workflow(plugins::WorkflowKind::CadPlate)?;
                plugins::cad_plate::save(instruction, &directory)?
            } else {
                cli_workflow(plugins::WorkflowKind::PcbBoard)?;
                plugins::pcb_board::save(instruction, &directory)?
            };
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--video-frame"
            || mode == "--video-trim"
            || mode == "--video-subtitles"
            || mode == "--short-film"
        {
            let (Some(instruction), None) = (args.next(), args.next()) else {
                anyhow::bail!("用法：mocon {} <自然语言视频请求>", mode.to_string_lossy());
            };
            let instruction = instruction
                .to_str()
                .ok_or_else(|| anyhow::anyhow!("视频请求需要 UTF-8"))?;
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            let plugins = root.join("plugins");
            let directory = std::env::current_dir()?;
            let path = match mode.to_str() {
                Some("--short-film") => {
                    plugins::short_film::save(instruction, &plugins, &directory)?
                }
                Some("--video-subtitles") => {
                    plugins::local_video::save_subtitles(instruction, &plugins, &directory)?
                }
                Some("--video-frame") => {
                    plugins::local_video::Kind::Frame.save(instruction, &plugins, &directory)?
                }
                _ => plugins::local_video::Kind::Clip.save(instruction, &plugins, &directory)?,
            };
            println!("{}", path.display());
            return Ok(());
        }
        if mode == "--connect" || mode == "--invite-phone" {
            let endpoint = args
                .next()
                .map(|value| {
                    value
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("HTTPS 地址需要 UTF-8"))
                })
                .transpose()?;
            anyhow::ensure!(
                args.next().is_none(),
                "用法：mocon --connect [--local | --mesh | --remote | --relay | HTTPS 地址]"
            );
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return edge::invite_phone(root, endpoint.as_deref());
        }
        if mode == "--relay" || mode == "--relay-service" {
            let host = args
                .next()
                .and_then(|host| host.into_string().ok())
                .ok_or_else(|| {
                    anyhow::anyhow!("用法：mocon --relay 或 --relay-service <公网主机名> [端口]")
                })?;
            let port = args
                .next()
                .map(|port| port.to_string_lossy().parse::<u16>())
                .transpose()?;
            anyhow::ensure!(
                args.next().is_none(),
                "用法：mocon --relay 或 --relay-service <公网主机名> [端口]"
            );
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return edge::launch_relay(root, &host, port, mode == "--relay-service");
        }
        if mode == "--connect-relay" {
            anyhow::ensure!(args.next().is_none(), "用法：mocon --connect-relay");
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return edge::join_relay(&root);
        }
        if mode == "--pair-device" {
            let name = args
                .next()
                .map(|value| {
                    value
                        .into_string()
                        .map_err(|_| anyhow::anyhow!("设备名需要 UTF-8"))
                })
                .transpose()?;
            anyhow::ensure!(args.next().is_none(), "用法：mocon --pair-device [设备名]");
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return edge::launch_pairing(&root, name);
        }
        if mode == "--share-file" {
            let path = args
                .next()
                .ok_or_else(|| anyhow::anyhow!("用法：mocon --share-file <文件> <接收设备 ID>"))?;
            let recipient = args
                .next()
                .and_then(|id| id.into_string().ok())
                .ok_or_else(|| anyhow::anyhow!("用法：mocon --share-file <文件> <接收设备 ID>"))?;
            anyhow::ensure!(
                args.next().is_none(),
                "用法：mocon --share-file <文件> <接收设备 ID>"
            );
            return edge::launch_share(path.into(), recipient);
        }
        if mode == "--edge" || mode == "--worker" {
            let allow_lan = match args.next() {
                None => false,
                Some(option) if mode == "--edge" && option == "--lan" => true,
                _ => anyhow::bail!("用法：mocon --edge [--lan] | --worker"),
            };
            anyhow::ensure!(
                args.next().is_none(),
                "用法：mocon --edge [--lan] | --worker"
            );
            let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
            return if mode == "--edge" {
                edge::launch(root, allow_lan)
            } else {
                edge::launch_worker(root)
            };
        }
    }
    #[cfg(feature = "desktop")]
    return ui::launch();
    #[cfg(not(feature = "desktop"))]
    anyhow::bail!(
        "用法：mocon --plugins help | --connect [--local | --mesh | --remote | --relay | HTTPS 地址] | --worker | --edge [--lan] | --verify-history-backup <备份.sqlite3> | --restore-history <备份.sqlite3> | --relay <主机名> [端口] | --relay-service <主机名> [端口] | --pair-device [设备名] | --share-file <文件> <接收设备 ID> | --update-skill <SKILL.md> | --rollback-skill <技能标识> | --run-text-plugin <插件标识> <自然语言文本> | --window-action <自然语言窗口操作> | --web-action <自然语言网页操作> | --web-screenshot <自然语言截图请求> | --open-project <自然语言网页项目请求> | --organize-files <自然语言整理请求> | --mail <自然语言邮件指令> | --calendar-event <自然语言日程请求> | --knowledge-site <自然语言指令> [文本文件…] | --fill-pdf <PDF 原件> <自然语言填写请求> | --replace-word <Word 原件> <自然语言替换请求> | --fill-word-template <Word 模板> <自然语言填写请求> | --edit-excel <Excel 原件> <自然语言修改请求> | --cad-plate <自然语言板件请求> | --pcb-board <自然语言板框请求> | --video-frame <自然语言截帧请求> | --video-trim <自然语言剪辑请求> | --video-subtitles <自然语言字幕处理请求> | --short-film <自然语言短剧请求>"
    );
}

fn cli_workflow(kind: plugins::WorkflowKind) -> anyhow::Result<plugins::Workflow> {
    let root = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
    let installed = plugins::load(&root.join("plugins"));
    plugins::workflow_for_kind(&installed.workflows, kind).cloned()
}

pub fn evaluate(command: &str) -> anyhow::Result<()> {
    if command == "longmemeval" {
        return store::memory::longmemeval::evaluate();
    }
    if command == "compare" {
        return eval_compare::compare_from_env();
    }
    if command == "release-check" {
        return eval_compare::release_from_env();
    }
    if command == "--help" || command == "-h" {
        println!(
            "用法：mocon-eval <intent|document|quote|skill|memory|longmemeval|compare|release-check|batch> 或 mocon-eval skill-samples [样本清单.json]"
        );
        return Ok(());
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            match command {
                "intent" => plugins::intent::eval::evaluate().await,
                "document" => edge::document_eval::evaluate().await,
                "quote" => run::quote_eval::evaluate_from_env().await,
                "skill" => run::skill_eval::evaluate_from_env().await,
                "memory" => plugins::memory_eval::evaluate().await,
                "batch" => eval_compare::batch_from_env().await,
                _ => {
                    anyhow::bail!(
                        "用法：mocon-eval <intent|document|quote|skill|memory|longmemeval|compare|release-check|batch> 或 mocon-eval skill-samples [样本清单.json]"
                    )
                }
            }
        })
}

pub fn skill_samples(source: Option<&std::path::Path>) -> anyhow::Result<()> {
    let data = data_root().ok_or_else(|| anyhow::anyhow!("找不到应用数据目录"))?;
    let versions = match source {
        Some(source) => vec![run::skill_eval::import_dataset(&data, source)?],
        None => run::skill_eval::saved_datasets(&data)?,
    };
    println!("MOCON_SKILL_SAMPLES_JSON={}", serde_json::to_string(&versions)?);
    Ok(())
}

fn data_root() -> Option<std::path::PathBuf> {
    std::env::var_os("MOCON_HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("ai", "agentex", "mocon")
                .map(|dirs| dirs.data_local_dir().into())
        })
}
