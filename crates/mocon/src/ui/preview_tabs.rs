use super::{
    Artifact,
    Color32,
    DETAIL_SIZE,
    Frame,
    ICON_BUTTON_SIZE,
    Icon,
    Picture,
    RESIZE_EDGE,
    RichText,
    TITLEBAR_HEIGHT,
    egui,
    icon_button,
    quote_table,
    render_markdown,
    window_controls,
};
use crate::run::{ATTACHMENT_PAGE_BYTES, text_boundary};
use std::{cell::OnceCell, ops::Range};

const TAB_GAP: f32 = 4.0;

fn tab_width(available: f32, count: usize) -> (f32, bool) {
    let neighbors = count.saturating_sub(1) as f32;
    let per_tab = (available - neighbors * TAB_GAP) / count.max(1) as f32;
    let compact = count > 1 && per_tab < 112.0;
    let width = if compact {
        let icon_slot = ICON_BUTTON_SIZE + TAB_GAP;
        (available - neighbors * icon_slot)
            .max(112.0)
            .min((available - icon_slot).max(64.0))
    } else {
        per_tab
    };
    (width.min(available).clamp(48.0, 192.0), compact)
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Source {
    Draft(u64),
    Attachment(i64, usize),
    Library(i64, usize),
    Artifact(i64, usize),
    WebSnapshot(i64, usize),
    Project(i64, usize),
    Wiki(i64, usize),
    WebPage(i64, usize),
    Memory(crate::store::MemoryRef),
    SharedAttachment(u128, usize),
    SharedArtifact(u128, usize),
    SharedCitation(u128, [u8; 32]),
}

pub(super) enum Content {
    Text(Artifact),
    Table(super::table_preview::TablePreview),
    Image(egui::TextureHandle),
    #[cfg(any(windows, target_os = "macos"))]
    Document {
        file: super::filens_preview::PreviewFile,
        text: Option<Artifact>,
        plain: bool,
    },
}

pub(super) struct Tab {
    pub source: Source,
    pub name: String,
    pub content: Content,
    pub(super) editable: bool,
    text_citation: Option<TextCitation>,
    patch: OnceCell<Option<super::patch_preview::Patch>>,
    selecting_text: bool,
}

struct TextCitation {
    range: Range<usize>,
    scroll: bool,
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Excerpt {
    pub name: String,
    pub text: String,
}

impl Excerpt {
    fn from_selection(source: &str, content: &str, bytes: Range<usize>) -> Option<Self> {
        let selection = content
            .get(bytes.clone())
            .filter(|text| !text.trim().is_empty())?;
        let first = content[..bytes.start]
            .bytes()
            .filter(|&byte| byte == b'\n')
            .count()
            + 1;
        let last = first
            + selection
                .strip_suffix('\n')
                .unwrap_or(selection)
                .bytes()
                .filter(|&byte| byte == b'\n')
                .count();
        let short_name: String = source
            .chars()
            .filter(|ch| !ch.is_control())
            .take(40)
            .collect();
        let short_name = short_name.replace(['/', '\\', '<', '>', ':', '"', '|', '?', '*'], "_");
        Some(Self {
            name: format!("片段 {first}–{last} · {short_name}.txt"),
            text: format!("来源 {source} · 第 {first}–{last} 行\n\n{selection}"),
        })
    }
}

#[derive(Default)]
pub(super) struct Tabs {
    files: Vec<Tab>,
    active: usize,
    reveal_active: bool,
    #[cfg(any(windows, target_os = "macos"))]
    pub(super) viewer: super::filens_preview::Viewer,
}

#[derive(Default)]
pub(super) struct Output {
    pub hidden: bool,
    pub attach: Option<(i64, usize)>,
    pub excerpt: Option<Excerpt>,
    pub document_editor: Option<(i64, usize)>,
    pub document_export: Option<(i64, usize)>,
    pub html_open: Option<(i64, usize)>,
    pub html_export: Option<(i64, usize)>,
    pub project_open: Option<(i64, usize)>,
    pub text_export: Option<(String, String)>,
    pub web_snapshot_export: Option<(i64, usize)>,
    pub image_export: Option<(i64, usize)>,
    pub picture: Option<Picture>,
    #[cfg(any(windows, target_os = "macos"))]
    pub image_ocr: Option<Source>,
    #[cfg(any(windows, target_os = "macos"))]
    pub document: Option<(Source, egui::Rect)>,
}

impl Tabs {
    pub(super) fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub(super) fn prune_memories(
        &mut self,
        mut granted: impl FnMut(crate::store::MemoryRef) -> bool,
    ) {
        for index in (0..self.files.len()).rev() {
            if let Source::Memory(reference) = self.files[index].source
                && !granted(reference)
            {
                self.close(index);
            }
        }
    }

    pub(super) fn activate(&mut self, source: Source) -> bool {
        let Some(index) = self.files.iter().position(|tab| tab.source == source) else {
            return false;
        };
        self.active = index;
        self.reveal_active = true;
        true
    }

    pub(super) fn image(&self, source: Source) -> Option<&egui::TextureHandle> {
        match &self.files.iter().find(|tab| tab.source == source)?.content {
            Content::Image(texture) => Some(texture),
            _ => None,
        }
    }

    pub(super) fn push(&mut self, tab: Tab) {
        self.active = self.files.len();
        self.files.push(tab);
        self.reveal_active = true;
    }

    pub(super) fn jump_to(&mut self, source: Source, line: usize) -> anyhow::Result<()> {
        use anyhow::Context as _;

        let tab = self
            .files
            .get_mut(self.active)
            .filter(|tab| tab.source == source)
            .context("找不到引用的预览标签")?;
        let range = match &mut tab.content {
            Content::Text(text) => local_search::line_range(&text.content, line),
            Content::Table(_) | Content::Image(_) => None,
            #[cfg(any(windows, target_os = "macos"))]
            Content::Document { file, text, plain } => {
                let text = text.as_ref().context("找不到引用正文")?;
                let range =
                    local_search::line_range(&text.content, line).context("找不到引用的正文行")?;
                *plain = file.jump_to(&text.content[range.clone()]).is_err();
                Some(range)
            }
        }
        .context("找不到引用的正文行")?;
        tab.text_citation = Some(TextCitation {
            range,
            scroll: true,
        });
        Ok(())
    }

    pub(super) fn highlight_text(
        &mut self,
        source: Source,
        range: std::ops::Range<usize>,
    ) -> anyhow::Result<()> {
        use anyhow::Context as _;
        let tab = self
            .files
            .get_mut(self.active)
            .filter(|tab| tab.source == source)
            .context("找不到引用的预览标签")?;
        let Content::Text(artifact) = &tab.content else {
            anyhow::bail!("找不到可定位的正文");
        };
        artifact
            .content
            .get(range.clone())
            .context("找不到引用的原文")?;
        tab.text_citation = Some(TextCitation {
            range,
            scroll: true,
        });
        Ok(())
    }

    pub(super) fn prune_library(&mut self, mut granted: impl FnMut(i64) -> bool) -> bool {
        let mut any = false;
        for index in (0..self.files.len()).rev() {
            if let Source::Library(record, _) = self.files[index].source {
                if granted(record) {
                    any = true;
                } else {
                    self.close(index);
                }
            }
        }
        any
    }

    pub(super) fn commit_draft(&mut self, turn: i64, attachments: &[crate::run::Attachment]) {
        for (index, attachment) in attachments.iter().enumerate() {
            if let Some(tab) = self
                .files
                .iter_mut()
                .find(|tab| tab.source == Source::Draft(attachment.id))
            {
                tab.source = Source::Attachment(turn, index);
            }
        }
    }

    pub(super) fn close_source(&mut self, source: Source) {
        if let Some(index) = self.files.iter().position(|tab| tab.source == source) {
            self.close(index);
        }
    }

    fn close(&mut self, index: usize) {
        self.files.remove(index);
        if index < self.active {
            self.active -= 1;
        }
        self.active = self.active.min(self.files.len().saturating_sub(1));
        self.reveal_active = true;
    }

    pub(super) fn active_menu(&mut self, ui: &mut egui::Ui, output: &mut Output, image_ocr: bool) {
        if let Some(tab) = self
            .files
            .get_mut(self.active)
            .filter(|tab| tab.has_actions())
        {
            ui.menu_button("当前文件", |ui| tab.actions(ui, output, image_ocr));
        }
    }

    fn tab_strip(&mut self, ui: &mut egui::Ui, output: &mut Output, image_ocr: bool) {
        use egui::{Align, Layout, Vec2};

        let (width, compact) = tab_width(ui.available_width(), self.files.len());
        let reveal = std::mem::take(&mut self.reveal_active);
        let mut activate = None;
        let mut close = None;
        ui.spacing_mut().scroll = egui::style::ScrollStyle::thin();
        egui::ScrollArea::horizontal()
            .id_salt("file-tabs")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(0.0, TITLEBAR_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = TAB_GAP;
                        for (index, tab) in self.files.iter_mut().enumerate() {
                            ui.push_id(tab.source, |ui| {
                                let selected = index == self.active;
                                let (response, tab_rect) = if compact && !selected {
                                    let button = icon_button(ui, tab.icon(), &tab.name, true, None);
                                    let rect = button.rect;
                                    (button, rect)
                                } else {
                                    let color = if selected { crate::ui::theme::accent() } else { crate::ui::theme::muted() };
                                    let group = Frame::new()
                                        .fill(if selected { crate::ui::theme::tint() } else { crate::ui::theme::paper() })
                                        .stroke(egui::Stroke::new(
                                            1.0,
                                            if selected {
                                                crate::ui::theme::accent().gamma_multiply(0.40)
                                            } else {
                                                crate::ui::theme::line()
                                            },
                                        ))
                                        .corner_radius(5)
                                        .show(ui, |ui| {
                                            ui.spacing_mut().item_spacing.x = 0.0;
                                            ui.horizontal(|ui| {
                                                let title = RichText::new(&tab.name)
                                                    .size(DETAIL_SIZE)
                                                    .color(color);
                                                let title = ui
                                                    .add_sized(
                                                        [width - 23.0, ICON_BUTTON_SIZE - 2.0],
                                                        egui::Button::selectable(selected, title)
                                                            .truncate()
                                                            .frame(false),
                                                    )
                                                    .on_hover_text(&tab.name);
                                                let dismiss = ui.add_sized(
                                                    [21.0, ICON_BUTTON_SIZE - 2.0],
                                                    egui::Button::new(
                                                        RichText::new("×").color(color),
                                                    )
                                                    .frame(false),
                                                );
                                                dismiss.widget_info(|| {
                                                    egui::WidgetInfo::labeled(
                                                        egui::WidgetType::Button,
                                                        true,
                                                        format!("关闭 {}", tab.name),
                                                    )
                                                });
                                                if dismiss.on_hover_text("关闭标签页").clicked()
                                                {
                                                    close = Some(index);
                                                }
                                                title
                                            })
                                            .inner
                                        });
                                    (group.inner, group.response.rect)
                                };
                                if response.clicked() && !selected {
                                    activate = Some(index);
                                }
                                response.context_menu(|ui| {
                                    if tab.has_actions() {
                                        tab.actions(ui, output, image_ocr);
                                        ui.separator();
                                    }
                                    if ui.button("关闭标签页").clicked() {
                                        close = Some(index);
                                        ui.close();
                                    }
                                });
                                if (selected && reveal) || response.gained_focus() {
                                    ui.scroll_to_rect_animation(
                                        tab_rect,
                                        Some(Align::Center),
                                        egui::style::ScrollAnimation::none(),
                                    );
                                }
                            });
                        }
                    },
                );
            });
        if let Some(index) = activate {
            self.active = index;
            self.reveal_active = compact;
            ui.ctx().request_repaint();
        }
        if let Some(index) = close {
            self.close(index);
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn show(
        &mut self,
        ctx: &egui::Context,
        markdown: &mut egui_commonmark::CommonMarkCache,
        header_fill: Color32,
        image_ocr: bool,
        patch_previews: bool,
    ) -> Output {
        let available = ctx.available_rect().width();
        let max = (available - 320.0)
            .max(available * 0.45)
            .min(available * 0.63)
            .clamp(1.0, 780.0);
        let min = max.min(280.0);
        egui::SidePanel::right("file-previews")
            .default_width(440.0_f32.clamp(min, max))
            .width_range(min..=max)
            .frame(Frame::new())
            .show(ctx, |ui| {
                use egui::{Align, Layout, Vec2};
                let mut output = Output::default();
                ui.spacing_mut().item_spacing.y = 0.0;
                let width = ui.available_width();
                let header = Frame::new()
                    .fill(header_fill)
                    .inner_margin(egui::Margin::symmetric(12, 0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new((width - 24.0).max(1.0), TITLEBAR_HEIGHT),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                window_controls(ui);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(ui.available_width().max(1.0), TITLEBAR_HEIGHT),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        if icon_button(
                                            ui,
                                            Icon::CollapsePreview,
                                            "收起文件预览",
                                            true,
                                            None,
                                        )
                                        .clicked()
                                        {
                                            output.hidden = true;
                                            ctx.request_repaint();
                                        }
                                        self.tab_strip(ui, &mut output, image_ocr);
                                    },
                                );
                            },
                        );
                    });
                let header = header.response.rect;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(ui.max_rect().left(), header.bottom()),
                        ui.max_rect().max,
                    ),
                    0.0,
                    crate::ui::theme::paper(),
                );
                ui.painter().hline(
                    header.x_range(),
                    header.bottom() - 0.5,
                    egui::Stroke::new(1.0, crate::ui::theme::line()),
                );
                let Some(tab) = self.files.get_mut(self.active) else {
                    output.hidden = true;
                    return output;
                };
                // Keep the divider and window edge available to native resize gestures.
                Frame::new()
                    .inner_margin(egui::Margin {
                        left: 5,
                        top: 0,
                        right: RESIZE_EDGE as i8,
                        bottom: RESIZE_EDGE as i8,
                    })
                    .show(ui, |ui| {
                        ui.push_id(tab.source, |ui| match &mut tab.content {
                            Content::Text(text) => {
                                let patch = if patch_previews
                                    && !tab.selecting_text
                                    && matches!(
                                        tab.source,
                                        Source::Artifact(..) | Source::SharedArtifact(..)
                                    )
                                    && super::patch_preview::supports(text)
                                {
                                    tab.patch.get_or_init(|| {
                                        super::patch_preview::Patch::parse(&text.content)
                                    });
                                    tab.patch.get_mut().and_then(Option::as_mut)
                                } else {
                                    None
                                };
                                if let Some(patch) = patch {
                                    patch.show(ui);
                                } else {
                                    output.excerpt = text_preview(
                                        ui,
                                        text,
                                        markdown,
                                        &mut tab.text_citation,
                                        &mut tab.selecting_text,
                                    );
                                }
                            }
                            Content::Table(table) => table.show(ui),
                            Content::Image(texture) => {
                                ui.vertical_centered(|ui| {
                                    ui.add(
                                        egui::Image::new(&*texture).max_size(ui.available_size()),
                                    );
                                });
                            }
                            #[cfg(any(windows, target_os = "macos"))]
                            Content::Document { file, text, plain } => {
                                if let Some(text) =
                                    text.as_ref().filter(|_| *plain || tab.selecting_text)
                                {
                                    output.excerpt = text_preview(
                                        ui,
                                        text,
                                        markdown,
                                        &mut tab.text_citation,
                                        &mut tab.selecting_text,
                                    );
                                } else {
                                    output.document =
                                        Some((tab.source, self.viewer.placeholder(ui, file)));
                                }
                            }
                        });
                    });
                output
            })
            .inner
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub(super) fn sync_webviews(
        &mut self,
        ctx: &egui::Context,
        window: &eframe::Frame,
        placement: Option<(Source, egui::Rect)>,
    ) {
        if let Some((source, rect)) = placement
            && let Some(tab) = self
                .files
                .get_mut(self.active)
                .filter(|tab| tab.source == source)
            && let Content::Document {
                file, plain: false, ..
            } = &mut tab.content
        {
            self.viewer.show(ctx, window, rect, file);
        } else {
            self.viewer.hide();
        }
    }
}

