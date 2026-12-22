use super::knowledge_review::{Report, Review};
use super::{Checkpoint, Executor, History, Record, Run, RunStatus, Update, execute};
use std::time::{Duration, Instant};
use tokio::{
    runtime::Handle,
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

pub struct Job {
    pub task: i64,
    pub record: Record,
    inbox: Inbox,
    handle: JoinHandle<()>,
    last_saved: Instant,
    dirty: bool,
}

enum Inbox {
    Run(mpsc::Receiver<Update>),
    KnowledgeReview(oneshot::Receiver<anyhow::Result<Report>>),
}

pub enum Progress {
    Active { changed: bool },
    Finished { notified: bool },
    Unsaved(anyhow::Error),
}

impl Job {
    pub fn spawn(
        runtime: &Handle,
        task: i64,
        record: Record,
        run: Run,
        checkpoint: Checkpoint,
        notify: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel(64);
        let handle = runtime.spawn(execute(
            run,
            checkpoint,
            record.turn.artifacts.len(),
            Executor::Local(Some(record.id)),
            tx,
            notify,
        ));
        Self {
            task,
            record,
            inbox: Inbox::Run(rx),
            handle,
            last_saved: Instant::now(),
            dirty: false,
        }
    }

    pub(crate) fn spawn_knowledge_review(
        runtime: &Handle,
        task: i64,
        record: Record,
        review: Review,
        notify: impl FnOnce() + Send + 'static,
    ) -> Self {
        let (tx, rx) = oneshot::channel();
        let handle = runtime.spawn(async move {
            let _ = tx.send(review.run(None).await);
            notify();
        });
        Self {
            task,
            record,
            inbox: Inbox::KnowledgeReview(rx),
            handle,
            last_saved: Instant::now(),
            dirty: false,
        }
    }

    pub(crate) fn poll(
        &mut self,
        history: &History,
        notifications: Option<crate::plugins::notifications::Policy>,
    ) -> Progress {
        let rx = match &mut self.inbox {
            Inbox::Run(rx) => rx,
            Inbox::KnowledgeReview(rx) => {
                return match rx.try_recv() {
                    Ok(Ok(report)) => {
                        let mut next = self.record.clone();
                        match history.finish_scheduled_knowledge_review(
                            &mut next,
                            &report,
                            notifications,
                        ) {
                            Ok(notified) => {
                                self.record = next;
                                Progress::Finished { notified }
                            }
                            Err(error) => self.unsaved("保存知识页复核失败，运行已停止", error),
                        }
                    }
                    Ok(Err(error)) => self.failed(history, notifications, format!("{error:#}")),
                    Err(oneshot::error::TryRecvError::Empty) => Progress::Active { changed: false },
                    Err(oneshot::error::TryRecvError::Closed) => {
                        self.failed(history, notifications, "知识页复核意外结束".into())
                    }
                };
            }
        };
        let mut changed = false;
        for _ in 0..128 {
            let event = match rx.try_recv() {
                Ok(event) => event,
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    Update::Failed("任务进程意外结束".into())
                }
            };
            match event {
                Update::Text(text) => {
                    self.record.turn.reply.push_str(&text);
                    self.dirty = true;
                }
                Update::Activity(activity) => {
                    self.record.turn.record_activity(activity);
                    self.dirty = true;
                }
                Update::Commit(commit, ack) => {
                    if ack.is_closed() {
                        continue;
                    }
                    let mut next = self.record.clone();
                    next.turn.apply_commit(*commit);
                    let notified = match history.save_job_update(&next, notifications) {
                        Ok(notified) => notified,
                        Err(error) => {
                            let _ = ack.send(Err(format!("{error:#}")));
                            if next
                                .turn
                                .checkpoint
                                .as_ref()
                                .is_some_and(Checkpoint::has_generation_task)
                            {
                                self.record = next;
                                return self.unsaved("上游生成任务已受理，任务 ID 等待保存", error);
                            }
                            if next.turn.artifacts.iter().any(|artifact| {
                                artifact
                                    .binary()
                                    .is_some_and(|payload| payload.data.is_some())
                            }) {
                                self.record = next;
                                self.abort();
                                return Progress::Unsaved(error);
                            }
                            return self.unsaved("保存恢复点失败，运行已停止", error);
                        }
                    };
                    let _ = ack.send(Ok(next.turn.committed_reply_len()));
                    next.turn.clear_artifact_payloads();
                    self.record = next;
                    self.dirty = false;
                    self.last_saved = Instant::now();
                    if !matches!(self.record.turn.status, RunStatus::Running) {
                        return Progress::Finished { notified };
                    }
                }
                Update::Failed(error) => {
                    return self.failed(history, notifications, error);
                }
            }
            changed = true;
        }
        if self.dirty && self.last_saved.elapsed() >= Duration::from_secs(1) {
            if let Err(error) = history.save(&self.record) {
                return self.unsaved("保存任务进度失败，运行已停止", error);
            }
            self.dirty = false;
            self.last_saved = Instant::now();
        }
        Progress::Active { changed }
    }

    pub fn abort(&self) {
        self.handle.abort();
    }

    fn failed(
        &mut self,
        history: &History,
        notifications: Option<crate::plugins::notifications::Policy>,
        error: String,
    ) -> Progress {
        self.record.turn.retain_interrupted_reply();
        self.record.turn.status = RunStatus::Failed(error);
        match history.save_job_update(&self.record, notifications) {
            Ok(notified) => Progress::Finished { notified },
            Err(error) => Progress::Unsaved(error),
        }
    }

    fn unsaved(&mut self, message: &str, error: anyhow::Error) -> Progress {
        self.abort();
        self.record.turn.retain_interrupted_reply();
        self.record.turn.status = RunStatus::Failed(message.into());
        Progress::Unsaved(error)
    }
}
