use super::*;

#[derive(Clone)]
pub(crate) struct DesktopPeer {
    pub connection: HomeConnection,
    pub device_id: String,
}

impl DesktopPeer {
    pub(crate) fn has_pairing(root: &std::path::Path) -> bool {
        pairing::has_saved(&root.join("shared-workspace"))
    }

    pub(crate) async fn connect(root: &std::path::Path, invite: Option<String>) -> Result<Self> {
        let profile = root.join("shared-workspace");
        if let Some(invite) = invite {
            pairing::pair(&profile, &invite, &pairing::device_name()).await?;
        }
        let (connection, device_id) = pairing::saved_device(&profile)?;
        Ok(Self {
            connection,
            device_id: device_id.context("配对记录缺少设备标识，请重新加入")?,
        })
    }

    pub(crate) fn forget(root: &std::path::Path) -> Result<()> {
        pairing::forget(&root.join("shared-workspace"))
    }

    pub(crate) async fn serve(
        &self,
        root: &std::path::Path,
        stop: oneshot::Receiver<()>,
    ) -> Result<()> {
        let _lock = History::execution_lock(&root.join("shared-workspace/execution.sqlite3"))?;
        let worker = worker::Worker::open_connection(root, self.connection.clone())?;
        worker
            .serve(async {
                let _ = stop.await;
                Ok(())
            })
            .await?;
        Ok(())
    }
}

#[cfg(test)]
pub(crate) async fn test_peer_home(
    root: PathBuf,
) -> Result<(
    [DeviceInvite; 2],
    oneshot::Sender<()>,
    tokio::task::JoinHandle<Result<()>>,
)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let mut host = Host::open(root)?;
    let lan = lan::Lan::bind(&host.root, std::net::Ipv4Addr::LOCALHOST, 0).await?;
    let mut invite = || {
        make_invite(&mut host, Some(&lan.site), None, RemoteAccess::None)
            .map_err(|error| anyhow::anyhow!(error.message))
    };
    let invites = [invite()?, invite()?];
    let (stop, stopped) = oneshot::channel();
    let service = tokio::spawn(serve(
        listener,
        HeaderValue::from_static("Bearer desktop-peer-integration-test"),
        host,
        Some(lan),
        None,
        async {
            let _ = stopped.await;
        },
    ));
    Ok((invites, stop, service))
}

#[derive(Clone)]
pub(crate) struct DesktopHome {
    commands: mpsc::WeakSender<Command>,
    admin: (SocketAddr, HeaderValue),
}

#[derive(Clone)]
pub(crate) struct DeviceInvite {
    pub link: url::Url,
    pub expires_at: i64,
    pub remote: RemoteAccess,
    digest: [u8; 32],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RemoteAccess {
    None,
    Mesh,
    Relay,
}

#[derive(Default)]
pub(crate) struct DesktopView {
    pub active: Option<(i64, i64)>,
    pub executor: Option<(String, String)>,
    pub relay_connected: bool,
    pub workers: Vec<(String, String)>,
    pub devices: Vec<(String, String)>,
    pub file_shares: Vec<resources::DesktopFileShare>,
    pub captures: Vec<crate::store::PhotoRequest>,
    pub recording: bool,
    pub can_start: bool,
    pub can_queue: bool,
    pub queue_wait: Vec<(i64, super::QueueWait)>,
}

pub(crate) enum DesktopAction {
    Cancel,
    Continue(Option<run::UserAnswer>),
    Retry,
    RetryAutomation { scope: String, original: i64 },
    Regenerate,
    SelectReply,
    Handoff(String),
    RequestCapture(String, crate::store::CaptureKind),
    CancelCapture(String, crate::store::CaptureKind),
}

impl DesktopHome {
    pub(super) async fn command<T: Send + 'static>(
        &self,
        action: impl FnOnce(&mut Host) -> ApiResult<T> + Send + 'static,
    ) -> Result<T> {
        let client = self.commands.upgrade().context("家庭节点已退出")?;
        dispatch(client, action)
            .await
            .map_err(|error| anyhow::anyhow!(error.message))
    }

