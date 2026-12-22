use super::{Host, loopback};
use crate::{plugins, run};
use anyhow::{Context, Result, ensure};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::StreamExt;
use model_gateway::{Config, Gateway};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    version: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    prompt: String,
    attachments: Vec<PathBuf>,
    expected: Vec<Fact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fact {
    attachment: usize,
    quote: String,
    line: Option<usize>,
    location: Option<Value>,
}

fn document_links(reply: &str) -> Vec<(String, String)> {
    let mut links = Vec::new();
    let mut current = None;
    for event in Parser::new(reply) {
        match event {
            Event::Start(Tag::Link { dest_url, .. })
                if dest_url.starts_with("mocon-attachment:") =>
            {
                current = Some((dest_url.into_string(), String::new()));
            }
            Event::Text(text) | Event::Code(text) => {
                if let Some((_, label)) = &mut current {
                    label.push_str(&text);
                }
            }
            Event::End(TagEnd::Link) => links.extend(current.take()),
            _ => {}
        }
    }
    links
}

fn matches_fact(fact: &Fact, label: &str, source: &Value) -> bool {
    source["attachment"] == fact.attachment
        && label.contains(&fact.quote)
        && source["text"]
            .as_str()
            .is_some_and(|text| text.contains(&fact.quote))
        && fact.line.is_none_or(|line| source["line"] == line)
        && fact
            .location
            .as_ref()
            .is_none_or(|location| &source["location"] == location)
}

fn attachment_path(root: &Path, path: &Path) -> Result<PathBuf> {
    let resolved = root.join(path).canonicalize()?;
    ensure!(
        resolved.starts_with(root) && resolved.is_file(),
        "样本附件须在数据集目录内：{}",
        path.display()
    );
    Ok(resolved)
}

async fn evaluate_case(
    phone: &reqwest::Client,
    base: &str,
    model: &str,
    case: Case,
) -> Result<Value> {
    let start = Instant::now();
    let mut attachments = Vec::new();
    let mut attachment_sha256 = Vec::new();
    for path in &case.attachments {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("无效的样本附件名")?;
        let document = plugins::Filens::format(path).is_some();
        let limit = if document {
            plugins::MAX_CONVERTER_PACKAGE
        } else {
            run::MAX_LOCAL_TEXT as u64
        };
        use std::io::Read;
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(limit + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= limit, "样本附件大小超过处理预算");
        attachment_sha256.push(crate::eval_compare::sha256(&bytes));
        if document {
            let response = phone
                .post(format!("{base}/uploads"))
                .query(&[("name", name)])
                .body(bytes)
                .send()
                .await?;
            let status = response.status();
            let upload: Value = serde_json::from_slice(&response.bytes().await?)?;
            ensure!(status == StatusCode::CREATED, "导入 {name} 失败：{upload}");
            attachments.push(json!({"upload_id": upload["upload_id"]}));
        } else {
            attachments.push(json!({"name": name, "text": String::from_utf8(bytes)?}));
        }
    }
    let prompt = format!(
        "{}\n请用 Markdown 链接引用原文，每个链接的显示文字包含你摘录的原文。",
        case.prompt.trim()
    );
    let accepted = loopback::mutate(
        phone.post(format!("{base}/runs")),
        &case.id,
        Some(&json!({
            "prompt": prompt, "model": model, "workflow": "research", "attachments": attachments
        })),
        StatusCode::ACCEPTED,
    )
    .await?;
    let id = accepted["id"].as_str().context("缺少评测运行标识")?;
    let route = format!("/runs/{id}");
    let mut updates =
        Box::pin(loopback::subscribe(phone.get(format!("{base}{route}/events"))).await?);
    let snapshot = tokio::time::timeout(Duration::from_secs(620), async {
        while let Some(snapshot) = updates.next().await {
            let snapshot = snapshot?;
            if snapshot["status"] != "running" {
                return Ok(snapshot);
            }
        }
        loopback::fetch(phone.get(format!("{base}{route}"))).await
    })
    .await??;

    let mut matched = BTreeSet::new();
    let mut broken = 0;
    let mut wrong = 0;
    let reply = snapshot["reply"].as_str().unwrap_or_default();
    for (reference, label) in document_links(reply) {
        let response = phone
            .get(format!("{base}{route}/source"))
            .query(&[("ref", &reference)])
            .send()
            .await?;
        if matches!(
            response.status(),
            StatusCode::BAD_REQUEST | StatusCode::NOT_FOUND
        ) {
            broken += 1;
            continue;
        }
        let source: Value = serde_json::from_slice(&response.error_for_status()?.bytes().await?)?;
        let mut correct = false;
        for (index, fact) in case.expected.iter().enumerate() {
            if matches_fact(fact, &label, &source) {
                correct = true;
                matched.insert(index);
            }
        }
        wrong += usize::from(!correct);
    }
    Ok(json!({
        "id": case.id, "run_status": snapshot["status"], "elapsed_ms": start.elapsed().as_millis(),
        "attachment_sha256": attachment_sha256,
        "expected": case.expected.len(), "matched": matched.len(),
        "missing": (0..case.expected.len()).filter(|index| !matched.contains(index)).map(|index| index + 1).collect::<Vec<_>>(),
        "broken_links": broken, "wrong_links": wrong,
        "passed": snapshot["status"] == "complete" && matched.len() == case.expected.len() && broken == 0 && wrong == 0
    }))
}

