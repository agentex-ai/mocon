use super::{App, Color32, Frame, egui, heading};
use crate::{speech, store::atomic_write};
use anyhow::Result;
use std::{fs, path::Path, sync::mpsc, thread};

// ponytail: one device-local preference in the existing desktop data directory.
const PREFERENCE: &str = "dictation-language";

pub(super) struct Preferences {
    pub(super) selected: Option<String>,
    pub(super) dialog: Option<Dialog>,
}

pub(super) struct Dialog {
    languages: Languages,
    save_error: Option<String>,
}

enum Languages {
    Loading(mpsc::Receiver<Result<Vec<speech::Choice>>>),
    Ready(Vec<speech::Choice>),
    Failed(String),
}

impl Preferences {
    pub(super) fn load(root: &Path) -> Self {
        let selected = fs::read_to_string(root.join(PREFERENCE))
            .ok()
            .filter(|id| !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control));
        Self {
            selected,
            dialog: None,
        }
    }

    fn save(&mut self, root: &Path, selected: Option<String>) -> Result<()> {
        if self.selected != selected {
            atomic_write(
                &root.join(PREFERENCE),
                selected.as_deref().unwrap_or_default().as_bytes(),
            )?;
            self.selected = selected;
        }
        Ok(())
    }
}

impl App {
    pub(super) fn open_dictation_languages(&mut self, ctx: &egui::Context) {
        let (send, receive) = mpsc::channel();
        let context = ctx.clone();
        let worker = thread::Builder::new().name("mocon-dictation-languages".into());
        let languages = match worker.spawn(move || {
            let _ = send.send(speech::recognizers());
            context.request_repaint();
        }) {
            Ok(_) => Languages::Loading(receive),
            Err(error) => Languages::Failed(error.to_string()),
        };
        self.dictation.dialog = Some(Dialog {
            languages,
            save_error: None,
        });
    }

    pub(super) fn show_dictation_languages(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &mut self.dictation.dialog else {
            return;
        };
        if let Languages::Loading(receive) = &dialog.languages {
            match receive.try_recv() {
                Ok(Ok(languages)) => dialog.languages = Languages::Ready(languages),
                Ok(Err(error)) => dialog.languages = Languages::Failed(format!("{error:#}")),
                Err(mpsc::TryRecvError::Disconnected) => {
                    dialog.languages = Languages::Failed("语音列表读取已退出".into());
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }

        let current = self.dictation.selected.as_deref();
        let modal = egui::Modal::new(egui::Id::new("dictation-languages"))
            .backdrop_color(Color32::from_black_alpha(88))
            .frame(Frame::new().fill(crate::ui::theme::paper()).corner_radius(14).inner_margin(20))
            .show(ctx, |ui| {
                ui.set_width(360.0_f32.min(ctx.content_rect().width() - 60.0).max(220.0));
                ui.label(heading("听写语言", 20.0));
                ui.add_space(10.0);
                let mut selected = None;
                if ui.selectable_label(current.is_none(), "系统默认").clicked() {
                    selected = Some(None);
                }
                match &dialog.languages {
                    Languages::Loading(_) => {
                        ui.label("正在读取系统听写语言…");
                    }
                    Languages::Failed(error) => {
                        ui.colored_label(crate::ui::theme::red(), format!("无法读取听写语言：{error}"));
                    }
                    Languages::Ready(languages) => {
                        if current.is_some_and(|id| !languages.iter().any(|choice| choice.id == id))
                        {
                            ui.colored_label(crate::ui::theme::red(), "上次选择的听写语言不可用");
                        } else if languages.is_empty() {
                            ui.label("系统未列出可用的听写语言");
                        }
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                for choice in languages {
                                    if ui
                                        .selectable_label(
                                            current == Some(&choice.id),
                                            &choice.label,
                                        )
                                        .clicked()
                                    {
                                        selected = Some(Some(choice.id.clone()));
                                    }
                                }
                            });
                    }
                }
                if let Some(error) = &dialog.save_error {
                    ui.colored_label(crate::ui::theme::red(), error);
                }
                ui.add_space(10.0);
                (selected, ui.button("关闭").clicked())
            });
        let close = modal.inner.1 || modal.should_close();
        if let Some(selected) = modal.inner.0 {
            match self.dictation.save(&self.root, selected) {
                Ok(()) => self.dictation.dialog = None,
                Err(error) => {
                    if let Some(dialog) = &mut self.dictation.dialog {
                        dialog.save_error = Some(format!("无法保存听写语言：{error:#}"));
                    }
                }
            }
        } else if close {
            self.dictation.dialog = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictation_preference_round_trips_and_can_return_to_system_default() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let root = directory.path();
        let mut preferences = Preferences::load(root);
        assert!(preferences.selected.is_none());
        preferences.save(root, Some("en-GB".into()))?;
        assert_eq!(Preferences::load(root).selected.as_deref(), Some("en-GB"));
        preferences.save(root, None)?;
        assert!(Preferences::load(root).selected.is_none());
        Ok(())
    }
}