    pub(crate) async fn configure_provider_maintenance(
        &self,
        expected: std::collections::BTreeSet<String>,
        paused: std::collections::BTreeSet<String>,
    ) -> Result<std::collections::BTreeSet<String>> {
        self.command(move |host| {
            let _reload = host
                .plugin_reload
                .clone()
                .try_acquire_owned()
                .map_err(|_| ApiError::conflict("正在重新加载插件"))?;
            let config = host
                .model_config
                .clone()
                .ok_or_else(|| ApiError::conflict("家庭节点没有加载模型配置"))?
                .with_paused_providers(paused.clone())
                .map_err(ApiError::input)?;
            let next =
                plugins::save_provider_maintenance(&host.root, host.gateway()?, &expected, paused)
                    .map_err(ApiError::input)?;
            let saved = next.paused_providers().clone();
            host.model_config = Some(config);
            host.gateway = Some(next);
            host.updates.send_replace(());
            host.record_audit(crate::store::EdgeAuditAction::ConfigReloaded, None);
            Ok(saved)
        })
        .await
    }

    pub(crate) async fn invite(&self, current: Option<DeviceInvite>) -> Result<DeviceInvite> {
        self.command(move |host| {
            let (remote, access) = match (&host.relay_site, &host.mesh_site) {
                (Some(relay), _) => (Some(relay.clone()), RemoteAccess::Relay),
                (None, Some(mesh)) => (Some(mesh.clone()), RemoteAccess::Mesh),
                (None, None) => (None, RemoteAccess::None),
            };
            if let Some(invite) = current
                && invite.remote == access
                && host.history.edge_invite_available(&invite.digest)?
            {
                return Ok(invite);
            }
            let lan = host.lan_site.clone();
            make_invite(host, lan.as_ref(), remote.as_ref(), access)
        })
        .await
    }

    pub(crate) async fn enable_relay(&self, link: &str) -> Result<DeviceInvite> {
        relay::enable_at(self.admin.0, self.admin.1.clone(), link).await?;
        self.invite(None).await
    }

    pub(crate) async fn view(&self, task: Option<i64>) -> Result<DesktopView> {
        self.command(move |host| host.desktop_view(task)).await
    }

    pub(crate) async fn workflow_inbox_report(
        &self,
        id: String,
        before: Option<i64>,
    ) -> Result<(super::WorkflowInboxReport, crate::store::AutomationPage)> {
        let (report, source) = self
            .command(move |host| {
                Ok((
                    super::inbox::report(host, &id)?,
                    super::inbox::history_source(host, &id)?,
                ))
            })
            .await?;
        Ok((report, super::inbox::read_history(source, before).await?))
    }

    pub(crate) async fn branch_before(
        &self,
        task: i64,
        turn: i64,
    ) -> Result<(i64, Record, Vec<Attachment>)> {
        self.command(move |host| {
            let id = host
                .history
                .edge_run_id(turn)?
                .ok_or_else(ApiError::missing)?;
            let source = host.run(&id)?;
            if source.task != task || !host.can_branch(&source) {
                return Err(ApiError::conflict("这条运行当前无法编辑为新任务"));
            }
            let key = devices::secret()?;
            let id = host
                .history
                .edge_branch(&source, key.as_bytes(), true)?
                .context("无法创建分支")?;
            let task = host.task_ref(&id)?.row;
            let selected = host
                .history
                .pending_branch_source(task)?
                .context("分支草稿不可用")?;
            let attachments = host.history.attachments(&selected)?;
            host.updates.send_replace(());
            Ok((task, selected, attachments))
        })
        .await
    }

    pub(crate) async fn set_webhook_enabled(
        &self,
        directory: PathBuf,
        name: String,
        previous: bool,
    ) -> Result<()> {
        let owner = self.admin.1.clone();
        self.command(move |host| webhooks::set_enabled(host, &directory, &name, previous, &owner))
            .await
    }

    pub(crate) async fn run_webhook_sample(
        &self,
        directory: PathBuf,
        trigger: crate::plugins::webhook::Trigger,
        sample: String,
    ) -> Result<(i64, i64)> {
        self.command(move |host| {
            webhooks::run_sample(host, &directory, &trigger, sample.as_bytes())
        })
        .await
    }

