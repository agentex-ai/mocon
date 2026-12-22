use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const TEXT_BYTES: usize = 512;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Field {
    pub id: String,
    pub label: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Text,
    Integer,
    Select,
    Boolean,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FormAnswer {
    pub fields: BTreeMap<String, Value>,
}

pub(crate) fn properties() -> Value {
    json!({
        "question":{"type":"string","minLength":1,"maxLength":480},
        "fields":{"type":"array","minItems":1,"maxItems":8,"items":{
            "type":"object",
            "properties":{
                "id":{"type":"string","description":"稳定的字段键，ASCII 字母开头，可含数字和下划线"},
                "label":{"type":"string","description":"给用户看的字段名称"},
                "kind":{"type":"string","enum":["text","integer","select","boolean"]},
                "required":{"type":"boolean"},
                "options":{"type":"array","minItems":2,"maxItems":8,"items":{"type":"string"}}
            },
            "required":["id","label","kind"],"additionalProperties":false
        }}
    })
}

pub(crate) fn validate_fields(fields: &mut [Field]) -> Result<()> {
    ensure!((1..=8).contains(&fields.len()), "表单须有 1–8 个字段");
    let mut ids = BTreeSet::new();
    for field in fields {
        ensure!(
            field.id.len() <= 32
                && field.id.starts_with(|ch: char| ch.is_ascii_alphabetic())
                && field
                    .id
                    .bytes()
                    .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
                && ids.insert(field.id.clone()),
            "表单字段键须唯一，以 ASCII 字母开头，并且仅含字母、数字或下划线"
        );
        field.label = field.label.trim().into();
        ensure!(
            single_line(&field.label, 80),
            "表单字段名须为 1–80 字的单行文本"
        );
        if field.kind == Kind::Select {
            ensure!(
                (2..=8).contains(&field.options.len()),
                "单选字段须有 2–8 项"
            );
            for option in &mut field.options {
                *option = option.trim().into();
                ensure!(single_line(option, 120), "表单选项须为 1–120 字的单行文本");
            }
            ensure!(
                field.options.iter().collect::<BTreeSet<_>>().len() == field.options.len(),
                "单选字段的选项须互不重复"
            );
        } else {
            ensure!(field.options.is_empty(), "仅单选字段可声明选项");
        }
    }
    Ok(())
}

fn single_line(value: &str, max: usize) -> bool {
    !value.is_empty() && value.chars().count() <= max && !value.chars().any(char::is_control)
}

impl FormAnswer {
    pub(crate) fn validate(&self, fields: &[Field]) -> Result<Self> {
        ensure!(
            self.fields.len() <= fields.len()
                && self
                    .fields
                    .keys()
                    .all(|key| fields.iter().any(|f| &f.id == key)),
            "答案包含未知的表单字段"
        );
        let mut normalized = BTreeMap::new();
        for field in fields {
            let value = self.fields.get(&field.id);
            if value.is_none()
                || value
                    .and_then(Value::as_str)
                    .is_some_and(|value| value.trim().is_empty())
            {
                ensure!(!field.required, "请填写「{}」", field.label);
                continue;
            }
            let value = value.unwrap();
            let result = match field.kind {
                Kind::Text => {
                    let text = value.as_str().map(str::trim).filter(|text| {
                        text.len() <= TEXT_BYTES && !text.chars().any(char::is_control)
                    });
                    let Some(text) = text else {
                        bail!("「{}」须为最多 {TEXT_BYTES} 字节的单行文本", field.label)
                    };
                    Value::String(text.into())
                }
                Kind::Integer => value
                    .as_i64()
                    .map(Value::from)
                    .ok_or_else(|| anyhow::anyhow!("「{}」须为整数", field.label))?,
                Kind::Boolean => value
                    .as_bool()
                    .map(Value::Bool)
                    .ok_or_else(|| anyhow::anyhow!("请为「{}」选择是或否", field.label))?,
                Kind::Select => {
                    ensure!(
                        field
                            .options
                            .iter()
                            .any(|option| value.as_str() == Some(option)),
                        "请选择「{}」提供的选项",
                        field.label
                    );
                    value.clone()
                }
            };
            normalized.insert(field.id.clone(), result);
        }
        Ok(Self { fields: normalized })
    }

    pub(crate) fn preview(&self, fields: &[Field]) -> String {
        let lines = fields
            .iter()
            .filter_map(|field| {
                let value = self.fields.get(&field.id)?;
                let text = match value {
                    Value::String(text) => text.clone(),
                    Value::Bool(flag) => if *flag { "是" } else { "否" }.into(),
                    value => value.to_string(),
                };
                Some(format!("{} · {text}", field.label))
            })
            .collect::<Vec<_>>();
        if lines.is_empty() {
            "已提交表单".into()
        } else {
            lines.join("\n")
        }
    }
}

#[test]
fn structured_answer_requires_known_keys_preserves_false_and_normalizes_text() -> Result<()> {
    let mut fields = serde_json::from_value::<Vec<Field>>(json!([
        {"id":"name","label":" 姓名 ","kind":"text","required":true},
        {"id":"count","label":"数量","kind":"integer","required":true},
        {"id":"approve","label":"批准","kind":"boolean","required":true},
        {"id":"tier","label":"套餐","kind":"select","options":["标准","加急"]}
    ]))?;
    validate_fields(&mut fields)?;
    let check = |fields_value| {
        serde_json::from_value::<FormAnswer>(json!({"fields":fields_value}))?.validate(&fields)
    };
    let valid = check(json!({"name":" 李雷 ", "count":0, "approve":false}))?;
    assert_eq!(
        serde_json::to_value(valid)?,
        json!({"fields":{"name":"李雷","count":0,"approve":false}})
    );
    for invalid in [
        json!({"name":"李雷","count":"0","approve":false}),
        json!({"name":"李雷","count":0,"approve":"false"}),
        json!({"name":"李雷","count":0}),
        json!({"name":"李雷","count":0,"approve":false,"tier":"未知"}),
        json!({"name":"李雷","count":0,"approve":false,"extra":5}),
    ] {
        assert!(check(invalid).is_err());
    }
    Ok(())
}
