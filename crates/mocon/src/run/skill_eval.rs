use super::{
    Attachment, MAX_ARTIFACTS, MAX_ATTACHMENTS, MAX_LOCAL_TEXT, MAX_PROMPT, Run, RunStatus,
    quote_eval::drive_to_terminal,
};
use crate::{
    eval_compare::{
        freeze_skill_input, sha256, stamp_report_for, valid_digest, validate_candidate_id,
    },
    plugins::{self, market},
    store::atomic_write,
};
use anyhow::{Context, Result, ensure};
use model_gateway::{Config, Gateway};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    dataset_version: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    prompt: String,
    #[serde(default)]
    attachments: Vec<PathBuf>,
    expected: Expected,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    reply: Option<String>,
    #[serde(default)]
    artifacts: Vec<ExpectedArtifact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpectedArtifact {
    name: String,
    text: String,
}

struct Samples {
    suite: Suite,
    sha256: String,
    attachments: Vec<Vec<(Attachment, String)>>,
    snapshot: Option<String>,
}

#[derive(Serialize)]
pub(crate) struct SavedDataset {
    pub(crate) id: String,
    pub(crate) version: String,
    pub(crate) cases: usize,
    pub(crate) path: PathBuf,
}

impl SavedDataset {
    fn summary(id: String, path: PathBuf, suite: Option<&Suite>) -> Self {
        let version = suite.map_or_else(
            || "清单不可用".into(),
            |suite| {
                suite
                    .dataset_version
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            },
        );
        Self {
            id,
            version,
            cases: suite.map_or(0, |suite| suite.cases.len()),
            path,
        }
    }
}

fn dataset_root(data: &Path) -> Result<PathBuf> {
    Ok(std::path::absolute(data)?.join("eval-samples/skill"))
}

fn saved_id(path: &Path) -> Result<&str> {
    path.file_name()
        .and_then(|name| name.to_str())
        .filter(|id| valid_digest(id))
        .context("请选择已保存的技能样本版本目录")
}

fn manifest_file(dir: &Path, filename: &str) -> Result<PathBuf> {
    let path = dir.join(filename);
    ensure!(
        path.symlink_metadata()?.is_file(),
        "样本版本清单须为普通文件"
    );
    Ok(path)
}

fn read_frozen(dir: &Path) -> Result<Samples> {
    let mut samples = read_samples(&manifest_file(dir, "dataset.json")?)?;
    let original = sha256(&fs::read(manifest_file(dir, "dataset-original.json")?)?);
    // ponytail: fingerprint the exact inputs already read for evaluation, with no separate file index.
    let attachments: Vec<Vec<_>> = samples
        .attachments
        .iter()
        .map(|case| {
            case.iter()
                .map(|(file, digest)| (&file.name, digest))
                .collect()
        })
        .collect();
    samples.snapshot = Some(sha256(&serde_json::to_vec(&(
        &original,
        &samples.sha256,
        attachments,
    ))?));
    samples.sha256 = original;
    Ok(samples)
}

fn read_dataset(path: &Path) -> Result<Samples> {
    if !path.is_dir() {
        return read_samples(path);
    }
    let id = saved_id(path)?;
    let samples = read_frozen(path)?;
    ensure!(
        samples.snapshot.as_deref() == Some(id),
        "技能样本版本内容已变化"
    );
    Ok(samples)
}

pub(crate) fn import_dataset(data: &Path, source: &Path) -> Result<SavedDataset> {
    let root = dataset_root(data)?;
    fs::create_dir_all(&root)?;
    let staging = tempfile::Builder::new()
        .prefix(".samples-")
        .tempdir_in(&root)?;
    freeze_skill_input(source, staging.path())?;
    let samples = read_frozen(staging.path())?;
    let id = samples.snapshot.expect("frozen samples");
    let path = root.join(&id);
    if let Err(error) = fs::rename(staging.path(), &path) {
        if !path.is_dir() {
            return Err(error).context("无法保存技能样本版本");
        }
        read_dataset(&path)?;
    }
    Ok(SavedDataset::summary(id, path, Some(&samples.suite)))
}

pub(crate) fn saved_datasets(data: &Path) -> Result<Vec<SavedDataset>> {
    let entries = match dataset_root(data)?.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).context("无法读取本机样本版本"),
    };
    let mut saved = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir()
            && let Ok(id) = saved_id(&path)
        {
            let suite = manifest_file(&path, "dataset.json")
                .ok()
                .and_then(|manifest| {
                    serde_json::from_slice::<Suite>(&fs::read(manifest).ok()?).ok()
                });
            saved.push(SavedDataset::summary(id.into(), path, suite.as_ref()));
        }
    }
    saved.sort_by(|left, right| (&left.version, &left.id).cmp(&(&right.version, &right.id)));
    Ok(saved)
}