pub(crate) async fn evaluate() -> Result<()> {
    let path = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| format!("请指定 {key}"))
    };
    let dataset = path("MOCON_DOCUMENT_EVAL_DATASET")?;
    let models = path("MOCON_DOCUMENT_EVAL_MODELS")?;
    let model =
        env::var("MOCON_DOCUMENT_EVAL_MODEL").context("请指定 MOCON_DOCUMENT_EVAL_MODEL")?;
    let plugins = env::var_os("MOCON_DOCUMENT_EVAL_PLUGINS").map(PathBuf::from);
    let mut report = report(&dataset, &models, &model, plugins.as_deref()).await?;
    crate::eval_compare::stamp_report(&mut report)?;
    println!("MOCON_DOCUMENT_EVAL_JSON={report}");
    ensure!(report["passed"] == report["cases"], "文档阅读有样本未通过");
    Ok(())
}

pub(crate) async fn report(
    dataset: &Path,
    models: &Path,
    model: &str,
    plugins_path: Option<&Path>,
) -> Result<Value> {
    let dataset = dataset.canonicalize()?;
    let root = dataset.parent().context("找不到数据集目录")?;
    let manifest = fs::read(&dataset)?;
    let mut suite: Suite = serde_json::from_slice(&manifest)?;
    ensure!(
        !suite.version.trim().is_empty() && !suite.cases.is_empty(),
        "评测需要版本和样本"
    );
    let mut ids = BTreeSet::new();
    let mut uses_filens = false;
    for case in &mut suite.cases {
        ensure!(
            (1..=128).contains(&case.id.len())
                && case
                    .id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                && ids.insert(case.id.clone())
                && !case.prompt.trim().is_empty()
                && !case.expected.is_empty()
                && (1..=run::MAX_ATTACHMENTS).contains(&case.attachments.len()),
            "无效的样本：{}",
            case.id
        );
        for path in &mut case.attachments {
            *path = attachment_path(root, path)?;
            uses_filens |= plugins::Filens::format(path).is_some();
        }
        ensure!(
            case.expected
                .iter()
                .all(|fact| !fact.quote.trim().is_empty()
                    && (1..=case.attachments.len()).contains(&fact.attachment)
                    && match (fact.line, fact.location.as_ref()) {
                        (Some(line), None) => line > 0,
                        (None, Some(location)) => location.is_object(),
                        _ => false,
                    }),
            "标注须包含附件序号、原文和定位：{}",
            case.id
        );
    }
    let gateway = Gateway::new(Config::parse(&fs::read_to_string(models)?)?)?;
    let targets = gateway.routes().get(model).context("找不到评测模型别名")?;
    ensure!(
        targets.len() == 1 && targets[0].tools != Some(false),
        "评测模型别名须固定一个支持工具的上游"
    );

    // ponytail: run the installed research workflow in a temporary edge profile.
    // Use the actual filens/OCR plugins on this machine when evaluating documents.
    let temporary = tempfile::tempdir()?;
    let workflow = temporary.path().join("plugins/research");
    fs::create_dir_all(&workflow)?;
    fs::write(
        workflow.join("plugin.toml"),
        include_str!("../../../../examples/research/plugin.toml"),
    )?;
    let mut host = Host::open(temporary.path().to_owned())?;
    host.gateway = Some(gateway);
    if uses_filens {
        let installed = plugins::load(plugins_path.context("评测文档需要插件目录")?);
        ensure!(
            installed.errors.is_empty(),
            "插件加载失败：{}",
            installed.errors.join("\n")
        );
        host.filens = Some(installed.filens.context("评测文档需要 filens")?);
        host.ocr = installed.ocr;
    }
    let mut secret = [0_u8; 32];
    getrandom::fill(&mut secret)
        .map_err(|error| anyhow::anyhow!("无法生成评测服务密钥：{error}"))?;
    let token = URL_SAFE_NO_PAD.encode(secret);
    let mut auth = HeaderValue::from_str(&format!("Bearer {token}"))?;
    auth.set_sensitive(true);
    let phone = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .default_headers(HeaderMap::from_iter([(header::AUTHORIZATION, auth)]))
        .build()?;
    let (base, stop, server) = loopback::start_host(host, &token).await?;
    let case_count = suite.cases.len();
    let mut results = Vec::new();
    for case in suite.cases {
        let id = case.id.clone();
        match evaluate_case(&phone, &base, model, case).await {
            Ok(result) => results.push(result),
            Err(error) => {
                results.push(json!({"id": id, "error": format!("{error:#}"), "passed": false}));
                break;
            }
        }
    }
    stop.send(()).ok();
    tokio::time::timeout(Duration::from_secs(8), server).await???;
    let passed = results
        .iter()
        .filter(|result| result["passed"] == true)
        .count();
    Ok(
        json!({"version": suite.version, "dataset_sha256": crate::eval_compare::sha256(&manifest),
        "model":model, "cases":case_count, "passed":passed, "results":results}),
    )
}

#[test]
fn document_scoring_requires_the_linked_quote_and_exact_location() -> Result<()> {
    let reply = "`[伪造](mocon-attachment:1/1)` [**主板**编号](mocon-attachment:1/42)";
    let links = document_links(reply);
    assert_eq!(links, [("mocon-attachment:1/42".into(), "主板编号".into())]);
    let fact: Fact = serde_json::from_value(
        json!({"attachment":1, "quote":"主板编号", "location":{"kind":"page", "page":7}}),
    )?;
    let source = |attachment, page, text: &str| json!({"attachment":attachment, "location":{"kind":"page", "page":page}, "text":text});
    assert!(matches_fact(&fact, &links[0].1, &source(1, 7, "主板编号")));
    assert!(!matches_fact(&fact, &links[0].1, &source(1, 6, "主板编号")));
    assert!(!matches_fact(&fact, &links[0].1, &source(2, 7, "主板编号")));
    assert!(!matches_fact(&fact, "证据", &source(1, 7, "主板编号")));
    assert!(!matches_fact(&fact, &links[0].1, &source(1, 7, "另一条款")));
    Ok(())
}
