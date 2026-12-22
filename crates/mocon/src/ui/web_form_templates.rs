use super::{App, ImportTarget, Page, PreviewSource, egui};
use crate::plugins::{Workflow, WorkflowKind};
use crate::run::{
    Attachment, FormCorrection, FormTemplateSource, MAX_TEMPLATE_BYTES, MAX_TEMPLATE_FIELDS,
    WebFormTemplate, editable_template, prefill_address, saved_template_address,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

// ponytail: use the native picker as the template list. Add a catalog if URL search is needed.
const DIRECTORY: &str = "web-form-templates";
const PREFIX: &str = "模板 - ";
const SELECTORS: [(&str, &str); 3] = [
    ("name", "name 属性"),
    ("id", "id 属性"),
    ("purpose", "字段用途"),
];

pub(super) struct Editor {
    task: Option<i64>,
    original: Option<u64>,
    inspected_workflow: Option<String>,
    name: String,
    page: String,
    form: u64,
    fields: Vec<TemplateField>,
    correction: Option<CorrectionEditor>,
    focus_name: bool,
    error: Option<String>,
}

struct CorrectionEditor {
    evidence: FormCorrection,
    original: Attachment,
    choices: BTreeMap<String, String>,
    saved: Option<PathBuf>,
    update_saved: bool,
}

impl CorrectionEditor {
    fn show(&mut self, ui: &mut egui::Ui) {
        ui.label(&self.original.name);
        ui.label(&self.evidence.page);
        ui.label(format!("表单 {}", self.evidence.form));
        for (old, chosen) in &mut self.choices {
            ui.push_id(old, |ui| {
                let label = ui.label(format!("未找到 {old}"));
                let selected = self
                    .evidence
                    .candidates
                    .iter()
                    .find(|item| &item.selector == chosen);
                let selected = selected.map_or_else(
                    || "保留原字段".into(),
                    |item| format!("{} · {}", item.label, item.selector),
                );
                egui::ComboBox::from_id_salt("new-selector")
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(chosen, String::new(), "保留原字段");
                        for field in &self.evidence.candidates {
                            ui.selectable_value(
                                chosen,
                                field.selector.clone(),
                                format!("{} · {}", field.label, field.selector),
                            );
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
        }
        if self.saved.is_some() {
            ui.checkbox(&mut self.update_saved, "同时更新本机已保存的模板");
        }
    }

    fn attachment(&self) -> Result<Attachment> {
        let source = self.original.text().context("表单模板须为 UTF-8 文本")?;
        let mut document = source
            .parse::<toml_edit::DocumentMut>()
            .map_err(|_| anyhow::anyhow!("无法打开原模板"))?;
        let values = document
            .get_mut("values")
            .and_then(toml_edit::Item::as_table_like_mut)
            .context("原模板缺少字段")?;
        let mut changed = false;
        for (old, new) in &self.choices {
            if new.is_empty() {
                continue;
            }
            ensure!(
                self.evidence.missing.contains(old)
                    && self
                        .evidence
                        .candidates
                        .iter()
                        .any(|field| &field.selector == new),
                "只能使用本次检查确认的字段"
            );
            ensure!(!values.contains_key(new), "同一字段只能使用一次：{new}");
            let previous = values.key(old).context("原模板字段已变更")?;
            let key = toml_edit::Key::new(new)
                .with_leaf_decor(previous.leaf_decor().clone())
                .with_dotted_decor(previous.dotted_decor().clone());
            let value = values.remove(old).context("原模板字段已变更")?;
            values.entry_format(&key).or_insert(value);
            changed = true;
        }
        ensure!(changed, "请选择至少一个替换字段");
        let attachment = Attachment::from_bytes(
            self.original.name.clone(),
            document.to_string().into_bytes(),
        )?;
        let (_, template) = editable_template(&attachment, &self.evidence.page)?;
        ensure!(template.form == self.evidence.form, "模板表单已变更");
        Ok(attachment)
    }
}

struct TemplateField {
    selector: &'static str,
    key: String,
    value: String,
    label: Option<String>,
}

impl Default for TemplateField {
    fn default() -> Self {
        Self {
            selector: "name",
            key: String::new(),
            value: String::new(),
            label: None,
        }
    }
}

impl Editor {
    fn attachment(&self) -> Result<Attachment> {
        let name = self.name.trim();
        ensure!(!name.is_empty(), "请输入模板名称");
        let name = if name.to_ascii_lowercase().ends_with(".toml") {
            name.to_owned()
        } else {
            format!("{name}.toml")
        };
        check_name(&name)?;
        let mut values = BTreeMap::new();
        for field in &self.fields {
            if self.inspected_workflow.is_some() && field.value.trim().is_empty() {
                continue;
            }
            ensure!(!field.key.trim().is_empty(), "请填写每一项的字段标识");
            ensure!(!field.value.trim().is_empty(), "请填写每一项的值");
            let key = format!("{}:{}", field.selector, field.key);
            ensure!(
                values.insert(key, field.value.clone()).is_none(),
                "同一字段标识只能填一次"
            );
        }
        ensure!(!values.is_empty(), "至少填写一个字段值");
        WebFormTemplate::attachment(name, self.page.trim().to_owned(), self.form, values)
    }
}

impl App {
    fn prefill_target(&self) -> Option<&Workflow> {
        self.selected_workflow()
            .filter(|workflow| workflow.kind == WorkflowKind::WebFormPrefill)
            .or_else(|| {
                self.workflows
                    .iter()
                    .find(|workflow| workflow.kind == WorkflowKind::WebFormPrefill)
            })
    }

    pub(super) fn draft_accepts_form(&self, page: &str) -> bool {
        self.draft.attachments.is_empty()
            && self.attachment_import.is_none()
            && (self.draft.text.trim().is_empty()
                || prefill_address(&self.draft.text).is_some_and(|url| url.as_str() == page))
    }

    pub(super) fn inspected_form_action(
        &self,
        ui: &mut egui::Ui,
        source: &FormTemplateSource,
    ) -> Option<u64> {
        self.prefill_target()?;
        let ready = self.draft_accepts_form(&source.page);
        let label = "从字段新建模板";
        let unavailable = "请先处理当前草稿，或仅填入此表单的网址";
        if let Some((&form, _)) = source
            .forms
            .first_key_value()
            .filter(|_| source.forms.len() == 1)
        {
            return ui
                .add_enabled_ui(ready, |ui| super::quiet_action(ui, label))
                .inner
                .on_disabled_hover_text(unavailable)
                .clicked()
                .then_some(form);
        }
        let mut picked = None;
        ui.add_enabled_ui(ready, |ui| {
            ui.menu_button(label, |ui| {
                for (form, fields) in &source.forms {
                    if ui
                        .button(format!("表单 {form} · {} 个可填字段", fields.len()))
                        .clicked()
                    {
                        picked = Some(*form);
                        ui.close();
                    }
                }
            })
            .response
            .on_disabled_hover_text(unavailable);
        });
        picked
    }

    pub(super) fn start_inspected_form(&mut self, index: usize, form: u64) -> Result<()> {
        let source = self
            .turns
            .get(index)
            .and_then(|record| record.turn.form_template_source())
            .context("找不到这次表单检查")?;
        self.web_form_editor = Some(self.inspected_form_editor(source, form)?);
        Ok(())
    }

    fn inspected_form_editor(&self, source: &FormTemplateSource, form: u64) -> Result<Editor> {
        let workflow = self
            .prefill_target()
            .context("请先安装「网页表单预填」工作流")?;
        ensure!(
            self.draft_accepts_form(&source.page),
            "请先处理当前草稿，或仅填入此表单的网址"
        );
        let fields = source
            .forms
            .get(&form)
            .context("找不到选中的表单")?
            .iter()
            .map(|field| {
                let (selector, key) = selector_parts(&field.selector)?;
                Ok(TemplateField {
                    selector,
                    key: key.to_owned(),
                    value: String::new(),
                    label: Some(field.label.clone()),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(!fields.is_empty(), "此表单没有可用字段");
        Ok(Editor {
            task: self.selected,
            original: None,
            inspected_workflow: Some(workflow.id.clone()),
            name: String::new(),
            page: source.page.clone(),
            form,
            fields,
            correction: None,
            focus_name: true,
            error: None,
        })
    }

    pub(super) fn form_correction_action(
        &self,
        ui: &mut egui::Ui,
        evidence: &FormCorrection,
        workflow: Option<&str>,
    ) -> bool {
        let Some(workflow) = workflow else {
            return false;
        };
        if !self.has_prefill_workflow(workflow) {
            return false;
        }
        ui.add_enabled_ui(self.draft_accepts_form(&evidence.page), |ui| {
            super::quiet_action(ui, "修正失效字段")
        })
        .inner
        .on_disabled_hover_text("请先处理当前草稿，或仅填入此表单的网址")
        .clicked()
    }

    pub(super) fn start_form_correction(&mut self, index: usize) -> Result<()> {
        let record = self.turns.get(index).context("找不到原运行")?;
        let evidence = record
            .turn
            .form_correction()
            .context("原运行缺少字段检查")?;
        ensure!(self.draft_accepts_form(&evidence.page), "请先处理当前草稿");
        let workflow = record
            .turn
            .workflow_id
            .as_deref()
            .filter(|id| self.has_prefill_workflow(id))
            .context("请先启用原网页表单预填工作流")?;
        let original = self.history.attachment(record, 0)?;
        let (_, template) = editable_template(&original, &evidence.page)?;
        check_name(&original.name)?;
        ensure!(
            template.form == evidence.form
                && evidence
                    .missing
                    .iter()
                    .all(|old| template.values.contains_key(old)),
            "原模板与字段检查不一致"
        );
        let directory = self.root.join(DIRECTORY);
        let path = directory.join(format!("{PREFIX}{}", original.name));
        let saved = read_local_template(&directory, &path)
            .ok()
            .filter(|bytes| original.text().is_some_and(|text| text.as_bytes() == bytes))
            .map(|_| path);
        let choices = evidence
            .missing
            .iter()
            .cloned()
            .map(|old| (old, String::new()))
            .collect();
        self.web_form_editor = Some(Editor {
            task: self.selected,
            original: None,
            inspected_workflow: Some(workflow.to_owned()),
            name: original.name.clone(),
            page: evidence.page.clone(),
            form: evidence.form,
            fields: Vec::new(),
            correction: Some(CorrectionEditor {
                evidence: evidence.clone(),
                original,
                choices,
                saved,
                update_saved: false,
            }),
            focus_name: false,
            error: None,
        });
        Ok(())
    }

    pub(super) fn show_form_templates(&mut self, ui: &mut egui::Ui, window: &eframe::Frame) {
        ui.menu_button("表单模板", |ui| {
            let directory = self.root.join(DIRECTORY);
            let attached = self.draft.attachments.len();
            if ui
                .add_enabled(
                    self.attachment_import.is_none() && attached <= 1,
                    egui::Button::new(if attached == 1 {
                        "编辑当前模板…"
                    } else {
                        "新建模板…"
                    }),
                )
                .clicked()
            {
                ui.close();
                match self.form_template_editor() {
                    Ok(editor) => self.web_form_editor = Some(editor),
                    Err(error) => self.fail("无法打开模板编辑器", error),
                }
            }
            if ui
                .add_enabled(
                    self.attachment_import.is_none() && self.draft.attachments.is_empty(),
                    egui::Button::new("选用已保存模板…"),
                )
                .clicked()
            {
                ui.close();
                match directory.symlink_metadata() {
                    Ok(meta) if meta.is_dir() => {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_parent(window)
                            .set_title("选用已保存的表单模板")
                            .set_directory(&directory)
                            .add_filter("TOML", &["toml"])
                            .pick_file()
                            && let Err(error) = self.apply_form_template(&path)
                        {
                            self.fail("无法选用表单模板", error);
                        }
                    }
                    Err(error) if error.kind() == ErrorKind::NotFound => {
                        self.fail("暂无已保存模板", "先添加一份 TOML，再点「保存当前模板」");
                    }
                    _ => self.fail("无法打开模板目录", "模板目录须为本机普通文件夹"),
                }
            }
            if ui
                .add_enabled(
                    self.attachment_import.is_none() && self.draft.attachments.len() == 1,
                    egui::Button::new("保存当前模板"),
                )
                .clicked()
            {
                ui.close();
                match save(&directory, &self.draft.attachments[0], &self.draft.text) {
                    Ok(_) => self.notice = Some(("已保存表单模板".into(), false)),
                    Err(error) => self.fail("无法保存表单模板", error),
                }
            }
            if ui.button("复制模板目录").clicked() {
                ui.ctx().copy_text(directory.to_string_lossy().into_owned());
                ui.close();
            }
        });
    }

    fn form_template_editor(&self) -> Result<Editor> {
        let mut editor = Editor {
            task: self.selected,
            original: None,
            inspected_workflow: None,
            name: String::new(),
            page: prefill_address(&self.draft.text).map_or_else(String::new, |url| url.to_string()),
            form: 1,
            fields: vec![TemplateField::default()],
            correction: None,
            focus_name: true,
            error: None,
        };
        if let [file] = self.draft.attachments.as_slice() {
            let (page, template) = editable_template(file, "")?;
            editor.original = Some(file.id);
            editor.name = file.name.clone();
            editor.page = page.to_string();
            editor.form = template.form;
            editor.fields = template
                .values
                .into_iter()
                .map(|(key, value)| {
                    let (selector, key) = selector_parts(&key)?;
                    Ok(TemplateField {
                        selector,
                        key: key.to_owned(),
                        value,
                        label: None,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
        }
        Ok(editor)
    }

    pub(super) fn show_form_template_editor(&mut self, ctx: &egui::Context) {
        let Some(mut editor) = self.web_form_editor.take() else {
            return;
        };
        let inspected = editor.inspected_workflow.is_some();
        if self.page != Page::Task
            || self.selected != editor.task
            || (!inspected && !self.is_prefill_workflow())
        {
            return;
        }
        let viewport = ctx.content_rect();
        let dialog = egui::Modal::new(egui::Id::new("web-form-template-editor"))
            .frame(
                egui::Frame::new()
                    .fill(crate::ui::theme::paper())
                    .corner_radius(14)
                    .inner_margin(20),
            )
            .show(ctx, |ui| {
                ui.set_width((viewport.width() - 56.0).clamp(180.0, 480.0));
                ui.label(super::heading(
                    if editor.correction.is_some() {
                        "修正失效字段"
                    } else if editor.original.is_some() {
                        "编辑表单模板"
                    } else {
                        "新建表单模板"
                    },
                    20.0,
                ));
                egui::ScrollArea::vertical()
                    .max_height(viewport.height() * 0.65)
                    .show(ui, |ui| {
                        if let Some(correction) = &mut editor.correction {
                            correction.show(ui);
                            return;
                        }
                        let name = text_field(ui, "模板名称", &mut editor.name, 200);
                        if std::mem::take(&mut editor.focus_name) {
                            name.request_focus();
                        }
                        if inspected {
                            ui.label(&editor.page);
                            ui.label(format!("表单 {} · 按需填写字段", editor.form));
                        } else {
                            text_field(ui, "网页地址", &mut editor.page, 4096);
                            ui.horizontal(|ui| {
                                let label = ui.label("表单编号");
                                ui.add(egui::DragValue::new(&mut editor.form).range(1..=u64::MAX))
                                    .labelled_by(label.id);
                            });
                        }
                        let mut remove = None;
                        let can_remove = editor.fields.len() > 1;
                        for (index, field) in editor.fields.iter_mut().enumerate() {
                            ui.separator();
                            ui.push_id(index, |ui| {
                                if let Some(label) = &field.label {
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{}:{}",
                                            field.selector, field.key
                                        ))
                                        .color(crate::ui::theme::muted()),
                                    );
                                    text_field(ui, label, &mut field.value, 512);
                                    return;
                                }
                                ui.horizontal(|ui| {
                                    let label = ui.label("匹配方式");
                                    let selected = SELECTORS
                                        .iter()
                                        .find(|(key, _)| *key == field.selector)
                                        .unwrap()
                                        .1;
                                    egui::ComboBox::from_id_salt("selector")
                                        .selected_text(selected)
                                        .show_ui(ui, |ui| {
                                            for (key, label) in SELECTORS {
                                                ui.selectable_value(
                                                    &mut field.selector,
                                                    key,
                                                    label,
                                                );
                                            }
                                        })
                                        .response
                                        .labelled_by(label.id);
                                    if can_remove && ui.small_button("移除此项").clicked() {
                                        remove = Some(index);
                                    }
                                });
                                ui.columns(2, |columns| {
                                    text_field(&mut columns[0], "字段标识", &mut field.key, 480);
                                    text_field(&mut columns[1], "填写值", &mut field.value, 512);
                                });
                            });
                        }
                        if let Some(index) = remove {
                            editor.fields.remove(index);
                        }
                        if !inspected
                            && ui
                                .add_enabled(
                                    editor.fields.len() < MAX_TEMPLATE_FIELDS,
                                    egui::Button::new("添加字段"),
                                )
                                .clicked()
                        {
                            editor.fields.push(TemplateField::default());
                        }
                    });
                if let Some(error) = &editor.error {
                    ui.colored_label(crate::ui::theme::red(), error);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let apply = ui.add(super::primary("用于这次提问", 112.0)).clicked();
                    if ui.button("取消").clicked() {
                        ui.close();
                    }
                    apply
                })
                .inner
            });
        if dialog.inner {
            match self.apply_form_editor(&editor) {
                Ok(()) => return,
                Err(error) => editor.error = Some(error.to_string()),
            }
        } else if !dialog.backdrop_response.clicked() && dialog.should_close() {
            return;
        }
        self.web_form_editor = Some(editor);
    }

    fn apply_form_editor(&mut self, editor: &Editor) -> Result<()> {
        ensure!(self.selected == editor.task, "请回到原来的任务草稿");
        if let Some(correction) = &editor.correction {
            ensure!(self.draft_accepts_form(&editor.page), "草稿已更改，请核对当前草稿");
            let workflow = editor.inspected_workflow.as_deref().filter(|id| self.has_prefill_workflow(id))
                .context("请先启用原网页表单预填工作流")?;
            let attachment = correction.attachment()?;
            if correction.update_saved {
                let path = correction
                    .saved
                    .as_deref()
                    .context("找不到对应的本机模板")?;
                let directory = self.root.join(DIRECTORY);
                ensure!(
                    directory.symlink_metadata()?.is_dir(),
                    "模板目录须为本机普通文件夹"
                );
                // ponytail: serialize in-app replacements for the whole template directory.
                // External editors are checked against the original bytes below.
                let lock = fs::OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(false)
                    .open(directory.join(".edit.lock"))?;
                lock.try_lock().context("另一窗口正在更新本机表单模板")?;
                let current = read_local_template(&directory, path)?;
                ensure!(
                    correction
                        .original
                        .text()
                        .is_some_and(|text| text.as_bytes() == current),
                    "本机模板已更改。可取消更新本机模板，仅用于本次提问"
                );
                crate::store::atomic_write(
                    path,
                    attachment.text().context("模板须为 UTF-8 文本")?.as_bytes(),
                )?;
                self.notice = Some(("已更新本机表单模板".into(), false));
            }
            return self.use_form_template(attachment, None, Some(workflow));
        }
        self.use_form_template(
            editor.attachment()?,
            editor.original,
            editor.inspected_workflow.as_deref(),
        )
    }

    fn apply_form_template(&mut self, path: &Path) -> Result<()> {
        let directory = self.root.join(DIRECTORY);
        let bytes = read_local_template(&directory, path)?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("模板文件名须为 UTF-8")?;
        let name = name.strip_prefix(PREFIX).unwrap_or(name);
        self.use_form_template(Attachment::from_bytes(name.to_owned(), bytes)?, None, None)
    }

    fn is_prefill_workflow(&self) -> bool {
        self.selected_workflow()
            .is_some_and(|workflow| workflow.kind == WorkflowKind::WebFormPrefill)
    }

    fn has_prefill_workflow(&self, id: &str) -> bool {
        self.workflows
            .iter()
            .any(|workflow| workflow.id == id && workflow.kind == WorkflowKind::WebFormPrefill)
    }

    fn use_form_template(
        &mut self,
        attachment: Attachment,
        original: Option<u64>,
        inspected_workflow: Option<&str>,
    ) -> Result<()> {
        let prefill = match inspected_workflow {
            Some(id) => self.has_prefill_workflow(id),
            None => self.is_prefill_workflow(),
        };
        ensure!(prefill, "请选择「网页表单预填」工作流");
        let same_source = match self.draft.attachments.as_slice() {
            [] => original.is_none(),
            [file] => original == Some(file.id),
            _ => false,
        };
        ensure!(
            same_source && self.attachment_import.is_none(),
            "草稿附件已更改，请核对当前草稿"
        );
        let address = saved_template_address(&attachment, &self.draft.text)?;
        if let Some(file) = self.draft.attachments.pop() {
            let source = PreviewSource::Draft(file.id);
            self.thumbnails.media.remove(&source);
            self.previews.close_source(source);
        }
        if self.draft.text.trim().is_empty() {
            self.draft.text = address.to_string();
        }
        if let Some(workflow) = inspected_workflow {
            self.draft.workflow = Some(workflow.to_owned());
            self.draft.generic = false;
            self.draft.capture = None;
            self.clear_intent();
        }
        self.draft.goal = false;
        self.draft.consultation = None;
        self.finish_attachments(ImportTarget::Draft(self.selected), vec![attachment], vec![]);
        Ok(())
    }
}

fn read_local_template(directory: &Path, path: &Path) -> Result<Vec<u8>> {
    ensure!(
        directory.symlink_metadata()?.is_dir()
            && path.parent().context("模板缺少目录")?.canonicalize()?
                == directory.canonicalize()?
            && path.symlink_metadata()?.is_file(),
        "请选择模板目录里的普通文件"
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_TEMPLATE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_TEMPLATE_BYTES, "TOML 模板超过 32 KiB");
    Ok(bytes)
}

fn selector_parts(selector: &str) -> Result<(&'static str, &str)> {
    let (kind, key) = selector.split_once(':').context("模板字段缺少匹配方式")?;
    let &(kind, _) = SELECTORS
        .iter()
        .find(|(name, _)| *name == kind)
        .context("模板字段匹配方式无效")?;
    Ok((kind, key))
}

fn text_field(ui: &mut egui::Ui, title: &str, value: &mut String, limit: usize) -> egui::Response {
    let label = ui.label(title);
    ui.add(
        egui::TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .char_limit(limit),
    )
    .labelled_by(label.id)
}

fn check_name(name: &str) -> Result<()> {
    ensure!(
        name.len() <= 200
            && !name.contains(|ch: char| ch.is_control() || "<>:\"/\\|?*".contains(ch)),
        "模板文件名无效"
    );
    Ok(())
}

fn save(directory: &Path, template: &Attachment, prompt: &str) -> Result<PathBuf> {
    saved_template_address(template, prompt)?;
    let name = &template.name;
    check_name(name)?;
    fs::create_dir_all(directory)?;
    ensure!(
        directory.symlink_metadata()?.is_dir(),
        "模板目录须为本机普通文件夹"
    );
    let path = directory.join(format!("{PREFIX}{name}"));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(template.text().context("模板须为 UTF-8 文本")?.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist_noclobber(&path).map_err(|error| {
        if error.error.kind() == ErrorKind::AlreadyExists {
            anyhow::anyhow!("同名模板已存在。可在模板目录中重命名或移除旧模板。")
        } else {
            error.into()
        }
    })?;
    Ok(path)
}

#[test]
fn saved_form_template_reopens_only_for_its_bound_page() -> Result<()> {
    const SOURCE: &str = r#"# 采购表单
version = 1
page = "https://example.com/request?lang=zh"
form = 2
[values]
"name:company" = "示例公司"
"name:email" = "buyers@example.com"
"#;
    let root = tempfile::tempdir()?;
    let directory = root.path().join(DIRECTORY);
    let original = Attachment::from_bytes("采购.toml".into(), SOURCE.as_bytes().to_vec())?;
    let target = "https://example.com/request?lang=zh";
    let mismatch = "https://example.com/request?lang=en";
    assert!(save(&directory, &original, mismatch).is_err());
    assert!(!directory.exists());
    let saved = save(&directory, &original, target)?;
    let changed = Attachment::from_bytes(
        "采购.toml".into(),
        SOURCE.replace("示例公司", "其他公司").into_bytes(),
    )?;
    assert!(save(&directory, &changed, target).is_err());
    assert_eq!(fs::read_to_string(&saved)?, SOURCE);

    crate::plugins::cli::launch(
        root.path(),
        ["install".into(), "web-form-prefill".into()].into_iter(),
    )?;
    let mut app = App::open(root.path().to_owned())?;
    app.draft.workflow = Some("web-form-prefill".into());
    app.draft.text = mismatch.into();
    assert!(app.apply_form_template(&saved).is_err());
    assert!(app.draft.attachments.is_empty());
    assert_eq!(app.draft.text, mismatch);
    app.draft.text.clear();
    app.draft.goal = true;
    app.draft.consultation = Some("another-model".into());
    let outside = root.path().join("采购.toml");
    fs::write(&outside, SOURCE)?;
    assert!(app.apply_form_template(&outside).is_err());
    app.apply_form_template(&saved)?;
    assert_eq!(app.draft.text, target);
    assert!(!app.draft.goal && app.draft.consultation.is_none());
    assert_eq!(app.draft.attachments.len(), 1);
    assert_eq!(app.draft.attachments[0].name, "采购.toml");
    assert_eq!(app.draft.attachments[0].text(), Some(SOURCE));

    let mut editor = app.form_template_editor()?;
    assert_eq!((editor.page.as_str(), editor.form), (target, 2));
    editor.fields[0].value = "改为青墨公司".into();
    editor.fields.push(TemplateField {
        selector: "name",
        key: "company".into(),
        value: "重复内容".into(),
        label: None,
    });
    assert!(app.apply_form_editor(&editor).is_err());
    editor.fields.pop();
    app.draft.text = mismatch.into();
    assert!(app.apply_form_editor(&editor).is_err());
    assert_eq!(app.draft.attachments[0].text(), Some(SOURCE));
    app.draft.text = target.into();

    let ctx = egui::Context::default();
    super::install_style(&ctx, super::load_fonts());
    ctx.enable_accesskit();
    app.page = Page::Task;
    app.web_form_editor = Some(editor);
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 650.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                app.show_form_template_editor(ctx);
            },
        )
    };
    let _ = frame(&mut app, vec![]);
    let output = frame(&mut app, vec![]);
    let nodes = output
        .platform_output
        .accesskit_update
        .context("缺少模板编辑器控件")?
        .nodes;
    let apply = nodes
        .iter()
        .find(|(_, node)| node.label() == Some("用于这次提问"))
        .map(|(id, _)| *id)
        .context("缺少应用模板按钮")?;
    let _ = frame(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target: apply,
                data: None,
            },
        )],
    );
    assert!(app.web_form_editor.is_none());
    let (_, edited) = editable_template(&app.draft.attachments[0], target)?;
    assert_eq!(edited.values["name:company"], "改为青墨公司");
    assert_eq!(edited.values["name:email"], "buyers@example.com");
    assert_eq!(fs::read_to_string(&saved)?, SOURCE);

    app.draft.attachments.clear();
    let mut editor = app.form_template_editor()?;
    assert_eq!(editor.page, target);
    editor.name = "新表单".into();
    editor.fields[0].selector = "id";
    editor.fields[0].key = "contact".into();
    editor.fields[0].value = "柳青".into();
    app.apply_form_editor(&editor)?;
    assert_eq!(app.draft.attachments[0].name, "新表单.toml");
    let (_, new) = editable_template(&app.draft.attachments[0], target)?;
    assert_eq!(
        new.values,
        BTreeMap::from([("id:contact".to_owned(), "柳青".to_owned())])
    );
    Ok(())
}

#[test]
fn completed_form_inspection_seeds_the_selected_draft_with_only_eligible_fields() -> Result<()> {
    use crate::run::{Run, RunStatus, Turn};
    use model_gateway::{Config, Gateway};
    use serde_json::json;

    let page = "https://example.com/request?lang=zh";
    let mut inspection = json!({"url": page, "forms": {"partial": false, "fields": [
        {"form": 2, "name": "contact", "id": "buyer", "label": "联系人", "type": "text", "value": "PRIVATE"},
        {"form": 2, "name": "contact", "id": "locked", "type": "text", "readonly": true},
        {"form": 2, "name": "company", "label": "公司", "type": "text"},
        {"form": 2, "name": "secret", "type": "text", "purpose": "one-time-code"},
        {"form": 3, "name": "card", "type": "text", "purpose": "cc-number"}
    ]}});
    let source = FormTemplateSource::from_page(&inspection).context("缺少可用字段")?;
    let saved_source = serde_json::to_value(&source)?;
    let text = saved_source.to_string();
    assert!(!text.contains("PRIVATE") && !text.contains("locked") && !text.contains("secret"));
    assert_eq!(source.forms.keys().copied().collect::<Vec<_>>(), [2]);
    assert_eq!(
        source.forms[&2]
            .iter()
            .map(|item| item.selector.as_str())
            .collect::<Vec<_>>(),
        ["id:buyer", "name:company"]
    );
    inspection["forms"]["partial"] = json!(true);
    assert!(FormTemplateSource::from_page(&inspection).is_none());

    let root = tempfile::tempdir()?;
    crate::plugins::cli::launch(
        root.path(),
        ["install".into(), "web-form-prefill".into()].into_iter(),
    )?;
    let mut app = App::open(root.path().to_owned())?;
    let run = Run {
        gateway: Gateway::new(Config::parse(
            "[providers.local]\nbase_url='http://127.0.0.1:9/v1'\n[routes]\nlocal=[{provider='local',model='fixture'}]",
        )?)?,
        model: "local".into(),
        prompt: page.into(),
        context: Default::default(),
        workflow: None,
        attachments: vec![],
        history_path: None,
    };
    let mut checkpoint = serde_json::to_value(run.checkpoint(false)?)?;
    checkpoint["form_template"] = saved_source;
    let turn = Turn {
        prompt: page.into(),
        model: String::new(),
        workflow: Some("识别网页表单".into()),
        workflow_id: Some("web-form-inspection".into()),
        retry_of: None,
        reply_version: None,
        attachments: vec![],
        images: vec![],
        documents: vec![],
        reply: "已检查 2 个表单。".into(),
        activities: vec![],
        artifacts: vec![],
        status: RunStatus::Complete,
        checkpoint: Some(serde_json::from_value(checkpoint)?),
        interrupted_reply: String::new(),
    };
    let (task, record) = app.history.begin(None, turn, &[])?;
    app.selected = Some(task);
    app.turns.push(app.history.turn(record.id)?);
    app.draft.text = "另一条未发送的提问".into();
    assert!(app.start_inspected_form(0, 2).is_err());
    assert_eq!(app.draft.text, "另一条未发送的提问");
    app.draft.text.clear();

    let ctx = egui::Context::default();
    super::install_style(&ctx, super::load_fonts());
    ctx.enable_accesskit();
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 650.0),
                )),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
            },
        )
    };
    let output = frame(&mut app, vec![]);
    let (target, _) = output
        .platform_output
        .accesskit_update
        .context("缺少对话控件")?
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some("从字段新建模板"))
        .context("缺少从字段新建模板按钮")?;
    let _ = frame(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )],
    );
    let mut editor = app.web_form_editor.take().context("模板编辑器未打开")?;
    assert_eq!(editor.page, page);
    assert_eq!(editor.form, 2);
    assert!(app.draft.text.is_empty() && app.draft.attachments.is_empty());
    editor.name = "采购".into();
    editor.fields[0].value = "青墨团队".into();
    app.apply_form_editor(&editor)?;
    assert_eq!(app.draft.workflow.as_deref(), Some("web-form-prefill"));
    assert_eq!(app.draft.text, page);
    let (_, template) = editable_template(&app.draft.attachments[0], page)?;
    assert_eq!(
        template.values,
        BTreeMap::from([("id:buyer".into(), "青墨团队".into())])
    );
    Ok(())
}

