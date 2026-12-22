use super::*;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum QueueBlock {
    Paused,
    ModelUnavailable,
    PendingSave,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
pub(crate) struct QueueWait {
    pub position: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocked: Option<QueueBlock>,
}

#[cfg(feature = "desktop")]
impl QueueWait {
    pub(crate) fn label(&self) -> String {
        let state = match self.blocked {
            Some(QueueBlock::Paused) => "队列已暂停",
            Some(QueueBlock::ModelUnavailable) => "等待配置模型路由",
            Some(QueueBlock::PendingSave) => "等待保存上一条任务",
            None => "排队中",
        };
        format!("{state} · 第 {} 位", self.position)
    }
}

impl Host {
    pub(super) fn queue_block(&self) -> Option<QueueBlock> {
        if self.run_queue.is_none() {
            Some(QueueBlock::Paused)
        } else if self.pending_save.is_some() {
            Some(QueueBlock::PendingSave)
        } else if self.gateway.is_none() {
            Some(QueueBlock::ModelUnavailable)
        } else {
            None
        }
    }

    pub(super) fn submission_will_queue(&self, eligible: bool) -> ApiResult<bool> {
        let Some(limit) = self
            .run_queue
            .as_ref()
            .filter(|_| eligible && self.pending_save.is_none())
            .map(|queue| queue.max_pending)
        else {
            self.available()?;
            return Ok(false);
        };
        let count = self.history.edge_queue_len()?;
        if count == 0 && self.available().is_ok() {
            return Ok(false);
        }
        if count >= limit {
            return Err(ApiError::conflict("任务队列已满"));
        }
        Ok(true)
    }

    pub(super) fn enqueue_run(
        &mut self,
        task: Option<i64>,
        run: Run,
        options: run::RunOptions,
        key: &str,
        digest: &[u8],
        device: Option<&str>,
    ) -> ApiResult<EdgeRun> {
        let checkpoint = self.initial_checkpoint(&run, None, options)?;
        let mut turn = run.pending_turn(None, &checkpoint);
        turn.status = RunStatus::Queued;
        let record =
            self.history
                .enqueue_edge(task, turn, &run.attachments, key, digest, device)?;
        self.updates.send_replace(());
        Ok(record)
    }

    pub(super) fn poll_queue(&mut self) {
        // ponytail: use the existing wake and tick for one FIFO. Signal on native
        // permit release if the one-second idle check becomes noticeable.
        if self.run_queue.is_some()
            && self.gateway.is_some()
            && self.available().is_ok()
            && let Err(error) = self.start_queued_run()
        {
            eprintln!("检查任务队列失败：{}", error.message);
        }
    }

    fn start_queued_run(&mut self) -> ApiResult<()> {
        let Some((id, device)) = self.history.next_queued_edge()? else {
            return Ok(());
        };
        let mut stored = self.run(&id)?;
        if !matches!(stored.record.turn.status, RunStatus::Queued) {
            self.history.take_queued_edge(&stored.record, None)?;
            self.updates.send_replace(());
            return Ok(());
        }
        let prepared = self.prepare_queued_run(&stored, device.as_deref());
        match prepared {
            Ok((run, checkpoint)) => {
                stored.record.turn.status = RunStatus::Running;
                stored.record.turn.checkpoint = Some(checkpoint.clone());
                self.history.take_queued_edge(&stored.record, None)?;
                self.start(stored.task, stored.record, run, checkpoint);
            }
            Err(error) => {
                stored.record.turn.status = RunStatus::Failed(error.message);
                stored.record.turn.checkpoint = None;
                if self
                    .history
                    .take_queued_edge(&stored.record, self.notifications)?
                {
                    self.notification_updates.send_replace(());
                }
            }
        }
        self.updates.send_replace(());
        Ok(())
    }

    fn prepare_queued_run(
        &self,
        stored: &EdgeRun,
        device: Option<&str>,
    ) -> ApiResult<(Run, run::Checkpoint)> {
        let saved = stored
            .record
            .turn
            .checkpoint
            .as_ref()
            .ok_or_else(|| ApiError::conflict("排队记录缺少恢复点"))?;
        let capture = saved.authorized_capture_target();
        if device.is_some() || capture.is_some() {
            let paired = self.history.edge_devices()?;
            if !device
                .into_iter()
                .chain(capture)
                .all(|id| paired.iter().any(|item| item.id == id))
            {
                return Err(ApiError::conflict("提交或采集设备已取消配对"));
            }
        }
        if saved.authorized_capture() == Some(CaptureKind::Recording) && self.transcriber.is_none()
        {
            return Err(ApiError::conflict("家庭节点需要配置本机音频转录"));
        }
        let run = self.saved_run(stored)?;
        let refreshed = run.refresh_queued(saved).map_err(ApiError::input)?;
        Ok((run, refreshed))
    }
}

#[cfg(feature = "desktop")]
impl DesktopHome {
    pub(crate) async fn configure_run_queue(
        &self,
        mut expected: plugins::run_queue::Plugin,
        limit: usize,
    ) -> Result<plugins::run_queue::Plugin> {
        self.command(move |host| {
            let _reload = host
                .plugin_reload
                .clone()
                .try_acquire_owned()
                .map_err(|_| ApiError::conflict("正在重新加载插件"))?;
            if !host
                .run_queue
                .as_ref()
                .is_some_and(|queue| queue.directory == expected.directory)
            {
                return Err(ApiError::conflict(
                    "任务排队设置已变更，请先重新加载家庭节点的插件",
                ));
            }
            expected.save(limit).map_err(ApiError::input)?;
            host.run_queue = Some(expected.clone());
            host.updates.send_replace(());
            host.record_audit(crate::store::EdgeAuditAction::ConfigReloaded, None);
            Ok(expected)
        })
        .await
    }
}
