use super::{App, DETAIL_SIZE, RichText, Ui, egui};
use crate::{plugins::intent::Choice, run};
use anyhow::Result;
use std::time::Duration;
use tokio::task::JoinHandle;

pub(super) struct Interaction {
    prompt: String,
    last_turn: Option<i64>,
    attachments: Vec<u64>,
    state: State,
}

enum State {
    Waiting(JoinHandle<Result<Choice>>),
    Ready(Result<Choice>),
}

impl App {
    pub(super) fn can_recommend(&self) -> bool {
        let prompt = self.draft.text.trim();
        self.intent_router.is_some()
            && !self.draft.generic
            && self.draft.workflow.is_none()
            && self.selected_workflow().is_none()
            && !self.requests_local_video()
            && crate::plugins::video::slideshow_instruction(prompt).is_none()
            && !self.requests_office_continuation()
            && self.library_instruction().is_none()
            && !self.reminder_instruction()
            && self.job.is_none()
            && self.attachment_import.is_none()
            && !prompt.is_empty()
            && prompt.len() <= run::MAX_PROMPT
    }

    pub(super) fn recommend_workflow(&mut self, ctx: &egui::Context) {
        if !self.can_recommend() {
            return;
        }
        self.clear_intent();
        let router = self.intent_router.as_ref().unwrap().clone();
        let prompt = self.draft.text.trim().to_owned();
        let last = self.turns.last();
        let previous = last
            .filter(|record| !crate::plugins::local_video::is_local_run(&record.turn))
            .map(|record| record.turn.prompt.clone());
        let attachments = self.draft.attachments.clone();
        let workflows = self.workflows.clone();
        let root = self.root.clone();
        let sent = prompt.clone();
        self.intent = Some(Interaction {
            prompt,
            last_turn: last.map(|record| record.id),
            attachments: attachments.iter().map(|file| file.id).collect(),
            state: State::Waiting(self.runtime.spawn(async move {
                crate::plugins::intent::Router::advise(
                    Some(&router),
                    &root,
                    &sent,
                    previous.as_deref(),
                    &attachments,
                    &workflows,
                )
                .await
            })),
        });
        ctx.request_repaint();
    }

    pub(super) fn clear_intent(&mut self) {
        if let Some(Interaction {
            state: State::Waiting(handle),
            ..
        }) = self.intent.take()
        {
            handle.abort();
        }
    }

    fn current_intent(&self) -> bool {
        self.intent.as_ref().is_some_and(|interaction| {
            self.can_recommend()
                && self.draft.text.trim() == interaction.prompt
                && self.turns.last().map(|record| record.id) == interaction.last_turn
                && self
                    .draft
                    .attachments
                    .iter()
                    .map(|file| file.id)
                    .eq(interaction.attachments.iter().copied())
        })
    }