pub(crate) fn freeze_saved_dataset(source: &Path, target: &Path) -> Result<(String, String)> {
    let id = saved_id(source)?;
    let original = fs::read(manifest_file(source, "dataset-original.json")?)?;
    freeze_skill_input(&manifest_file(source, "dataset.json")?, target)?;
    atomic_write(&target.join("dataset-original.json"), &original)?;
    let samples = read_frozen(target)?;
    ensure!(
        samples.snapshot.as_deref() == Some(id),
        "技能样本版本内容已变化"
    );
    Ok((samples.sha256, id.into()))
}

fn read_attachment(directory: &Path, relative: &Path) -> Result<(Attachment, String)> {
    ensure!(
        relative.is_relative(),
        "技能评测附件须使用样本目录内的相对路径"
    );
    let path = directory.join(relative).canonicalize()?;
    ensure!(
        path.starts_with(directory) && path.is_file(),
        "技能评测附件必须是样本目录内的文件"
    );
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("附件文件名无效")?;
    let mut bytes = Vec::new();
    fs::File::open(&path)?
        .take(MAX_LOCAL_TEXT as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= MAX_LOCAL_TEXT, "评测附件超过本地读取预算");
    let fingerprint = sha256(&bytes);
    Ok((Attachment::from_bytes(name.into(), bytes)?, fingerprint))
}

fn same_text(expected: &str, actual: &str) -> bool {
    expected.trim().lines().eq(actual.trim().lines())
}

