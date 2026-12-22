use super::{App, Color32, Frame, SpeechAction, SpeechMode, egui, heading, primary};
use crate::{
    plugins::reply_autoplay::{Edit, Settings, Speed},
    speech,
};
use anyhow::Result;
use std::{sync::mpsc, thread};

pub(super) struct Dialog {
    edit: Edit,
    draft: Settings,
    loading: Option<mpsc::Receiver<Result<Vec<speech::Choice>>>>,
    voices: Vec<speech::Choice>,
    voice_error: Option<String>,
    pub(super) error: Option<String>,
}

fn speed_label(speed: Speed) -> &'static str {
    match speed {
        Speed::System => "系统默认",
        Speed::Slow => "慢速",
        Speed::Fast => "快速",
    }
}

impl App {
    pub(super) fn open_reply_speech_settings(&mut self, ctx: &egui::Context, id: &str) {
        let result = (|| {
            let edit = Edit::open(&self.root.join("plugins"), id)?;
            let (send, receive) = mpsc::channel();
            let ctx = ctx.clone();
            thread::Builder::new()
                .name("mocon-voices".into())
                .spawn(move || {
                    let _ = send.send(speech::voices());
                    ctx.request_repaint();
                })?;
            Ok::<_, anyhow::Error>(Dialog {
                draft: edit.settings.clone(),
                edit,
                loading: Some(receive),
                voices: Vec::new(),
                voice_error: None,
                error: None,
            })
        })();
        match result {
            Ok(dialog) => self.reply_speech_settings = Some(dialog),
            Err(error) => self.fail("无法打开朗读设置", error),
        }
    }

    pub(super) fn reply_speech_settings_window(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.reply_speech_settings else {
            return;
        };
        if let Some(loading) = &dialog.loading {
            match loading.try_recv() {
                Ok(Ok(voices)) => {
                    dialog.voices = voices;
                    dialog.loading = None;
                }
                Ok(Err(error)) => {
                    dialog.voice_error = Some(format!("无法读取系统声音：{error:#}"));
                    dialog.loading = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    dialog.voice_error = Some("系统声音列表读取中断".into());
                    dialog.loading = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let playing = self.speaking_turn.is_none()
            && self
                .speech
                .as_ref()
                .is_some_and(|speech| speech.mode == SpeechMode::Playback);
        let can_preview = self.speech.is_none() || playing;
        let modal = egui::Modal::new(egui::Id::new("reply-speech-settings"))
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(400.0_f32.min(ctx.content_rect().width() - 60.0).max(220.0));
                ui.label(heading("朗读设置", 20.0));
                ui.add_space(10.0);
                let voice = ui.label("系统声音");
                let selected = match dialog.draft.voice.as_deref() {
                    None => "系统默认",
                    Some(_) if dialog.loading.is_some() => "正在读取系统声音…",
                    Some(id) => dialog
                        .voices
                        .iter()
                        .find(|voice| voice.id == id)
                        .map_or("所选声音不可用，使用系统默认", |voice| {
                            voice.label.as_str()
                        }),
                };
                ui.add_enabled_ui(dialog.loading.is_none(), |ui| {
                    egui::ComboBox::from_id_salt("reply-voice")
                        .width(ui.available_width())
                        .selected_text(selected)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut dialog.draft.voice, None, "系统默认");
                            for voice in &dialog.voices {
                                ui.selectable_value(
                                    &mut dialog.draft.voice,
                                    Some(voice.id.clone()),
                                    &voice.label,
                                );
                            }
                        })
                        .response
                        .labelled_by(voice.id);
                });
                if let Some(error) = &dialog.voice_error {
                    ui.colored_label(crate::ui::theme::red(), error);
                }
                ui.add_space(6.0);
                let speed = ui.label("语速");
                egui::ComboBox::from_id_salt("reply-speed")
                    .selected_text(speed_label(dialog.draft.speed))
                    .show_ui(ui, |ui| {
                        for speed in [Speed::System, Speed::Slow, Speed::Fast] {
                            ui.selectable_value(&mut dialog.draft.speed, speed, speed_label(speed));
                        }
                    })
                    .response
                    .labelled_by(speed.id);
                ui.checkbox(&mut dialog.draft.autoplay, "自动朗读当前前台会话的新回复");
                if let Some(error) = &dialog.error {
                    ui.colored_label(crate::ui::theme::red(), error);
                }
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let preview_label = if playing { "停止试听" } else { "试听" };
                    let preview = ui
                        .add_enabled(can_preview, egui::Button::new(preview_label))
                        .clicked();
                    let save = ui
                        .add_enabled(
                            self.execution_lock.is_some() && dialog.draft != dialog.edit.settings,
                            primary("保存", 80.0),
                        )
                        .clicked();
                    let cancel = ui.button("取消").clicked();
                    (preview, save, cancel)
                })
                .inner
            });
        let (preview, save, cancel) = modal.inner;
        if save {
            match dialog.edit.save(&dialog.draft) {
                Ok(()) => {
                    self.reply_speech_settings = None;
                    self.reload_plugins();
                    self.notice = Some(("已保存朗读设置。".into(), false));
                }
                Err(error) => {
                    dialog.error = Some(format!("无法保存朗读设置：{error:#}"));
                    return;
                }
            }
        } else if cancel || modal.should_close() {
            self.reply_speech_settings = None;
        } else if preview && !playing {
            let settings = dialog.draft.clone();
            dialog.error = None;
            self.start_speech(
                SpeechAction::Read(
                    "你好，这是语音试听。This is a voice preview.".into(),
                    settings,
                ),
                None,
            );
            ctx.request_repaint();
        }
        if playing && (preview || self.reply_speech_settings.is_none()) {
            self.stop_speech();
        }
    }
}
