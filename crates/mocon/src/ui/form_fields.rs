use crate::plugins::structured_form::{Field, FormAnswer, Kind, TEXT_BYTES};
use eframe::egui::{self, Context, Id, Ui};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn input(ui: &mut Ui, id: Id, fields: &[Field]) -> Option<FormAnswer> {
    let state = id.with("form-fields");
    let mut draft = ui
        .data(|data| data.get_temp::<Vec<String>>(state))
        .unwrap_or_default();
    draft.resize(fields.len(), String::new());
    let mut values = BTreeMap::new();
    let mut valid = true;
    for (field, text) in fields.iter().zip(&mut draft) {
        let field_id = state.with(&field.id);
        let title = if field.required {
            format!("{}（必填）", field.label)
        } else {
            field.label.clone()
        };
        let label = ui.label(title);
        let value = match field.kind {
            Kind::Text | Kind::Integer => {
                ui.add(
                    egui::TextEdit::singleline(text)
                        .id_salt(field_id)
                        .desired_width(f32::INFINITY)
                        .char_limit(TEXT_BYTES),
                )
                .labelled_by(label.id);
                let entered = text.trim();
                if entered.is_empty() {
                    None
                } else if field.kind == Kind::Integer {
                    match entered.parse::<i64>() {
                        Ok(integer) => Some(Value::from(integer)),
                        Err(_) => {
                            ui.label(egui::RichText::new("请输入整数").color(crate::ui::theme::red()));
                            valid = false;
                            None
                        }
                    }
                } else if entered.len() > TEXT_BYTES {
                    ui.label(egui::RichText::new("文本最多 512 字节").color(crate::ui::theme::red()));
                    valid = false;
                    None
                } else {
                    Some(Value::String(entered.into()))
                }
            }
            Kind::Select | Kind::Boolean => {
                let selected = match (field.kind, text.as_str()) {
                    (_, "") => "请选择",
                    (Kind::Boolean, "true") => "是",
                    (Kind::Boolean, "false") => "否",
                    _ => text.as_str(),
                };
                egui::ComboBox::from_id_salt(field_id)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        if !field.required {
                            ui.selectable_value(text, String::new(), "留空");
                        }
                        if field.kind == Kind::Boolean {
                            ui.selectable_value(text, "true".into(), "是");
                            ui.selectable_value(text, "false".into(), "否");
                        } else {
                            for option in &field.options {
                                ui.selectable_value(text, option.clone(), option);
                            }
                        }
                    })
                    .response
                    .labelled_by(label.id);
                if field.kind == Kind::Boolean {
                    text.parse::<bool>().ok().map(Value::Bool)
                } else {
                    (!text.is_empty()).then(|| Value::String(text.clone()))
                }
            }
        };
        if let Some(value) = value {
            values.insert(field.id.clone(), value);
        }
    }
    ui.data_mut(|data| data.insert_temp(state, draft));
    if !valid {
        return None;
    }
    FormAnswer { fields: values }.validate(fields).ok()
}

pub(super) fn clear(ctx: &Context, id: Id) {
    ctx.data_mut(|data| data.remove::<Vec<String>>(id.with("form-fields")));
}