fn read_samples(dataset: &Path) -> Result<Samples> {
    let dataset = dataset.canonicalize()?;
    let manifest = fs::read(&dataset)?;
    let suite: Suite = serde_json::from_slice(&manifest).context("技能评测清单格式无效")?;
    ensure!(
        !suite.dataset_version.trim().is_empty() && !suite.cases.is_empty(),
        "评测需要版本和样本"
    );
    let dataset_directory = dataset.parent().context("缺少评测样本目录")?;
    let mut ids = BTreeSet::new();
    // Resolve all inputs before sending the first provider request.
    let attachments = suite
        .cases
        .iter()
        .map(|case| -> Result<_> {
            ensure!(
                !case.id.trim().is_empty() && ids.insert(case.id.as_str()),
                "样本编号缺失或重复"
            );
            ensure!(
                !case.prompt.trim().is_empty() && case.prompt.len() <= MAX_PROMPT,
                "样本 {} 的提问无效",
                case.id
            );
            ensure!(
                case.attachments.len() <= MAX_ATTACHMENTS,
                "样本 {} 的附件过多",
                case.id
            );
            ensure!(
                case.expected.reply.is_some() || !case.expected.artifacts.is_empty(),
                "样本 {} 缺少预期回复或文件",
                case.id
            );
            ensure!(
                case.expected.artifacts.len() <= MAX_ARTIFACTS,
                "样本 {} 的预期文件过多",
                case.id
            );
            let mut names = BTreeSet::new();
            for file in &case.expected.artifacts {
                super::artifact_name(Some(&file.name), None)
                    .with_context(|| format!("样本 {} 的预期文件名无效", case.id))?;
                super::validate_text_artifact(&file.text)
                    .with_context(|| format!("样本 {} 的预期文件正文无效", case.id))?;
                ensure!(
                    names.insert(file.name.as_str()),
                    "样本 {} 的预期文件名重复",
                    case.id
                );
            }
            case.attachments
                .iter()
                .map(|path| read_attachment(dataset_directory, path))
                .collect::<Result<Vec<_>>>()
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Samples {
        suite,
        sha256: sha256(&manifest),
        attachments,
        snapshot: None,
    })
}

pub(crate) async fn report(
    package: &Path,
    dataset: &Path,
    models: &Path,
    alias: &str,
    candidate_id: Option<&str>,
) -> Result<Value> {
    let preview = market::inspect_skill(package)?;
    let samples = read_dataset(dataset)?;

    let (config, errors) = Config::load_file(models)?;
    for error in errors {
        eprintln!("{error}");
    }
    let gateway = Gateway::new(config.without_usage())?;
    score(&preview, &samples, &gateway, alias, candidate_id, |_, _| {}).await
}

#[cfg(feature = "desktop")]
pub(crate) async fn compare_versions(
    baseline: &market::SkillPreview,
    candidate: &market::SkillPreview,
    dataset: &Path,
    gateway: &Gateway,
    alias: &str,
    progress: impl Fn(&'static str, usize, usize),
) -> Result<Value> {
    ensure!(baseline.id == candidate.id, "两版包须是同一技能");
    // ponytail: take one copy of the samples and attachments for both versions.
    let samples = read_dataset(dataset)?;
    let has_images = samples
        .attachments
        .iter()
        .flatten()
        .any(|(attachment, _)| attachment.image().is_some());
    ensure!(
        gateway.can_chat(alias, has_images),
        "所选模型无法处理这份清单中的样本和附件"
    );
    let before = score(baseline, &samples, gateway, alias, None, |done, total| {
        progress("旧版", done, total)
    })
    .await
    .context("无法评测旧版")?;
    let after = score(candidate, &samples, gateway, alias, None, |done, total| {
        progress("候选版", done, total)
    })
    .await
    .context("无法评测候选版")?;
    crate::eval_compare::compare_skill_runs(before, after, (&baseline.sha256, &candidate.sha256))
}

async fn score(
    preview: &market::SkillPreview,
    samples: &Samples,
    gateway: &Gateway,
    alias: &str,
    candidate_id: Option<&str>,
    progress: impl Fn(usize, usize),
) -> Result<Value> {
    let [target] = gateway
        .routes()
        .get(alias)
        .map(Vec::as_slice)
        .unwrap_or_default()
    else {
        anyhow::bail!("技能评测的模型路由需要唯一的上游");
    };
    ensure!(gateway.generation(alias).is_none(), "技能评测需要对话模型");
    let directory = tempfile::tempdir()?;
    let plugin_root = directory.path().join("plugins");
    fs::create_dir(&plugin_root)?;
    // ponytail: load the normal workflow from a private snapshot made from the inspected bytes.
    preview.apply(directory.path(), false)?;
    let loaded = plugins::load(&plugin_root);
    ensure!(
        loaded.errors.is_empty(),
        "技能评测加载失败：{}",
        loaded.errors.join("、")
    );
    let workflow =
        plugins::workflow_by_id(&loaded.workflows, &preview.id).context("未加载评测技能")?;
    let snapshot = market::inspect_skill(&plugin_root.join(&preview.id).join("SKILL.md"))?;
    ensure!(
        snapshot.sha256 == preview.sha256,
        "加载的技能快照与原始包不符"
    );
    let candidate_id = candidate_id.unwrap_or(&snapshot.sha256);
    validate_candidate_id(candidate_id)?;
    let mut report = json!({
        "dataset_version":samples.suite.dataset_version, "dataset_sha256":samples.sha256,
        "alias":alias, "provider":target.provider, "model":target.model,
        "loaded_skill":{"id":snapshot.id,"sha256":snapshot.sha256}
    });
    if let Some(snapshot) = &samples.snapshot {
        report["dataset_snapshot_sha256"] = json!(snapshot);
    }

    let total = samples.suite.cases.len();
    let mut results = Vec::with_capacity(total);
    progress(0, total);
    for (case, inputs) in samples.suite.cases.iter().zip(&samples.attachments) {
        let (attachments, fingerprints): (Vec<_>, Vec<_>) = inputs.iter().cloned().unzip();
        let run = Run {
            gateway: gateway.clone(),
            model: alias.into(),
            prompt: case.prompt.clone(),
            context: Default::default(),
            workflow: Some(workflow.clone()),
            attachments,
            history_path: None,
        };
        let checkpoint = run
            .checkpoint(false)
            .with_context(|| format!("评测样本 {}", case.id))?;
        let mut turn = run.pending_turn(None, &checkpoint);
        let start = Instant::now();
        drive_to_terminal(run, checkpoint, &mut turn, |_| Ok(())).await?;
        let elapsed_ms = start.elapsed().as_millis() as u64;
        let status = match &turn.status {
            RunStatus::Complete => "complete",
            RunStatus::Failed(_) => "failed",
            RunStatus::Stopped => "stopped",
            RunStatus::WaitingInput => "waiting_input",
            RunStatus::Queued | RunStatus::Running => "incomplete",
        };
        let mut failures = Vec::new();
        if let Some(expected) = &case.expected.reply
            && !same_text(expected, &turn.reply)
        {
            failures.push("reply");
        }
        if turn.artifacts.len() != case.expected.artifacts.len()
            || case.expected.artifacts.iter().any(|expected| {
                !turn.artifacts.iter().any(|actual| {
                    actual.name == expected.name
                        && actual.image.is_none()
                        && actual.video.is_none()
                        && actual.document.is_none()
                        && same_text(&expected.text, &actual.content)
                })
            })
        {
            failures.push("artifacts");
        }
        results.push(json!({
            "id":case.id,"attachment_sha256":fingerprints,"run_status":status,"elapsed_ms":elapsed_ms,
            "passed":status == "complete" && failures.is_empty(),"failed_checks":failures,
        }));
        progress(results.len(), total);
    }
    report["cases"] = json!(results.len());
    report["passed"] = json!(
        results
            .iter()
            .filter(|result| result["passed"] == true)
            .count()
    );
    report["results"] = json!(results);
    stamp_report_for(&mut report, candidate_id)?;
    Ok(report)
}

pub(crate) async fn evaluate_from_env() -> Result<()> {
    let path = |key| {
        env::var_os(key)
            .map(PathBuf::from)
            .with_context(|| format!("请指定 {key}"))
    };
    let package = path("MOCON_SKILL_EVAL_PACKAGE")?;
    let dataset = path("MOCON_SKILL_EVAL_DATASET")?;
    let models = path("MOCON_SKILL_EVAL_MODELS")?;
    let alias = env::var("MOCON_SKILL_EVAL_MODEL").context("请指定 MOCON_SKILL_EVAL_MODEL")?;
    let candidate = match env::var("MOCON_EVAL_CANDIDATE_ID") {
        Ok(candidate) => Some(candidate),
        Err(env::VarError::NotPresent) => None,
        Err(error) => return Err(error).context("发布候选标识需要 UTF-8"),
    };
    let result = report(&package, &dataset, &models, &alias, candidate.as_deref()).await?;
    println!("MOCON_SKILL_EVAL_JSON={result}");
    Ok(())
}

#[tokio::test]
async fn skill_eval_scores_loaded_instructions_and_records_the_package_used() -> Result<()> {
    use axum::{Json, Router, routing::post};

    let upstream = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let address = upstream.local_addr()?;
    let app = Router::new().route(
        "/v1/chat/completions",
        post(|Json(request): Json<Value>| async move {
            let messages = request["messages"].as_array().unwrap();
            let system = messages[0]["content"].as_str().unwrap();
            let call = |name: &str, id: &str, arguments: Value| {
                Json(json!({"choices":[{"message":{"tool_calls":[{
                "id":id,"function":{"name":name,"arguments":arguments.to_string()}
            }]},"finish_reason":"tool_calls"}]}))
            };
            let reply = |text: &str| {
                Json(json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]}))
            };
            let prompt = messages[1]["content"].as_str().unwrap();
            if prompt.contains("创建文件") {
                let last = messages.last().unwrap();
                if last["tool_call_id"] == "fixture" {
                    assert!(last["content"].as_str().unwrap().contains("温度 21 C"));
                    return call(
                        "draft_artifact",
                        "save",
                        json!({"name":"reading.md","content":"# 温度\n21 C"}),
                    );
                }
                if last["tool_call_id"] == "save" {
                    return reply("已记录");
                }
                return call("read_attachment", "fixture", json!({"index":1}));
            }
            let old = system.contains("Return BASELINE");
            assert!(old || system.contains("Return CANDIDATE"));
            reply(if old { "BASELINE" } else { "CANDIDATE" })
        }),
    );
    let server = tokio::spawn(async move { axum::serve(upstream, app).await });
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    let models = root.join("models.toml");
    fs::write(
        &models,
        format!(
            "[providers.test]\nbase_url='http://{address}/v1'\n[routes]\nlocal=[{{provider='test',model='unit',tools=true}}]\n"
        ),
    )?;
    fs::write(root.join("reading.txt"), "温度 21 C")?;
    let dataset = root.join("dataset.json");
    fs::write(
        &dataset,
        serde_json::to_vec(&json!({"dataset_version":"1","cases":[
            {"id":"reply","prompt":"回复版本","expected":{"reply":"BASELINE"}},
            {"id":"artifact","prompt":"读附件并创建文件","attachments":["reading.txt"],"expected":{"artifacts":[{"name":"reading.md","text":"# 温度\n21 C"}]}}
        ]}))?,
    )?;

    let mut reports = Vec::new();
    let mut fingerprints = Vec::new();
    for (label, instructions, count) in [
        ("baseline", "Return BASELINE", 2),
        ("candidate", "Return CANDIDATE", 1),
    ] {
        let folder = root.join(label);
        fs::create_dir(&folder)?;
        let package = folder.join("SKILL.md");
        fs::write(
            &package,
            format!("---\nname: readings\ndescription: Report a reading\n---\n{instructions}\n"),
        )?;
        let expected = market::inspect_skill(&package)?.sha256;
        let evaluated = report(&package, &dataset, &models, "local", Some("release-build")).await?;
        assert_eq!(evaluated["passed"], count);
        assert_eq!(
            evaluated["loaded_skill"],
            json!({"id":"readings","sha256":expected})
        );
        assert_eq!(evaluated["evaluation"]["candidate_id"], "release-build");
        assert_eq!(
            evaluated["results"][1]["attachment_sha256"],
            json!([sha256("温度 21 C".as_bytes())])
        );
        let path = root.join(format!("{label}.log"));
        fs::write(&path, format!("MOCON_SKILL_EVAL_JSON={evaluated}\n"))?;
        reports.push(path);
        fingerprints.push(expected);
    }
    let result = crate::eval_compare::compare_report_files(&reports[0], &reports[1], None)?;
    assert_eq!(result["regressions"][0]["case"]["id"], "reply");
    assert_eq!(result["case_counts"]["baseline_passed"], 2);
    #[cfg(feature = "desktop")]
    {
        let review = crate::eval_compare::compare_skill_report_files(
            &reports[0],
            &reports[1],
            None,
            (&fingerprints[0], &fingerprints[1]),
        )?;
        assert_eq!(review["skill_versions"]["source"], "loaded_skill");
        assert_eq!(
            review["skill_versions"]["candidate"]["version_sha256"],
            fingerprints[1]
        );
        assert!(
            crate::eval_compare::compare_skill_report_files(
                &reports[0],
                &reports[1],
                None,
                (&fingerprints[0], &fingerprints[0]),
            )
            .is_err()
        );
    }
    let frozen = import_dataset(root, &dataset)?;
    assert_eq!(import_dataset(root, &dataset)?.path, frozen.path);
    assert_eq!(saved_datasets(root)?.len(), 1);
    fs::write(root.join("reading.txt"), "温度 22 C")?;
    assert_ne!(import_dataset(root, &dataset)?.id, frozen.id);
    fs::write(&dataset, "原始清单已替换")?;
    let saved_report = report(
        &root.join("candidate/SKILL.md"),
        &frozen.path,
        &models,
        "local",
        None,
    )
    .await?;
    assert_eq!(
        saved_report["dataset_sha256"],
        result["evidence"]["dataset_sha256"]
    );
    assert_eq!(saved_report["dataset_snapshot_sha256"], frozen.id);
    assert_eq!(
        saved_report["results"][1]["attachment_sha256"],
        json!([sha256("温度 21 C".as_bytes())])
    );

    let batch = r#"
