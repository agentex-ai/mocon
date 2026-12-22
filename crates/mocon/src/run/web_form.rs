use super::{ActivityKind, Artifact, Attachment, Checkpoint, Commit, Reporter, Run, ToolPreview};
use crate::plugins::WorkflowKind;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fmt::Write as _, path::Path};
use url::Url;

pub(super) const REPORT_NAME: &str = "网页表单字段.txt";
pub(super) const PREFILL_NAME: &str = "网页表单待填清单.txt";
pub(crate) const MAX_TEMPLATE_BYTES: usize = 32 * 1024;
pub(crate) const MAX_TEMPLATE_FIELDS: usize = 32;
const MISSING_FIELD: &str = "未找到字段";

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct FormTemplateSource {
    pub(crate) page: String,
    pub(crate) forms: BTreeMap<u64, Vec<InspectedField>>,
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct InspectedField {
    pub(crate) selector: String,
    pub(crate) label: String,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct FormCorrection {
    pub(crate) page: String,
    pub(crate) form: u64,
    pub(crate) missing: Vec<String>,
    pub(crate) candidates: Vec<InspectedField>,
}

struct PrefillPlan {
    text: String,
    matched: usize,
    correction: Option<FormCorrection>,
}

impl FormTemplateSource {
    pub(crate) fn from_page(page: &Value) -> Option<Self> {
        let address = literal_url(page["url"].as_str()?)?;
        let report = &page["forms"];
        if report["partial"] != false {
            return None;
        }
        let mut forms = BTreeMap::<u64, Vec<&Value>>::new();
        for field in report["fields"].as_array()? {
            if let Some(form) = field["form"].as_u64().filter(|form| *form > 0) {
                forms.entry(form).or_default().push(field);
            }
        }
        // ponytail: reuse the exact matcher for the browser's 40 fields.
        // Index selectors per form if the browser field cap grows.
        let forms: BTreeMap<_, _> = forms
            .into_iter()
            .filter_map(|(number, fields)| {
                let candidates: Vec<_> = fields
                    .iter()
                    .filter_map(|field| inspected_field(&fields, field))
                    .collect();
                (!candidates.is_empty()).then_some((number, candidates))
            })
            .collect();
        (!forms.is_empty()).then(|| Self {
            page: address.to_string(),
            forms,
        })
    }
}

fn inspected_field(fields: &[&Value], field: &Value) -> Option<InspectedField> {
    let selector = ["name", "id", "purpose"].into_iter().find_map(|by| {
        let key = field[by].as_str()?;
        (valid_selector(by, key) && match_field(fields, by, key).is_ok())
            .then(|| format!("{by}:{key}"))
    })?;
    let label = field_label(field)
        .chars()
        .filter(|ch| !ch.is_control())
        .take(160)
        .collect();
    Some(InspectedField { selector, label })
}

impl Run {
    pub(super) fn is_form_prefill(&self) -> bool {
        self.workflow
            .as_ref()
            .is_some_and(|workflow| workflow.kind == WorkflowKind::WebFormPrefill)
    }

    pub(super) fn form_renderer(&self) -> Result<&web_query::Renderer> {
        self.workflow
            .as_ref()
            .and_then(|workflow| workflow.web_renderer.as_deref())
            .context("请先配置公开网页渲染插件")
    }

    pub(super) fn prefill_request(&self) -> Result<(Url, Prefill)> {
        let [file] = self.attachments.as_slice() else {
            bail!("请添加一份 TOML 表单模板");
        };
        let (address, prefill) = Prefill::from_attachment(file)?;
        check_prefill_address(&address, &self.prompt)?;
        Ok((address, prefill))
    }

    pub(super) fn direct_form_address(&self, checkpoint: &Checkpoint) -> Option<Url> {
        if !self
            .workflow
            .as_ref()
            .is_some_and(|workflow| workflow.kind == WorkflowKind::WebFormInspection)
            || checkpoint.rounds != 0
            || checkpoint.pending.is_some()
            || checkpoint.consultation.is_some()
            || checkpoint.authorized_capture().is_some()
            || !self.attachments.is_empty()
        {
            return None;
        }
        direct_address(&self.prompt)
    }

    pub(super) async fn inspect_form(
        &self,
        address: Url,
        mut checkpoint: Checkpoint,
        artifact_count: usize,
        reporter: &Reporter<impl Fn()>,
    ) -> Result<()> {
        let page = self.form_renderer()?.form_fields(address.as_str()).await?;
        checkpoint.form_template = FormTemplateSource::from_page(&page);
        save_report(
            checkpoint,
            artifact_count,
            reporter,
            REPORT_NAME,
            "查看表单字段",
            report_text(&page)?,
            summary(&page["forms"]),
        )
        .await
    }

    pub(super) async fn prefill_form(
        &self,
        mut checkpoint: Checkpoint,
        artifact_count: usize,
        reporter: &Reporter<impl Fn()>,
    ) -> Result<()> {
        let (address, prefill) = self.prefill_request()?;
        let page = self.form_renderer()?.form_fields(address.as_str()).await?;
        let PrefillPlan {
            text,
            matched,
            correction,
        } = prefill.plan(&address, &page)?;
        checkpoint.form_correction = correction;
        let summary = format!("已匹配 {matched}/{} 项模板值。", prefill.values.len());
        save_report(
            checkpoint,
            artifact_count,
            reporter,
            PREFILL_NAME,
            "查看待填清单",
            text,
            summary,
        )
        .await
    }
}

async fn save_report(
    checkpoint: Checkpoint,
    artifact_count: usize,
    reporter: &Reporter<impl Fn()>,
    name: &str,
    title: &str,
    content: String,
    summary: String,
) -> Result<()> {
    let artifact = Artifact {
        name: name.into(),
        content,
        comparison: None,
        image: None,
        video: None,
        document: None,
        template: None,
    };
    reporter
        .commit(Commit {
            checkpoint,
            artifacts: vec![artifact],
            activities: vec![reporter.event(ActivityKind::Tool {
                title: title.into(),
                ok: true,
                preview: Some(ToolPreview::Artifact(artifact_count)),
            })],
            conclusion: Some(Ok(summary)),
            advance_reply: true,
        })
        .await?;
    Ok(())
}

pub(super) fn direct_address(prompt: &str) -> Option<Url> {
    // ponytail: recognize only complete inspection commands. Other wording keeps model assistance.
    let prompt = prompt.trim();
    let address = prompt
        .strip_prefix("检查表单：")
        .or_else(|| prompt.strip_prefix("检查 ")?.strip_suffix(" 的表单"))
        .unwrap_or(prompt)
        .trim();
    literal_url(address)
}

fn literal_url(address: &str) -> Option<Url> {
    if address.contains(|ch: char| ch.is_whitespace() || "<>「」“”`\"，。；！？".contains(ch))
        || !(address.starts_with("https://") || address.starts_with("http://"))
    {
        return None;
    }
    web_query::public_url(address).ok()
}

pub(crate) fn prefill_address(prompt: &str) -> Option<Url> {
    let prompt = prompt.trim();
    literal_url(prompt.strip_prefix("预填表单：").unwrap_or(prompt).trim())
}

fn check_prefill_address(address: &Url, prompt: &str) -> Result<()> {
    let requested = prefill_address(prompt).context("请输入一个公开表单网址")?;
    ensure!(requested == *address, "模板与本轮网页地址不一致");
    Ok(())
}

#[cfg(feature = "desktop")]
pub(crate) fn saved_template_address(file: &Attachment, prompt: &str) -> Result<Url> {
    editable_template(file, prompt).map(|(address, _)| address)
}

#[cfg(feature = "desktop")]
pub(crate) fn editable_template(file: &Attachment, prompt: &str) -> Result<(Url, Prefill)> {
    let (address, template) = Prefill::from_attachment(file)?;
    if !prompt.trim().is_empty() {
        check_prefill_address(&address, prompt)?;
    }
    Ok((address, template))
}

pub(super) fn summary(report: &Value) -> String {
    let coverage = if report["partial"] == true {
        "（列表有省略）"
    } else {
        ""
    };
    format!(
        "识别到 {} 个表单、{} 个可见字段{coverage}。",
        report["form_count"], report["field_count"]
    )
}

fn report_text(page: &Value) -> Result<String> {
    let report = &page["forms"];
    let fields = report["fields"]
        .as_array()
        .context("浏览器未返回字段列表")?;
    let mut text = format!(
        "{}\n{}\n{}\n",
        page["title"].as_str().unwrap_or_default(),
        page["url"].as_str().context("浏览器未返回页面地址")?,
        summary(report)
    );
    for field in fields {
        let label = field_label(field);
        let owner = field["form"]
            .as_u64()
            .map_or_else(|| "未归属表单".into(), |form| format!("表单 {form}"));
        let kind = field["type"].as_str().unwrap_or("未知");
        write!(text, "\n{}. {label} · {owner} · {kind}", field["number"])?;
        for (key, title) in [
            ("required", "必填"),
            ("disabled", "禁用"),
            ("readonly", "只读"),
        ] {
            if field[key] == true {
                write!(text, " · {title}")?;
            }
        }
        writeln!(text)?;
        for key in ["name", "id"] {
            if let Some(value) = field[key].as_str().filter(|value| !value.is_empty()) {
                writeln!(text, "   {key}: {value}")?;
            }
        }
        if let Some(purpose) = field["purpose"].as_str() {
            let source = match field["purpose_source"].as_str() {
                Some("autocomplete") => "网页属性",
                Some("type") => "控件类型",
                _ => "标签推断",
            };
            writeln!(text, "   用途 {purpose}（{source}）")?;
        }
        if let Some(options) = field["options"].as_array() {
            for option in options {
                let label = option["label"]
                    .as_str()
                    .filter(|label| !label.is_empty())
                    .unwrap_or("空标签");
                let disabled = if option["disabled"] == true {
                    "（禁用）"
                } else {
                    ""
                };
                writeln!(text, "   - {label}{disabled}")?;
            }
            if field["options_truncated"] == true {
                writeln!(text, "   部分选项有省略。")?;
            }
        }
    }
    Ok(text)
}

fn field_label(field: &Value) -> &str {
    ["label", "placeholder", "name", "id"]
        .into_iter()
        .filter_map(|key| field[key].as_str())
        .find(|value| !value.is_empty())
        .unwrap_or("未命名字段")
}

#[derive(Deserialize)]
#[cfg_attr(feature = "desktop", derive(Serialize))]
#[serde(deny_unknown_fields)]
pub(crate) struct Prefill {
    version: u8,
    page: String,
    pub(crate) form: u64,
    pub(crate) values: BTreeMap<String, String>,
}

impl Prefill {
    #[cfg(feature = "desktop")]
    pub(crate) fn attachment(
        name: String,
        page: String,
        form: u64,
        values: BTreeMap<String, String>,
    ) -> Result<Attachment> {
        let source = toml::to_string(&Self {
            version: 1,
            page,
            form,
            values,
        })
        .context("无法生成表单模板")?;
        Self::parse(&source)?;
        Attachment::from_bytes(name, source.into_bytes())
    }

    fn from_attachment(file: &Attachment) -> Result<(Url, Self)> {
        ensure!(
            Path::new(&file.name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"))
                && file.document_format().is_none(),
            "请添加一份 TOML 表单模板"
        );
        Self::parse(file.text().context("TOML 模板须为 UTF-8 文本")?)
    }

    fn parse(source: &str) -> Result<(Url, Self)> {
        ensure!(source.len() <= MAX_TEMPLATE_BYTES, "TOML 模板超过 32 KiB");
        // TOML diagnostics may quote private values. Keep errors suitable for run history.
        let plan: Self = toml::from_str(source).map_err(|_| {
            anyhow::anyhow!("TOML 模板格式无效，请核对 version、page、form 和 values")
        })?;
        ensure!(plan.version == 1, "表单模板版本须为 1");
        let address = literal_url(&plan.page).context("模板须指定一个公开表单网址")?;
        ensure!(plan.form > 0, "模板须指定检查清单里的表单编号");
        ensure!(
            (1..=MAX_TEMPLATE_FIELDS).contains(&plan.values.len()),
            "模板须包含 1–32 项值"
        );
        for (key, value) in &plan.values {
            ensure!(
                key.split_once(':')
                    .is_some_and(|(by, target)| valid_selector(by, target)),
                "模板字段键须为 name:、id: 或 purpose: 加上字段标识"
            );
            ensure!(
                !value.trim().is_empty()
                    && value.len() <= 512
                    && !value.chars().any(char::is_control),
                "模板值须为不超过 512 字节的单行文本"
            );
        }
        Ok((address, plan))
    }

    fn plan(&self, address: &Url, page: &Value) -> Result<PrefillPlan> {
        let rendered = page["url"].as_str().and_then(literal_url);
        ensure!(
            rendered.as_ref() == Some(address),
            "网页已跳转到其他地址，请核对模板"
        );
        let report = &page["forms"];
        ensure!(
            report["partial"] == false,
            "可见字段清单有省略，无法确认匹配唯一"
        );
        let fields: Vec<_> = report["fields"]
            .as_array()
            .context("浏览器未返回字段列表")?
            .iter()
            .filter(|field| field["form"] == self.form)
            .collect();
        ensure!(!fields.is_empty(), "网页上找不到模板指定的表单");
        let matches: Vec<_> = self
            .values
            .iter()
            .map(|(selector, value)| {
                let (by, key) = selector.split_once(':').expect("validated template key");
                (selector, value, match_field(&fields, by, key))
            })
            .collect();
        let mut text = format!("待填核对清单\n{address}\n表单 {}\n", self.form);
        let mut matched = 0;
        let mut missing = Vec::new();
        for (selector, value, target) in &matches {
            match target {
                // ponytail: at most 32 entries. Use a map of hit counts if templates grow.
                Ok(field)
                    if matches
                        .iter()
                        .filter(|(_, _, other)| other.as_ref().ok() == Some(field))
                        .take(2)
                        .count()
                        == 1 =>
                {
                    writeln!(text, "\n{} · {selector}\n{value}", field_label(field))?;
                    matched += 1;
                }
                Ok(_) => writeln!(text, "\n{selector} · 多项模板值指向同一字段")?,
                Err(reason) => {
                    if *reason == MISSING_FIELD {
                        missing.push((*selector).clone());
                    }
                    writeln!(text, "\n{selector} · {reason}")?;
                }
            }
        }
        let correction = if missing.is_empty() {
            None
        } else {
            let candidates: Vec<_> = fields
                .iter()
                .filter(|field| {
                    !matches
                        .iter()
                        .any(|(_, _, matched)| matched.as_ref().ok() == Some(*field))
                })
                .filter_map(|field| inspected_field(&fields, field))
                .collect();
            (!candidates.is_empty()).then(|| FormCorrection {
                page: address.to_string(),
                form: self.form,
                missing,
                candidates,
            })
        };
        Ok(PrefillPlan {
            text,
            matched,
            correction,
        })
    }
}

fn valid_selector(by: &str, target: &str) -> bool {
    matches!(by, "name" | "id" | "purpose")
        && !target.trim().is_empty()
        && target.len() <= 480
        && !target.chars().any(char::is_control)
}

fn match_field<'a>(fields: &[&'a Value], by: &str, key: &str) -> Result<&'a Value, &'static str> {
    let mut candidates = fields
        .iter()
        .copied()
        .filter(|field| field[by].as_str() == Some(key));
    let field = candidates.next().ok_or(MISSING_FIELD)?;
    if candidates.next().is_some() {
        return Err("匹配到多个字段");
    }
    if by == "purpose"
        && !matches!(
            field["purpose_source"].as_str(),
            Some("autocomplete" | "type")
        )
    {
        return Err("用途仅由标签推断，请改用字段名称或 ID");
    }
    if field["disabled"] == true
        || field["readonly"] == true
        || !matches!(
            field["type"].as_str(),
            Some("text" | "email" | "tel" | "url" | "search" | "textarea")
        )
        || field["purpose"].as_str().is_some_and(|purpose| {
            purpose.starts_with("cc-")
                || matches!(
                    purpose,
                    "current-password" | "new-password" | "one-time-code"
                )
        })
    {
        return Err("字段不可用于预填");
    }
    Ok(field)
}

#[test]
fn direct_inspection_only_matches_unambiguous_requests() {
    let address = "https://example.com/form";
    for prompt in [
        address.into(),
        format!("检查 {address} 的表单"),
        format!("检查表单：{address}"),
    ] {
        assert_eq!(direct_address(&prompt).unwrap().as_str(), address);
    }
    assert!(direct_address(&format!("检查 {address} 的表单并解释每个字段")).is_none());
    assert!(direct_address(&format!("{address}，解释每个字段")).is_none());
    assert!(direct_address("http://127.0.0.1/form").is_none());
}

#[test]
fn prefill_only_reveals_values_with_one_eligible_target_on_the_bound_page() -> Result<()> {
    use serde_json::json;

    let address = web_query::public_url("https://example.com/request")?;
    let source = r#"
        version = 1
        page = "https://example.com/request"
        form = 2
        [values]
        "name:company" = "示例公司"
        "name:duplicate" = "duplicate-value"
        "id:locked" = "locked-value"
        "purpose:email" = "inferred-value"
        "purpose:tel" = "phone-value"
        "id:phone" = "same-target-value"
        "id:otp" = "otp-value"
        "name:old_contact" = "old-contact-value"
    "#;
    let (bound, mut template) = Prefill::parse(source)?;
    assert_eq!(bound, address);
    let mut page = json!({
        "url": address.as_str(),
        "forms": {"partial":false,"fields":[
            {"form":1,"name":"company","type":"text"},
            {"form":2,"number":2,"name":"company","label":"公司","type":"text"},
            {"form":2,"number":3,"name":"duplicate","type":"text"},
            {"form":2,"number":4,"name":"duplicate","type":"text"},
            {"form":2,"number":5,"id":"locked","type":"text","readonly":true},
            {"form":2,"number":6,"purpose":"email","purpose_source":"label","type":"text"},
            {"form":2,"number":7,"id":"phone","purpose":"tel","purpose_source":"type","type":"tel"},
            {"form":2,"number":8,"id":"otp","purpose":"one-time-code","type":"text"},
            {"form":2,"number":9,"name":"new_contact","label":"联系人","type":"text","value":"private-value"},
            {"form":3,"number":10,"id":"other-form","type":"text"}
        ]}
    });
    let PrefillPlan {
        text,
        matched,
        correction,
    } = template.plan(&address, &page)?;
    assert_eq!(matched, 1);
    let correction = correction.context("缺少可修正的字段")?;
    assert_eq!(correction.missing, ["name:old_contact"]);
    assert_eq!(
        correction
            .candidates
            .iter()
            .map(|field| field.selector.as_str())
            .collect::<Vec<_>>(),
        ["name:new_contact"]
    );
    assert!(!serde_json::to_string(&correction)?.contains("-value"));
    assert!(text.contains("公司 · name:company\n示例公司"));
    assert!(text.contains("匹配到多个字段") && text.contains("指向同一字段"));
    assert!(!text.contains("-value"));
    let original_value = template.values.remove("name:old_contact").unwrap();
    template.values.insert("name:new_contact".into(), original_value);
    let corrected = template.plan(&address, &page)?;
    assert_eq!(corrected.matched, 2);
    assert!(corrected.correction.is_none());
    assert!(corrected.text.contains("联系人 · name:new_contact\nold-contact-value"));
    page["forms"]["partial"] = json!(true);
    assert!(template.plan(&address, &page).is_err());
    page["forms"]["partial"] = json!(false);
    page["url"] = json!("https://example.com/other");
    assert!(template.plan(&address, &page).is_err());
    let other = web_query::public_url("https://example.com/other")?;
    assert!(check_prefill_address(&bound, other.as_str()).is_err());
    Ok(())
}