    pub(crate) async fn import_library(
        &self,
        instruction: String,
        files: Vec<Attachment>,
    ) -> Result<i64> {
        self.command(move |host| {
            let key = devices::secret()?;
            let digest = fingerprint(&("desktop-library", &key))?;
            Ok(host
                .create_library(&instruction, &files, &key, &digest)?
                .task)
        })
        .await
    }

    pub(crate) async fn create_reminder(&self, instruction: String) -> Result<String> {
        self.command(move |host| {
            let key = devices::secret()?;
            let digest = fingerprint(&("desktop-text-reminder", &instruction))?;
            let (_, saved) = host.create_text_reminder(&instruction, &key, &digest)?;
            let due = saved.plan.due.context("新提醒缺少触发时间")?;
            Ok(crate::plugins::scheduler::reminder_label(due)?)
        })
        .await
    }

    pub(crate) async fn create_native_file(
        &self,
        task: Option<i64>,
        workflow_id: Option<String>,
        instruction: String,
        files: Vec<Attachment>,
    ) -> Result<(i64, i64)> {
        let (job, key, digest) = self
            .command(move |host| {
                host.available()?;
                let selected = workflow_id
                    .as_deref()
                    .map(|id| {
                        host.workflows
                            .iter()
                            .find(|workflow| workflow.id == id)
                            .ok_or_else(|| ApiError::bad("已选择的本机文件工作流不可用"))
                    })
                    .transpose()?;
                let (kind, files) = if office::continuation_instruction(&instruction).is_some() {
                    if !files.is_empty() {
                        return Err(ApiError::bad(office::CONTINUATION_ATTACHMENTS));
                    }
                    let (kind, previous) = office::continue_previous(
                        &host.history,
                        task,
                        &host.workflows,
                        selected,
                        &instruction,
                    )
                    .map_err(ApiError::input)?;
                    (kind, vec![previous])
                } else {
                    let kind = selected
                        .and_then(|workflow| NativeFile::for_instruction(workflow, &instruction))
                        .ok_or_else(|| ApiError::bad("已选择的本机文件工作流不可用"))?;
                    (kind, files)
                };
                let key = devices::secret()?;
                let digest =
                    fingerprint(&("desktop-native-file", kind.workflow_id(), &instruction))?;
                let job = host.prepare_native_file(task, kind, instruction, files)?;
                Ok((job, key, digest))
            })
            .await?;
        let (job, turn) = tokio::task::spawn_blocking(move || job.generate())
            .await
            .context("本机文件任务意外中止")?
            .map_err(|error| anyhow::anyhow!(error.message))?;
        self.command(move |host| {
            let _slot = job._slot;
            let saved = host.save_native_file(job.task, turn, &job.files, &key, &digest)?;
            Ok((saved.task, saved.record.id))
        })
        .await
    }

    pub(crate) async fn submit(
        &self,
        task: Option<i64>,
        mut run: Run,
        options: run::RunOptions,
    ) -> Result<(i64, i64)> {
        self.command(move |host| {
            let queued = host.submission_will_queue(true)?;
            validate_input(
                run.prompt.trim(),
                run.attachments.len(),
                run::MAX_ATTACHMENTS,
            )?;
            run.gateway = host.gateway()?.clone();
            if let Some(workflow) = run
                .workflow
                .as_mut()
                .filter(|workflow| queued || workflow.retrieval_only())
            {
                *workflow = crate::plugins::workflow_by_id(&host.workflows, &workflow.id)
                    .context("家庭节点上的工作流已不可用")?;
            }
            if let Some(task) = task.filter(|_| !queued) {
                let (previous, _) = host.history.browse_turns(task)?;
                run.context = run::context(
                    previous.iter(),
                    run.workflow.as_ref(),
                    &run.gateway,
                    &run.model,
                );
            }
            let key = devices::secret()?;
            let digest = fingerprint(&("desktop", &key))?;
            let record = if queued {
                host.enqueue_run(task, run, options, &key, &digest, None)?
            } else {
                host.begin_run(task, run, None, options, &key, &digest)?
            };
            Ok((record.task, record.record.id))
        })
        .await
    }