    fn intent_proposal(
        &self,
        choice: &Choice,
    ) -> std::result::Result<(Option<&str>, String), &'static str> {
        match choice {
            Choice::Generic => Ok((None, "使用通用任务".into())),
            Choice::Clarify => Err("请补充目标或所需附件，再试一次。"),
            Choice::Uncertain => Err("暂时无法判断合适的工作流。"),
            Choice::Install(_) => Err("请先安装推荐的工作流。"),
            Choice::Workflow(id) | Choice::NeedsAttachments { workflow: id, .. } => {
                let workflow = self
                    .workflows
                    .iter()
                    .find(|workflow| &workflow.id == id)
                    .ok_or("推荐的工作流已不可用。")?;
                Ok((Some(&workflow.id), format!("使用「{}」", workflow.title)))
            }
        }
    }

    fn apply_intent(&mut self) {
        if self.current_intent()
            && let Some(Interaction {
                state: State::Ready(Ok(choice)),
                ..
            }) = &self.intent
            && let Ok((workflow, _)) = self.intent_proposal(choice)
        {
            self.draft.workflow = workflow.map(str::to_owned);
            self.draft.generic = self.draft.workflow.is_none();
            self.clear_intent();
        }
    }

    fn poll_intent(&mut self, ctx: &egui::Context) {
        if !self.current_intent() {
            self.clear_intent();
            return;
        }
        let interaction = self.intent.as_mut().unwrap();
        if let State::Waiting(handle) = &mut interaction.state {
            if handle.is_finished() {
                interaction.state = State::Ready(
                    self.runtime
                        .block_on(handle)
                        .map_err(anyhow::Error::from)
                        .and_then(|result| result),
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(80));
            }
        }
    }

    pub(super) fn show_intent(&mut self, ui: &mut Ui) {
        self.poll_intent(ui.ctx());
        if self.intent.is_none() {
            return;
        }
        let mut accepted = false;
        let mut dismissed = false;
        let mut install = None;
        ui.horizontal_wrapped(|ui| {
            match &self.intent.as_ref().unwrap().state {
                State::Waiting(_) => {
                    ui.spinner();
                    ui.label(
                        RichText::new("正在推荐工作流")
                            .size(DETAIL_SIZE)
                            .color(crate::ui::theme::accent()),
                    );
                }
                State::Ready(Ok(Choice::Install(listing))) => {
                    if self
                        .plugin_install
                        .as_ref()
                        .is_some_and(|job| job.listing.id == listing.id)
                    {
                        ui.spinner();
                        ui.label("安装中");
                    } else if self.execution_lock.is_some() {
                        let button = ui
                            .add_enabled(
                                self.plugin_install.is_none(),
                                egui::Button::new(format!("安装「{}」", listing.title)).small(),
                            )
                            .on_hover_text(listing.description);
                        if button.clicked() {
                            install = Some(*listing);
                        }
                    } else {
                        ui.label(
                            RichText::new(format!("在家庭节点安装「{}」", listing.title))
                                .size(DETAIL_SIZE)
                                .color(crate::ui::theme::muted()),
                        );
                    }
                }
                State::Ready(Ok(choice)) => match self.intent_proposal(choice) {
                    Ok((_, label)) => {
                        accepted = ui.small_button(label).clicked();
                        if let Choice::NeedsAttachments { message, .. } = choice {
                            ui.label(RichText::new(message).size(DETAIL_SIZE).color(crate::ui::theme::muted()));
                        }
                    }
                    Err(message) => {
                        ui.label(RichText::new(message).size(DETAIL_SIZE).color(crate::ui::theme::muted()));
                    }
                },
                State::Ready(Err(error)) => {
                    ui.label(
                        RichText::new("工作流推荐暂不可用")
                            .size(DETAIL_SIZE)
                            .color(crate::ui::theme::muted()),
                    )
                    .on_hover_text(format!("{error:#}"));
                }
            }
            dismissed = ui.small_button("关闭推荐").clicked();
        });
        if let Some(listing) = install {
            self.start_plugin_install(listing);
        } else if accepted {
            self.apply_intent();
        } else if dismissed {
            self.clear_intent();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};
    use std::{fs, time::Instant};

    #[test]
    fn recommendation_needs_confirmation_and_matches_the_current_draft() -> Result<()> {
        let directory = tempfile::tempdir()?;
        for (name, file, text) in [
            (
                "compare-quotes",
                "plugin.toml",
                include_str!("../../../../examples/compare-quotes/plugin.toml"),
            ),
            (
                "table-analysis",
                "plugin.toml",
                include_str!("../../../../plugins/table-analysis/plugin.toml"),
            ),
            (
                "draft",
                "plugin.toml",
                include_str!("../../../../examples/draft/plugin.toml"),
            ),
            (
                "word-replace",
                "plugin.toml",
                include_str!("../../../../plugins/word-replace/plugin.toml"),
            ),
        ] {
            let target = directory.path().join("plugins").join(name);
            fs::create_dir_all(&target)?;
            fs::write(target.join(file), text)?;
        }
        let mut app = App::open(directory.path().into())?;
        app.draft.text = "起草通知".into();
        assert!(!app.can_recommend());
        let listener = app
            .runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let plugin = directory.path().join("plugins/valen-intent");
        fs::create_dir_all(&plugin)?;
        fs::write(
            plugin.join("intent.toml"),
            format!(
                "version = 1\nendpoint = \"http://{}/v1/decide\"",
                listener.local_addr()?
            ),
        )?;
        let office_calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let observed_calls = office_calls.clone();
        let server = app.runtime.spawn(async move {
            let endpoint = Router::new().route("/v1/decide", post(move |Json(body): Json<Value>| {
                let observed_calls = observed_calls.clone();
                async move {
                let call = &body["calls"][0];
                assert!(call["labels"]["workflow_draft"].is_string());
                let content = body.to_string();
                assert!(!content.contains("private.txt") && !content.contains("private contents"));
                let (choice, confidence) = match call["input"].as_str().unwrap() {
                    "对一下两家报价" => ("workflow_compare_quotes", 0.99),
                    "汇总表格" => ("workflow_table_analysis", 0.99),
                    "把「初稿」改为「终稿」" => {
                        observed_calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        ("workflow_word_replace", 0.99)
                    }
                    "不确定" => ("workflow_draft", 0.2),
                    "未安装" => ("workflow_uninstalled", 0.99),
                    "闲聊" | "请做任务复盘" => ("none", 0.99),
                    _ => ("workflow_draft", 0.99),
                };
                Json(json!({"decisions":[{"function":"valen.agents.tool-route.tool", "value":choice, "confidence":confidence, "abstained":false, "calibrated":true}]}))
                }
            }));
            axum::serve(listener, endpoint).await.unwrap();
        });
        app.reload_plugins();
        let ctx = egui::Context::default();
        app.draft.attachments.push(run::Attachment::from_bytes(
            "private.txt".into(),
            b"private contents".to_vec(),
        )?);
        let finish = |app: &mut App, prompt: &str| {
            app.draft.text = prompt.into();
            app.recommend_workflow(&ctx);
            let until = Instant::now() + Duration::from_secs(10);
            loop {
                app.poll_intent(&ctx);
                if let Some(Interaction {
                    state: State::Ready(_),
                    ..
                }) = &app.intent
                {
                    break;
                }
                assert!(
                    Instant::now() < until,
                    "recommendation did not finish for {prompt}"
                );
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        finish(&mut app, "起草通知");
        assert!(app.selected_workflow().is_none());
        app.draft.text = "已经改过的草稿".into();
        app.apply_intent();
        app.poll_intent(&ctx);
        assert!(app.selected_workflow().is_none() && app.intent.is_none());
        for (prompt, expected_workflow) in [
            ("对一下两家报价", Some("compare-quotes")),
            ("汇总表格", Some("table-analysis")),
            ("不确定", None),
            ("未安装", None),
        ] {
            finish(&mut app, prompt);
            app.apply_intent();
            assert_eq!(app.draft.workflow.as_deref(), expected_workflow, "{prompt}");
            assert!(!app.draft.generic && app.turns.is_empty());
            app.draft.workflow = None;
        }
        finish(&mut app, "闲聊");
        app.apply_intent();
        assert!(app.draft.generic && !app.can_recommend());
        app.draft.generic = false;
        finish(&mut app, "起草通知");
        app.apply_intent();
        assert_eq!(app.selected_workflow().unwrap().id, "draft");
        assert!(app.job.is_none() && !app.can_recommend());
        app.draft.workflow = None;
        app.draft.attachments.clear();

        let prompt = "把「初稿」改为「终稿」";
        finish(&mut app, prompt);
        assert!(matches!(
            app.intent.as_ref().map(|interaction| &interaction.state),
            Some(State::Ready(Ok(Choice::NeedsAttachments { workflow, message })))
                if workflow == "word-replace" && message.contains(".docx")
        ));
        app.apply_intent();
        let kind = app.native_file_instruction().unwrap();
        assert_eq!(kind.workflow_id(), "word-replace");
        assert!(!kind.accepts(&app.draft.attachments) && app.turns.is_empty());
        app.draft.workflow = None;
        app.draft.text = format!("Word 替换：{prompt}");
        assert_eq!(
            app.native_file_instruction().unwrap().workflow_id(),
            "word-replace"
        );
        assert!(!app.can_recommend());
        app.draft.text.clear();
        let fixture = directory.path().join("验收原件.docx");
        let original = crate::plugins::word_report::build("初稿", |_| anyhow::bail!("没有图片"))?;
        fs::write(&fixture, &original)?;
        app.attach_paths(vec![fixture.clone()]);
        let until = Instant::now() + Duration::from_secs(10);
        while app.attachment_import.is_some() {
            assert!(Instant::now() < until, "Word 导入没有结束");
            app.poll_attachments(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(kind.accepts(&app.draft.attachments));
        app.draft.text = prompt.into();
        app.draft.generic = true;
        assert!(app.native_file_instruction().is_none());
        app.draft.generic = false;
        app.draft.attachments.push(app.draft.attachments[0].clone());
        let selected = app.native_file_instruction().unwrap();
        assert_eq!(selected.workflow_id(), "word-replace");
        assert!(!selected.accepts(&app.draft.attachments));
        app.start(&ctx);
        assert!(app.turns.is_empty());
        assert_eq!(app.draft.attachments.len(), 2);
        assert!(
            app.notice
                .as_ref()
                .unwrap()
                .0
                .contains("请只保留一份可读取的 .docx 原件")
        );
        app.draft.attachments.pop();
        assert_eq!(
            app.native_file_instruction().unwrap().workflow_id(),
            "word-replace"
        );
        assert!(!app.can_recommend());
        app.start(&ctx);
        let record = app.turns.last().unwrap();
        assert!(matches!(record.turn.status, run::RunStatus::Complete));
        assert_eq!(record.turn.prompt, prompt);
        assert!(record.turn.reply.contains("已替换 1 处"));
        assert_eq!(record.turn.artifacts[0].name, "mocon-edited.docx");
        let copy = app
            .history
            .artifact_document(record.id, 0, &record.turn.artifacts[0])?
            .expect("生成 Word 副本");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&copy.bytes[..]))?;
        let mut xml = String::new();
        std::io::Read::read_to_string(&mut archive.by_name("word/document.xml")?, &mut xml)?;
        assert!(xml.contains("终稿") && !xml.contains("初稿"));
        assert_eq!(fs::read(fixture)?, original);
        assert_eq!(office_calls.load(std::sync::atomic::Ordering::Relaxed), 1);
        app.draft.workflow = None;
        app.draft.attachments.clear();
        finish(&mut app, "请做任务复盘");
        let Some(State::Ready(Ok(Choice::Install(listing)))) =
            app.intent.as_ref().map(|interaction| &interaction.state)
        else {
            anyhow::bail!("没有建议安装任务复盘");
        };
        let listing = *listing;
        assert_eq!(listing.id, "task-retrospective");
        assert!(!directory.path().join("plugins/task-retrospective").exists());
        fs::write(directory.path().join("plugin-sources.toml"), "sources = []")?;
        app.start_plugin_install(listing);
        let until = Instant::now() + Duration::from_secs(10);
        while app.plugin_install.is_some() {
            assert!(Instant::now() < until, "插件安装没有结束");
            app.poll_plugin_install(&ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            app.workflows
                .iter()
                .any(|workflow| workflow.id == "task-retrospective")
        );
        assert_eq!(app.draft.text, "请做任务复盘");
        assert!(app.draft.workflow.is_none() && app.job.is_none());
        server.abort();
        let _ = app.runtime.block_on(server);
        finish(&mut app, "服务已断开");
        assert!(matches!(app.intent.unwrap().state, State::Ready(Err(_))));
        assert_eq!(app.draft.text, "服务已断开");
        Ok(())
    }
}