impl Tab {
    pub(super) fn new(source: Source, name: String, content: Content) -> Self {
        Self {
            source,
            name,
            content,
            editable: false,
            text_citation: None,
            patch: OnceCell::new(),
            selecting_text: false,
        }
    }

    fn icon(&self) -> Icon {
        if matches!(self.content, Content::Image(_)) {
            return Icon::Image;
        }
        if matches!(self.content, Content::Table(_)) {
            return Icon::File("表");
        }
        Icon::File(
            match super::attachment_cards::extension(&self.name).as_str() {
                "PDF" => "PDF",
                "XLS" | "XLSX" | "XLSM" | "CSV" => "XLS",
                "PPT" | "PPTX" | "ODP" => "PPT",
                "DOC" | "DOCX" | "DOCM" | "DOT" | "DOTX" | "WPS" | "WPT" | "ODT" | "OTT"
                | "RTF" => "DOC",
                "MD" => "MD",
                "TXT" => "TXT",
                _ => "",
            },
        )
    }

    fn has_actions(&self) -> bool {
        if self.editable {
            return true;
        }
        match &self.content {
            Content::Text(_) | Content::Image(_) => true,
            Content::Table(_) => false,
            #[cfg(any(windows, target_os = "macos"))]
            Content::Document { file, text, .. } => {
                text.is_some()
                    || (matches!(self.source, Source::Attachment(..)) && file.can_extract_text())
            }
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui, output: &mut Output, _image_ocr: bool) {
        if let Source::Artifact(turn, index) = self.source
            && let Content::Text(text) = &self.content
            && let Some(save_label) = if text.analysis_report_source().is_some() {
                Some("保存分析报告")
            } else {
                crate::plugins::library_site::file_title(text).map(|_| "保存知识库网页")
            }
        {
            if ui.button("用浏览器打开").clicked() {
                output.html_open = Some((turn, index));
                ui.close();
            }
            if ui.button(save_label).clicked() {
                output.html_export = Some((turn, index));
                ui.close();
            }
            return;
        }
        let can_select = match &self.content {
            Content::Text(text) => {
                text.comparison.is_none()
                    && !text.content.is_empty()
                    && text.analysis_report_source().is_none()
                    && crate::plugins::library_site::file_title(text).is_none()
            }
            #[cfg(any(windows, target_os = "macos"))]
            Content::Document {
                text: Some(text), ..
            } => !text.content.is_empty(),
            _ => false,
        };
        if can_select
            && !self.selecting_text
            && matches!(
                self.source,
                Source::Draft(_)
                    | Source::Attachment(..)
                    | Source::Artifact(..)
                    | Source::SharedAttachment(..)
                    | Source::SharedArtifact(..)
            )
            && ui.button("选择原文片段").clicked()
        {
            self.selecting_text = true;
            ui.close();
        }
        if self.editable
            && let Source::Artifact(turn, index) = self.source
        {
            if ui.button("保存文档").clicked() {
                output.document_export = Some((turn, index));
                ui.close();
            }
            if ui.button("用系统应用编辑副本").clicked() {
                output.document_editor = Some((turn, index));
                ui.close();
            }
        }
        if let Source::Artifact(turn, index) = self.source
            && let Content::Text(text) = &self.content
            && crate::plugins::software::saved_source(&text.name, &text.content).is_some()
            && ui.button("在浏览器运行").clicked()
        {
            output.project_open = Some((turn, index));
            ui.close();
        }
        let attach_label = "添加到当前提问";
        #[cfg(any(windows, target_os = "macos"))]
        let attach_label = if matches!(self.content, Content::Document { text: None, .. }) {
            "提取正文并添加到当前提问"
        } else {
            attach_label
        };
        if let Source::Attachment(turn, index) = self.source
            && ui.button(attach_label).clicked()
        {
            output.attach = Some((turn, index));
            ui.close();
        }
        match &mut self.content {
            Content::Table(_) => {}
            Content::Text(text) => {
                let save_label = if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::lut::file_content(text).is_some()
                {
                    Some("保存 LUT 文件")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::calendar_event::file_content(text).is_some()
                {
                    Some("保存日历文件")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::cad_plate::file_content(text).is_some()
                {
                    Some("保存 DXF")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::pcb_board::file_content(text).is_some()
                {
                    Some("保存 KiCad 板框")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::screenplay::file_content(text).is_some()
                {
                    Some("保存 Fountain 剧本")
                } else if matches!(
                    self.source,
                    Source::Draft(_) | Source::Attachment(..) | Source::Artifact(..)
                ) && super::attachment_cards::extension(&self.name) == "SRT"
                {
                    Some("保存字幕文件")
                } else if matches!(self.source, Source::Artifact(..))
                    && text.software_source().is_some()
                {
                    Some("保存产物文件")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::software::saved_source(&text.name, &text.content).is_some()
                {
                    Some("保存项目 ZIP")
                } else if matches!(self.source, Source::Artifact(..))
                    && text.name.starts_with("patch-test-")
                    && text.name.ends_with(".txt")
                {
                    Some("保存测试报告")
                } else if matches!(self.source, Source::Artifact(..))
                    && text.name == deep_analysis::SUMMARY_FILE
                {
                    Some("保存核对摘要")
                } else if matches!(self.source, Source::Artifact(..))
                    && text.name == crate::plugins::native_file::TEXT_RESULT
                {
                    Some("保存文本结果")
                } else if matches!(self.source, Source::Artifact(..))
                    && text.name == crate::plugins::pdf_forms::FIELD_CATALOG
                {
                    Some("保存表单字段目录")
                } else if matches!(self.source, Source::Artifact(..))
                    && crate::plugins::investment_review::file_content(text).is_some()
                {
                    Some("保存投资结果 CSV")
                } else {
                    None
                };
                if save_label.is_some_and(|label| ui.button(label).clicked()) {
                    output.text_export = Some((self.name.clone(), text.content.clone()));
                    ui.close();
                }
                copy_text(ui, text);
            }
            Content::Image(texture) => {
                if let Source::Artifact(turn, index) = self.source
                    && ui.button("保存图片").clicked()
                {
                    output.image_export = Some((turn, index));
                    ui.close();
                }
                if let Source::WebSnapshot(turn, index) = self.source
                    && ui.button("保存网页截图").clicked()
                {
                    output.web_snapshot_export = Some((turn, index));
                    ui.close();
                }
                #[cfg(any(windows, target_os = "macos"))]
                if _image_ocr
                    && matches!(self.source, Source::Draft(_) | Source::Attachment(..))
                    && ui.button("识别文字并加入当前提问").clicked()
                {
                    output.image_ocr = Some(self.source);
                    ui.close();
                }
                if ui.button("查看大图").clicked() {
                    output.picture = Some(Picture {
                        name: self.name.clone(),
                        texture: texture.clone(),
                    });
                    ui.close();
                }
            }
            #[cfg(any(windows, target_os = "macos"))]
            Content::Document {
                text: Some(text),
                plain,
                ..
            } => {
                if ui
                    .button(if *plain {
                        "查看版式"
                    } else {
                        "查看正文"
                    })
                    .clicked()
                {
                    *plain = !*plain;
                    ui.close();
                }
                copy_text(ui, text);
            }
            #[cfg(any(windows, target_os = "macos"))]
            Content::Document { text: None, .. } => {}
        }
    }
}

fn copy_text(ui: &mut egui::Ui, text: &Artifact) {
    if ui.button("复制正文").clicked() {
        ui.ctx().copy_text(text.content.clone());
        ui.close();
    }
}

fn text_preview(
    ui: &mut egui::Ui,
    text: &Artifact,
    markdown: &mut egui_commonmark::CommonMarkCache,
    citation: &mut Option<TextCitation>,
    selecting: &mut bool,
) -> Option<Excerpt> {
    if text.analysis_report_source().is_some() {
        ui.heading("分析报告");
        ui.label("从「当前文件」菜单用浏览器打开报告，或保存离线 HTML。");
        return None;
    }
    if let Some(title) = crate::plugins::library_site::file_title(text) {
        ui.heading(title);
        ui.label("从「当前文件」菜单打开或保存知识库网页。");
        return None;
    }
    let content = &text.content;
    let pages = content.len().div_ceil(ATTACHMENT_PAGE_BYTES);
    let paginated = text.comparison.is_none() && pages > 1;
    let page = if paginated {
        let id = ui.make_persistent_id("text-page");
        let mut page = ui
            .ctx()
            .data(|data| data.get_temp::<usize>(id))
            .unwrap_or(0);
        if let Some(citation) = citation.as_ref().filter(|citation| citation.scroll) {
            page = citation.range.start / ATTACHMENT_PAGE_BYTES;
        }
        page = page.min(pages - 1);
        ui.horizontal(|ui| {
            if ui
                .add_enabled(page > 0, egui::Button::new("上一页"))
                .clicked()
            {
                page -= 1;
            }
            ui.label(format!("第 {} / {pages} 页", page + 1));
            if ui
                .add_enabled(page + 1 < pages, egui::Button::new("下一页"))
                .clicked()
            {
                page += 1;
            }
        });
        ui.ctx().data_mut(|data| data.insert_temp(id, page));
        page
    } else {
        0
    };
    let start = text_boundary(content, page * ATTACHMENT_PAGE_BYTES);
    let end = if paginated {
        text_boundary(content, (page + 1) * ATTACHMENT_PAGE_BYTES)
    } else {
        content.len()
    };
    if *selecting {
        if let Some(citation) = citation {
            citation.scroll = false;
        }
        // ponytail: select within the existing preview page. The editor only lays out that page.
        let slice = &content[start..end];
        let editor = ui.make_persistent_id(("excerpt-text", page));
        let selected = egui::TextEdit::load_state(ui.ctx(), editor)
            .and_then(|state| state.cursor.char_range())
            .filter(|range| !range.is_empty())
            .and_then(|range| {
                let range = range.as_sorted_char_range();
                let byte = |index| {
                    slice
                        .char_indices()
                        .map(|(offset, _)| offset)
                        .chain(std::iter::once(slice.len()))
                        .nth(index)
                };
                let bytes = byte(range.start)?..byte(range.end)?;
                (!slice[bytes.clone()].trim().is_empty())
                    .then_some(start + bytes.start..start + bytes.end)
            });
        let excerpt = ui
            .horizontal_wrapped(|ui| {
                if ui.button("返回预览").clicked() {
                    *selecting = false;
                    ui.ctx().request_repaint();
                }
                if ui
                    .add_enabled(selected.is_some(), egui::Button::new("将选区加入提问"))
                    .clicked()
                {
                    selected.and_then(|bytes| Excerpt::from_selection(&text.name, content, bytes))
                } else {
                    None
                }
            })
            .inner;
        egui::ScrollArea::vertical()
            .id_salt(("excerpt-scroll", page))
            .show(ui, |ui| {
                let mut source = slice;
                ui.add(
                    egui::TextEdit::multiline(&mut source)
                        .id(editor)
                        .desired_rows(1)
                        .desired_width(f32::INFINITY)
                        .frame(false),
                );
            });
        return excerpt;
    }
    egui::ScrollArea::new([text.comparison.is_some(), true])
        .id_salt(("text-preview", page))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.add_space(10.0);
            if let Some(comparison) = &text.comparison {
                quote_table(ui, comparison);
            } else if let Some(citation) = citation
                .as_mut()
                .filter(|citation| (start..end).contains(&citation.range.start))
            {
                let first = citation.range.start;
                let last = citation.range.end.min(end);
                if first > start {
                    ui.add(
                        egui::Label::new(content[start..first].trim_end_matches(['\r', '\n']))
                            .wrap()
                            .selectable(true),
                    );
                }
                let line = RichText::new(&content[first..last]).background_color(crate::ui::theme::tint());
                let row = ui.add(egui::Label::new(line).wrap().selectable(true));
                if std::mem::take(&mut citation.scroll) {
                    row.scroll_to_me(Some(egui::Align::Center));
                }
                let tail = content[last..end]
                    .strip_prefix("\r\n")
                    .or_else(|| content[last..end].strip_prefix('\n'))
                    .unwrap_or(&content[last..end]);
                if !tail.is_empty() {
                    ui.add(egui::Label::new(tail).wrap().selectable(true));
                }
            } else if paginated {
                ui.add(
                    egui::Label::new(&content[start..end])
                        .wrap()
                        .selectable(true),
                );
            } else if text.name.to_ascii_lowercase().ends_with(".md") {
                render_markdown(ui, markdown, content);
            } else {
                ui.add(egui::Label::new(content).wrap().selectable(true));
            }
        });
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Attachment;

    #[test]
    fn preview_tabs_compact_when_titles_no_longer_fit() {
        assert_eq!(tab_width(344.0, 3), (112.0, false));
        assert_eq!(tab_width(343.0, 3), (192.0, true));
        assert_eq!(tab_width(260.0, 5), (116.0, true));
        assert_eq!(tab_width(100.0, 10), (64.0, true));
        assert_eq!(tab_width(100.0, 1), (100.0, false));
    }

    #[test]
    fn preview_excerpt_keeps_original_lines_and_unicode() -> anyhow::Result<()> {
        use anyhow::Context as _;

        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let selected = "🙂\r\n  重点乙";
        let source = "开头🙂\r\n  重点乙\r\n后记";
        let text = Artifact {
            name: "测试.diff".into(),
            content: format!("{}\n{source}", "x".repeat(ATTACHMENT_PAGE_BYTES - 1)),
            comparison: None,
            image: None,
            video: None,
            document: None,
            template: None,
        };
        let start = "开头".chars().count();
        let end = start + selected.chars().count();
        let mut choosing = true;
        let mut saved = None;
        let mut markdown = egui_commonmark::CommonMarkCache::default();
        let mut render = |ctx: &egui::Context| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let page = ui.make_persistent_id("text-page");
                ui.ctx().data_mut(|data| data.insert_temp(page, 1_usize));
                let id = ui.make_persistent_id(("excerpt-text", 1_usize));
                let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(end),
                        egui::text::CCursor::new(start),
                    )));
                state.store(ctx, id);
                saved = text_preview(ui, &text, &mut markdown, &mut None, &mut choosing);
            });
        };
        let frame = ctx.run(Default::default(), &mut render);
        let action = frame
            .platform_output
            .accesskit_update
            .and_then(|update| {
                update
                    .nodes
                    .into_iter()
                    .find_map(|(id, node)| (node.label() == Some("将选区加入提问")).then_some(id))
            })
            .context("原文选区没有可访问操作")?;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target: action,
                        data: None,
                    },
                )],
                ..Default::default()
            },
            &mut render,
        );
        let excerpt = saved.context("未生成原文片段附件")?;
        assert_eq!(excerpt.name, "片段 2–3 · 测试.diff.txt");
        assert_eq!(
            excerpt.text,
            format!("来源 测试.diff · 第 2–3 行\n\n{selected}")
        );
        Ok(())
    }

    fn click_action(ctx: &egui::Context, tab: &mut Tab, label: &str) -> anyhow::Result<Output> {
        use anyhow::Context as _;

        let mut output = Output::default();
        ctx.enable_accesskit();
        let mut render = |ctx: &egui::Context| {
            egui::CentralPanel::default().show(ctx, |ui| tab.actions(ui, &mut output, false));
        };
        let frame = ctx.run(Default::default(), &mut render);
        let action = frame
            .platform_output
            .accesskit_update
            .and_then(|update| {
                update
                    .nodes
                    .into_iter()
                    .find_map(|(id, node)| (node.label() == Some(label)).then_some(id))
            })
            .context("缺少可访问的保存操作")?;
        let _ = ctx.run(
            egui::RawInput {
                events: vec![egui::Event::AccessKitActionRequest(
                    egui::accesskit::ActionRequest {
                        action: egui::accesskit::Action::Click,
                        target: action,
                        data: None,
                    },
                )],
                ..Default::default()
            },
            &mut render,
        );
        Ok(output)
    }

    #[test]
    fn subtitle_save_action_preserves_the_complete_srt() -> anyhow::Result<()> {
        use anyhow::Context as _;

        const SRT: &str =
            "1\n00:00:01,020 --> 00:00:02,600\n开场\n\n2\n00:00:02,600 --> 00:00:05,115\n第一项\n";
        let name = "字幕.srt";
        let draft = Attachment::from_bytes(name.into(), SRT.as_bytes().to_vec())?;
        let mut tab = Tab::new(
            Source::Draft(draft.id),
            name.into(),
            Content::Text(Artifact {
                name: name.into(),
                content: draft.text().context("字幕附件缺正文")?.to_owned(),
                comparison: None,
                image: None,
                video: None,
                document: None,
                template: None,
            }),
        );
        let output = click_action(&egui::Context::default(), &mut tab, "保存字幕文件")?;
        let (saved_name, text) = output.text_export.context("保存操作未取得字幕")?;
        assert_eq!(saved_name, name);
        let directory = tempfile::tempdir()?;
        let path = directory.path().join(saved_name);
        crate::store::atomic_write(&path, text.as_bytes())?;
        assert_eq!(std::fs::read_to_string(path)?, SRT);
        tab.source = Source::Artifact(1, 0);
        let output = click_action(&egui::Context::default(), &mut tab, "保存字幕文件")?;
        assert_eq!(output.text_export, Some((name.into(), SRT.into())));
        Ok(())
    }

    #[test]
    fn web_snapshot_save_action_preserves_the_original_jpeg() -> anyhow::Result<()> {
        use anyhow::Context as _;
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use serde_json::json;

        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes).encode(
            &[120, 30, 200],
            1,
            1,
            image::ExtendedColorType::Rgb8,
        )?;
        let turn = serde_json::from_value(json!({
            "prompt":"截图", "model":"test", "attachments":[], "reply":"",
            "status":"Complete", "artifacts":[], "activities":[{"elapsed_ms":0,
                "kind":{"Tool":{"title":"渲染网页","ok":true,"preview":{"WebSnapshot":{
                    "title":"样页","url":"https://example.com/","text":"测试", "jpeg":STANDARD.encode(&bytes)
                }}}}
            }]
        }))?;
        let directory = tempfile::tempdir()?;
        let mut history = crate::store::History::open(&directory.path().join("history.sqlite3"))?;
        let (_, saved) = history.begin(None, turn, &[])?;
        let ctx = egui::Context::default();
        let texture = super::super::image_texture(&ctx, "样页", &bytes, 1024)?;
        let mut tab = Tab::new(
            Source::WebSnapshot(saved.id, 0),
            "样页".into(),
            Content::Image(texture),
        );
        let output = click_action(&ctx, &mut tab, "保存网页截图")?;
        let (turn, index) = output.web_snapshot_export.context("缺少网页截图保存操作")?;
        let record = history.turn(turn)?;
        let (title, exported) = super::super::web_snapshot(&record, index)?;
        assert_eq!(title, "样页");
        let path = directory.path().join("web-screenshot.jpg");
        crate::store::atomic_write(&path, &exported)?;
        assert_eq!(std::fs::read(path)?, bytes);
        Ok(())
    }

    #[test]
    fn tab_identity_survives_sending_a_draft_and_closing_neighbors() -> anyhow::Result<()> {
        let draft = Attachment::from_bytes("notes.txt".into(), b"draft notes".to_vec())?;
        let draft_source = Source::Draft(draft.id);
        let saved_source = Source::Attachment(42, 0);
        let other_source = Source::Attachment(43, 0);
        let tab = |source, content: &str| {
            Tab::new(
                source,
                "notes.txt".into(),
                Content::Text(Artifact {
                    name: "notes.txt".into(),
                    content: content.into(),
                    comparison: None,
                    image: None,
                    video: None,
                    document: None,
                    template: None,
                }),
            )
        };
        let mut tabs = Tabs::default();
        tabs.push(tab(draft_source, "draft notes"));
        tabs.push(tab(other_source, "other notes"));
        tabs.commit_draft(42, &[draft]);
        assert!(!tabs.activate(draft_source));
        assert!(tabs.activate(saved_source));
        assert_eq!(tabs.active, 0);
        assert_eq!(tabs.files.len(), 2);
        tabs.close(0);
        assert_eq!(tabs.files[tabs.active].source, other_source);
        tabs.close(0);
        assert!(tabs.is_empty());
        Ok(())
    }
}
