use super::preview_tabs::Source;
use super::{RichText, egui, heading};
use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

pub(super) enum Media {
    Texture(egui::TextureHandle),
    Excerpt(String),
}

#[derive(Default)]
pub(super) struct Thumbnails {
    pub media: HashMap<Source, Option<Media>>,
    #[cfg(any(windows, target_os = "macos"))]
    pub queue: std::collections::VecDeque<Source>,
    #[cfg(any(windows, target_os = "macos"))]
    pub pending: Option<(Source, u64, std::time::Instant)>,
}

impl Thumbnails {
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    pub(super) fn commit_draft(&mut self, turn: i64, attachments: &[crate::run::Attachment]) {
        for (index, attachment) in attachments.iter().enumerate() {
            let draft = Source::Draft(attachment.id);
            let saved = Source::Attachment(turn, index);
            if let Some(media) = self.media.remove(&draft) {
                self.media.insert(saved, media);
            }
            #[cfg(any(windows, target_os = "macos"))]
            {
                for source in &mut self.queue {
                    if *source == draft {
                        *source = saved;
                    }
                }
                if let Some((source, _, _)) = &mut self.pending
                    && *source == draft
                {
                    *source = saved;
                }
            }
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub(super) fn request(&mut self, source: Source) {
        if !self.media.contains_key(&source)
            && !self.pending.is_some_and(|(pending, ..)| pending == source)
            && !self.queue.contains(&source)
        {
            self.queue.push_back(source);
        }
    }
}

pub(super) struct Card {
    pub open: egui::Response,
    pub remove: bool,
}

pub(super) fn use_renderer(name: &str) -> bool {
    matches!(extension(name).as_str(), "PDF" | "XLS" | "XLSX" | "XLSM")
}

pub(super) fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.chars().take(7).collect::<String>().to_ascii_uppercase())
        .unwrap_or_else(|| "文件".into())
}

pub(super) fn show(
    ui: &mut egui::Ui,
    name: &str,
    media: Option<&Media>,
    has_layout: bool,
    preview_only: bool,
    removable: bool,
) -> Card {
    use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, Vec2, pos2};

    let width = ui.max_rect().width().clamp(85.0, 228.0);
    let (rect, open) = ui.allocate_exact_size(Vec2::new(width, 69.0), Sense::click());
    let remove = if removable {
        let area = Rect::from_min_size(
            pos2(rect.right() - 30.0, rect.top() + 7.0),
            Vec2::splat(23.0),
        );
        let reply = ui.interact(area, open.id.with("remove"), Sense::click());
        reply.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "移除附件")
        });
        Some(reply.on_hover_text("移除附件"))
    } else {
        None
    };
    open.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name));
    let open = open.on_hover_text(name);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let active = open.hovered() || open.has_focus();
        painter.rect(
            rect,
            8.0,
            if open.is_pointer_button_down_on() {
                crate::ui::theme::tint()
            } else {
                crate::ui::theme::paper()
            },
            Stroke::new(
                1.0,
                if active {
                    crate::ui::theme::accent().gamma_multiply(0.72)
                } else {
                    crate::ui::theme::line()
                },
            ),
            StrokeKind::Inside,
        );
        let tile = Rect::from_min_size(rect.min + Vec2::splat(7.0), Vec2::new(45.0, 55.0));
        painter.rect(
            tile,
            5.0,
            crate::ui::theme::canvas(),
            Stroke::new(1.0, crate::ui::theme::line()),
            StrokeKind::Inside,
        );
        let kind = extension(name);
        match media {
            Some(Media::Texture(texture)) => {
                let available = tile.shrink(3.0);
                let source = texture.size_vec2();
                let scale = (available.width() / source.x).min(available.height() / source.y);
                let fitted = Rect::from_center_size(available.center(), source * scale);
                painter.image(
                    texture.id(),
                    fitted,
                    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            Some(Media::Excerpt(text)) => {
                let page = tile.shrink2(Vec2::new(5.0, 4.0));
                painter.rect(page, 2.0, crate::ui::theme::paper(), Stroke::new(1.0, crate::ui::theme::line()), StrokeKind::Inside);
                let inset = page.shrink(3.0);
                let galley = painter.layout(
                    text.clone(),
                    FontId::proportional(4.4),
                    crate::ui::theme::muted(),
                    inset.width(),
                );
                painter
                    .with_clip_rect(inset)
                    .galley(inset.min, galley, crate::ui::theme::muted());
            }
            None => {
                let page = Rect::from_center_size(tile.center(), Vec2::new(23.0, 31.0));
                painter.rect(page, 3.0, crate::ui::theme::paper(), Stroke::new(1.0, crate::ui::theme::line()), StrokeKind::Inside);
                painter.text(
                    page.center(),
                    Align2::CENTER_CENTER,
                    &kind,
                    FontId::proportional(7.5),
                    crate::ui::theme::accent(),
                );
            }
        }
        let x = tile.right() + 9.0;
        let label_width = (rect.right() - x - if removable { 32.0 } else { 10.0 }).max(1.0);
        let label = egui::WidgetText::from(heading(name, 12.0)).into_galley(
            ui,
            Some(egui::TextWrapMode::Truncate),
            label_width,
            egui::TextStyle::Body,
        );
        painter.galley(pos2(x, rect.top() + 14.0), label, crate::ui::theme::ink());
        let meta = if preview_only {
            format!("{kind}  ·  仅预览")
        } else if !has_layout
            && crate::plugins::Filens::format(std::path::Path::new(name)).is_some()
        {
            format!("{kind}  ·  正文")
        } else {
            kind
        };
        let label = egui::WidgetText::from(RichText::new(meta).size(10.5).color(crate::ui::theme::muted()))
            .into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                label_width,
                egui::TextStyle::Body,
            );
        painter.galley(pos2(x, rect.top() + 39.0), label, crate::ui::theme::muted());
        if let Some(remove) = &remove {
            painter.rect(
                remove.rect,
                4.0,
                if remove.hovered() { crate::ui::theme::tint() } else { crate::ui::theme::canvas() },
                Stroke::new(1.0, crate::ui::theme::line()),
                StrokeKind::Inside,
            );
            painter.text(
                remove.rect.center(),
                Align2::CENTER_CENTER,
                "×",
                FontId::proportional(12.0),
                crate::ui::theme::muted(),
            );
        }
    }
    Card {
        open,
        remove: remove.is_some_and(|response| response.clicked()),
    }
}

pub(super) fn excerpt(text: &str) -> Option<Media> {
    let excerpt: String = text.trim().chars().take(230).collect();
    (!excerpt.is_empty()).then_some(Media::Excerpt(excerpt))
}

pub(super) fn office_cover(
    ctx: &egui::Context,
    name: &str,
    document: &crate::run::Document,
) -> Option<Media> {
    if !matches!(
        document.format,
        crate::run::DocumentFormat::Docx | crate::run::DocumentFormat::Pptx
    ) {
        return None;
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(document.bytes.as_ref())).ok()?;
    let index = archive
        .index_for_name("docProps/thumbnail.jpeg")
        .or_else(|| archive.index_for_name("docProps/thumbnail.png"))?;
    let mut data = Vec::new();
    archive
        .by_index(index)
        .ok()?
        .take(524_289)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() > 524_288 {
        return None;
    }
    super::image_texture(ctx, name, &data, 160)
        .ok()
        .map(Media::Texture)
}