#[test]
fn completed_prefill_repairs_the_bound_template_and_checks_saved_edits() -> Result<()> {
    use crate::run::{Run, RunStatus};
    use model_gateway::{Config, Gateway};
    use serde_json::json;

    let directory = tempfile::tempdir()?;
    let root = directory.path();
    crate::plugins::cli::launch(root, ["install".into(), "web-form-prefill".into()].into_iter())?;
    let mut app = App::open(root.to_owned())?;
    let page = "https://example.com/request?lang=zh";
    let text = format!("# 联系人模板\nversion = 1\npage = '{page}'\nform = 2\n\n[values]\n'name:old_name' = '原值' # 联系人\n'name:other_old' = '其他值'\n'name:company' = '固定公司'\n");
    let file = Attachment::from_bytes("采购.toml".into(), text.as_bytes().to_vec())?;
    let path = save(&root.join(DIRECTORY), &file, page)?;
    let run = Run {
        gateway: Gateway::new(Config::parse(
            "[providers.local]\nbase_url='http://127.0.0.1:9/v1'\n[routes]\nlocal=[{provider='local',model='fixture'}]",
        )?)?,
        model: "local".into(),
        prompt: page.into(),
        context: Default::default(),
        workflow: None,
        attachments: vec![file],
        history_path: None,
    };
    let mut checkpoint = serde_json::to_value(run.checkpoint(false)?)?;
    checkpoint["form_correction"] = json!({
        "page":page, "form":2, "missing":["name:old_name","name:other_old"],
        "candidates":[{"selector":"id:new_name","label":"联系人"}]
    });
    let mut turn = run.pending_turn(None, &serde_json::from_value(checkpoint)?);
    turn.status = RunStatus::Complete;
    turn.workflow_id = Some("web-form-prefill".into());
    turn.reply = "已匹配 1/3 项模板值。".into();
    let (task, _) = app.history.begin(None, turn, &run.attachments)?;
    app.select_task(Some(task), false);

    let ctx = egui::Context::default();
    super::install_style(&ctx, super::load_fonts());
    ctx.enable_accesskit();
    let frame = |app: &mut App, events| {
        ctx.run(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| app.thread(ui));
            },
        )
    };
    let target = frame(&mut app, vec![])
        .platform_output
        .accesskit_update
        .unwrap()
        .nodes
        .into_iter()
        .find(|(_, node)| node.label() == Some("修正失效字段"))
        .context("缺少修正入口")?
        .0;
    let _ = frame(
        &mut app,
        vec![egui::Event::AccessKitActionRequest(
            egui::accesskit::ActionRequest {
                action: egui::accesskit::Action::Click,
                target,
                data: None,
            },
        )],
    );
    let mut editor = app.web_form_editor.take().context("修正界面未打开")?;
    let correction = editor.correction.as_mut().unwrap();
    assert_eq!(correction.saved.as_deref(), Some(path.as_path()));
    correction
        .choices
        .insert("name:old_name".into(), "id:new_name".into());
    correction
        .choices
        .insert("name:other_old".into(), "id:new_name".into());
    assert!(app.apply_form_editor(&editor).is_err());
    let correction = editor.correction.as_mut().unwrap();
    correction
        .choices
        .insert("name:other_old".into(), "id:another_form".into());
    assert!(app.apply_form_editor(&editor).is_err());
    let correction = editor.correction.as_mut().unwrap();
    correction
        .choices
        .insert("name:other_old".into(), String::new());
    correction.update_saved = true;
    let edited_elsewhere = format!("# 已在别处修改\n{text}");
    fs::write(&path, &edited_elsewhere)?;
    assert!(app.apply_form_editor(&editor).is_err());
    assert!(app.draft.attachments.is_empty());
    assert_eq!(fs::read_to_string(&path)?, edited_elsewhere);
    fs::write(&path, &text)?;
    let lock = fs::File::options().write(true).open(root.join(DIRECTORY).join(".edit.lock"))?;
    lock.try_lock()?;
    assert!(app.apply_form_editor(&editor).is_err());
    assert_eq!(fs::read_to_string(&path)?, text);
    drop(lock);
    app.apply_form_editor(&editor)?;
    let [corrected] = app.draft.attachments.as_slice() else {
        anyhow::bail!("缺少修正后的模板");
    };
    let (_, saved) = editable_template(corrected, page)?;
    assert_eq!(
        saved.values,
        BTreeMap::from([
            ("id:new_name".into(), "原值".into()),
            ("name:company".into(), "固定公司".into()),
            ("name:other_old".into(), "其他值".into()),
        ])
    );
    assert_eq!(fs::read_to_string(&path)?, corrected.text().unwrap());
    assert!(
        corrected.text().unwrap().contains("# 联系人模板")
            && corrected.text().unwrap().contains("# 联系人\n")
    );
    assert_eq!(app.turns.len(), 1);
    Ok(())
}
