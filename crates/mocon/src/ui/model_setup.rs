use super::{App, Page, RichText, Ui, card, egui, heading, primary};
use crate::plugins::{self, quick_connect::PRESETS};
use anyhow::{Context, Result};
use std::time::Duration;
use tokio::task::JoinHandle;

#[derive(Default)]
pub(super) struct State {
    provider: usize,
    key: String,
    pending: Option<JoinHandle<Result<()>>>,
    error: Option<String>,
}

impl App {
    pub(super) fn show_model_setup(&mut self, ui: &mut Ui) {
        let setup = &mut self.model_setup;
        if setup.pending.as_ref().is_some_and(|job| job.is_finished()) {
            let job = setup.pending.take().expect("completed model test");
            let result = self
                .runtime
                .block_on(job)
                .context("连接测试未完成")
                .and_then(|result| result)
                .and_then(|()| {
                    anyhow::ensure!(self.execution_lock.is_some(), "当前实例以只读方式打开");
                    let preset = &PRESETS[self.model_setup.provider];
                    preset.save(&self.root, &self.model_plugins, self.model_setup.key.trim())?;
                    self.reload_plugins();
                    let (_, gateway) = plugins::read_models(&self.root, &self.model_plugins);
                    let gateway = gateway?.context("加载模型插件后未找到模型")?;
                    let alias = preset.alias();
                    anyhow::ensure!(
                        gateway.can_chat(&alias, false),
                        "已安装模型，但启动模型路由失败"
                    );
                    self.set_gateway(Some(gateway));
                    self.model = alias;
                    self.model_setup.key.clear();
                    self.notice = Some((format!("已连接 {}", preset.title()), false));
                    self.page = Page::Task;
                    self.focus_composer = true;
                    ui.ctx().request_repaint();
                    Ok(())
                });
            if let Err(error) = result {
                self.model_setup.error = Some(error.to_string());
            }
        }

        let setup = &mut self.model_setup;
        let waiting = setup.pending.is_some();
        if waiting {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let writable = self.execution_lock.is_some();
        card(ui, |ui| {
            ui.label(heading("快速连接", 17.0));
            ui.add_enabled_ui(writable && !waiting, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (index, preset) in PRESETS.iter().enumerate() {
                        if ui
                            .selectable_label(setup.provider == index, preset.title())
                            .clicked()
                            && setup.provider != index
                        {
                            setup.provider = index;
                            setup.key.clear();
                            setup.error = None;
                        }
                    }
                });
                let preset = &PRESETS[setup.provider];
                ui.label(RichText::new(preset.help).color(crate::ui::theme::muted()));
                ui.hyperlink_to("打开平台获取令牌", preset.key_page);
                ui.add_space(5.0);
                let label = ui.label("访问令牌 / API Key");
                let edit = ui
                    .add(
                        egui::TextEdit::singleline(&mut setup.key)
                            .password(true)
                            .desired_width(420.0)
                            .hint_text("粘贴你自己的令牌")
                            .char_limit(1024),
                    )
                    .labelled_by(label.id);
                if edit.changed() {
                    setup.error = None;
                }
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    let can_connect = writable && !waiting;
                    let from_clipboard = setup.key.trim().is_empty();
                    let action = if from_clipboard {
                        "粘贴并连接"
                    } else {
                        "测试并连接"
                    };
                    let test = ui.add_enabled(can_connect, primary(action, 104.0));
                    let submit =
                        edit.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                    if can_connect && (test.clicked() || (!from_clipboard && submit)) {
                        setup.error = None;
                        let gateway = (|| {
                            if from_clipboard {
                                let text = arboard::Clipboard::new()
                                    .and_then(|mut clipboard| clipboard.get_text())
                                    .context("无法读取剪贴板中的令牌，请重新复制或手动粘贴")?;
                                setup.key = preset.clipboard_key(&text)?.into();
                            }
                            preset.trial_gateway(setup.key.trim())
                        })();
                        match gateway {
                            Ok(gateway) => {
                                let alias = preset.alias();
                                setup.pending = Some(self.runtime.spawn(async move {
                                    gateway.verify_model_tools(&alias, 0).await
                                }));
                                ui.ctx().request_repaint();
                            }
                            Err(error) => setup.error = Some(error.to_string()),
                        }
                    }
                    ui.label(RichText::new("测试通过后，令牌保存到系统凭据库。").color(crate::ui::theme::muted()));
                });
            });
            if waiting {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new("正在测试模型与工具调用…").color(crate::ui::theme::accent()));
                });
            } else if !writable {
                ui.label(RichText::new("当前实例以只读方式打开。").color(crate::ui::theme::muted()));
            }
            if let Some(error) = &setup.error {
                ui.label(RichText::new(error).color(crate::ui::theme::red()));
            }
        });
    }
}