    pub(crate) async fn act(&self, turn: i64, action: DesktopAction) -> Result<()> {
        self.command(move |host| {
            let id = host
                .history
                .edge_run_id(turn)?
                .ok_or_else(ApiError::missing)?;
            let key = devices::secret()?;
            let digest = fingerprint(&("desktop", &key))?;
            match action {
                DesktopAction::Cancel => drop(host.change(&id, Action::Cancel, &key, &digest)?),
                DesktopAction::Continue(None) => {
                    drop(host.change(&id, Action::Resume, &key, &digest)?)
                }
                DesktopAction::Continue(Some(answer)) => {
                    drop(host.answer(&id, &answer, &key, &digest)?)
                }
                DesktopAction::Retry | DesktopAction::RetryAutomation { .. } => {
                    if let DesktopAction::RetryAutomation { scope, original } = action {
                        host.history
                            .require_failed_automation_attempt(&scope, original, turn)
                            .map_err(|error| ApiError::conflict(error.to_string()))?;
                    }
                    let stored = host.run(&id)?;
                    host.retry_run(&stored, &key, &digest)?;
                }
                DesktopAction::Regenerate => {
                    drop(host.change(&id, Action::Regenerate, &key, &digest)?)
                }
                DesktopAction::SelectReply => {
                    drop(host.change(&id, Action::SelectReply, &key, &digest)?)
                }
                DesktopAction::Handoff(target_device_id) => {
                    let expected_rev = host.run(&id)?.revision;
                    drop(host.handoff(
                        &id,
                        execution::Handoff {
                            target_device_id,
                            expected_rev,
                            expected_execution: None,
                        },
                        &key,
                        &digest,
                    )?);
                }
                DesktopAction::RequestCapture(target, kind) => {
                    drop(host.request_capture(&id, &target, kind, &key, &digest)?)
                }
                DesktopAction::CancelCapture(capture, kind) => {
                    drop(host.finish_capture(&id, &capture, None, kind, None, &key, &digest)?)
                }
            }
            Ok(())
        })
        .await
    }
}

fn make_invite(
    host: &mut Host,
    lan: Option<&lan::Site>,
    remote: Option<&relay::Site>,
    access: RemoteAccess,
) -> ApiResult<DeviceInvite> {
    let (code, expires_at) = host.new_device_invite()?;
    let link = lan::invite_link(&code, lan, None, remote)?;
    Ok(DeviceInvite {
        link,
        expires_at,
        remote: access,
        digest: Sha256::digest(code.as_bytes()).into(),
    })
}

pub(crate) async fn desktop_home(
    root: PathBuf,
    lock: rusqlite::Connection,
    access: DeviceAccess,
    ready: oneshot::Sender<(DesktopHome, DeviceInvite)>,
    shutdown: oneshot::Receiver<()>,
) -> Result<()> {
    let settings = Settings::load(&root, true)?;
    let listener = TcpListener::bind(settings.listen)
        .await
        .context("无法监听家庭节点端口")?;
    let mut host = Host::open_locked(root, lock)?;
    let authorization = settings.owner(&host.root, true)?;
    let address = listener.local_addr()?;
    let admin = (address, authorization.clone());
    let connections = DeviceConnections::open(&host.root, address.port(), false, access).await?;
    let access = match (&connections.relay, &connections.mesh) {
        (Some(_), _) => RemoteAccess::Relay,
        (None, Some(_)) => RemoteAccess::Mesh,
        (None, None) => RemoteAccess::None,
    };
    let invite = make_invite(
        &mut host,
        connections.lan.as_ref().map(|lan| &lan.site),
        connections.remote().as_ref(),
        access,
    )
    .map_err(|error| anyhow::anyhow!(error.message))?;
    serve_with_client(
        listener,
        authorization,
        host,
        connections,
        async {
            let _ = shutdown.await;
        },
        move |commands| {
            let _ = ready.send((DesktopHome { commands, admin }, invite));
        },
    )
    .await
}