version = 1
candidate_id = "batch-build"
rounds = 1
required_consecutive_runs = 1
[lanes.skill]
package = "candidate/SKILL.md"
dataset = "dataset.json"
baseline = "baseline.log"
models = "models.toml"
model = "local"
"#
    .replace("dataset.json", &format!("eval-samples/skill/{}", frozen.id));
    let archive = root.join("archive");
    let evaluated = crate::eval_compare::run_batch(&batch, root, &archive).await?;
    assert_eq!(evaluated["evaluated_this_time"], 1);
    assert_eq!(evaluated["ready"], false);
    let raw = fs::read_to_string(archive.join("round-001/skill/evaluation.log"))?;
    let report: Value = serde_json::from_str(
        raw.trim()
            .strip_prefix("MOCON_SKILL_EVAL_JSON=")
            .context("缺少冻结技能的评测报告")?,
    )?;
    assert_eq!(report["loaded_skill"]["sha256"], fingerprints[1]);
    assert_eq!(report["evaluation"]["candidate_id"], "batch-build");
    assert_eq!(report["dataset_snapshot_sha256"], frozen.id);
    fs::write(
        frozen.path.join("attachments/0/reading.txt"),
        "保存的附件被修改",
    )?;
    assert!(read_dataset(&frozen.path).is_err());
    assert!(
        crate::eval_compare::run_batch(&batch, root, &root.join("corrupt-batch"))
            .await
            .is_err()
    );
    fs::write(root.join("candidate/SKILL.md"), "原始技能已被替换")?;
    let resumed = crate::eval_compare::run_batch(&batch, root, &archive).await?;
    assert_eq!(resumed["evaluated_this_time"], 0);
    assert!(
        fs::read_to_string(archive.join("inputs/skill/skill/plugins/readings/SKILL.md"))?
            .contains("Return CANDIDATE")
    );
    server.abort();
    Ok(())
}
