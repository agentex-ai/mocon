use super::{
    Kind, budget, compare, parse_report, release, sha256, stamp_report_for, validate_candidate_id,
};
use crate::{
    edge, plugins, run,
    store::{History, atomic_write},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{ErrorKind, Read},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    candidate_id: String,
    #[serde(default = "two_rounds")]
    rounds: usize,
    #[serde(default = "two_rounds")]
    required_consecutive_runs: usize,
    lanes: BTreeMap<Kind, Lane>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lane {
    dataset: PathBuf,
    baseline: PathBuf,
    budget: Option<PathBuf>,
    plugins: Option<PathBuf>,
    package: Option<PathBuf>,
    models: Option<PathBuf>,
    model: Option<String>,
    #[serde(default = "full_pass")]
    minimum_pass_percent: f64,
}

#[derive(Deserialize, Serialize)]
struct Snapshot {
    manifest_sha256: String,
    files: BTreeMap<PathBuf, String>,
    lanes: BTreeMap<Kind, FrozenLane>,
}

#[derive(Deserialize, Serialize)]
struct FrozenLane {
    dataset_sha256: String,
    plugins: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    package: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dataset_snapshot_sha256: Option<String>,
}

fn two_rounds() -> usize {
    2
}
fn full_pass() -> f64 {
    100.0
}

fn lane_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Intent => "intent",
        Kind::Document => "document",
        Kind::Quote => "quote",
        Kind::Skill => "skill",
    }
}

fn job_dir(kind: Kind, round: usize) -> PathBuf {
    PathBuf::from(format!("round-{round:03}")).join(lane_name(kind))
}

fn copy_file(from: &Path, to: &Path) -> Result<()> {
    ensure!(
        fs::metadata(from)?.is_file(),
        "评测输入须为文件：{}",
        from.display()
    );
    fs::create_dir_all(to.parent().context("缺少归档文件目录")?)?;
    let mut output = fs::File::create(to)?;
    std::io::copy(&mut fs::File::open(from)?, &mut output)?;
    output.sync_all()?;
    Ok(())
}

fn input_fingerprints(root: &Path) -> Result<BTreeMap<PathBuf, String>> {
    let mut pending = vec![root.to_owned()];
    let mut files = BTreeMap::new();
    let mut buffer = [0u8; 64 * 1024];
    while let Some(dir) = pending.pop() {
        for entry in dir.read_dir()? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else {
                ensure!(kind.is_file(), "批次输入须为普通文件：{}", path.display());
                let relative = path.strip_prefix(root)?;
                if relative == Path::new("snapshot.json") {
                    continue;
                }
                let mut hash = Sha256::new();
                let mut input = fs::File::open(&path)?;
                loop {
                    let count = input.read(&mut buffer)?;
                    if count == 0 {
                        break;
                    }
                    hash.update(&buffer[..count]);
                }
                files.insert(relative.to_owned(), format!("{:x}", hash.finalize()));
            }
        }
    }
    Ok(files)
}

fn freeze_dataset(kind: Kind, from: &Path, to: &Path) -> Result<String> {
    let source = from.canonicalize()?;
    let bytes = fs::read(&source)?;
    if kind == Kind::Intent {
        atomic_write(&to.join("dataset.json"), &bytes)?;
        return Ok(sha256(&bytes));
    }
    let source_root = source.parent().context("缺少样本目录")?;
    let mut suite: Value = serde_json::from_slice(&bytes).context("评测数据集格式无效")?;
    let cases = suite["cases"]
        .as_array_mut()
        .filter(|cases| !cases.is_empty())
        .context("评测需要样本")?;
    let mut copied = BTreeMap::<PathBuf, PathBuf>::new();
    for case in cases {
        if kind == Kind::Skill && case.get("attachments").is_none() {
            continue;
        }
        let attachments = case["attachments"]
            .as_array_mut()
            .context("样本缺少附件清单")?;
        for entry in attachments {
            let relative = Path::new(entry.as_str().context("无效的样本附件路径")?);
            ensure!(
                !matches!(kind, Kind::Quote | Kind::Skill) || relative.is_relative(),
                "报价和技能附件须使用样本目录内的相对路径"
            );
            let path = source_root.join(relative).canonicalize()?;
            ensure!(
                path.starts_with(source_root),
                "评测附件须位于数据集目录内：{}",
                path.display()
            );
            let frozen_path = if let Some(known) = copied.get(&path) {
                known.clone()
            } else {
                let path_in_snapshot = PathBuf::from("attachments")
                    .join(copied.len().to_string())
                    .join(path.file_name().context("样本附件缺少文件名")?);
                if kind == Kind::Skill {
                    ensure!(path.is_file(), "评测附件须为普通文件");
                    let mut bytes = Vec::new();
                    fs::File::open(&path)?
                        .take(run::MAX_LOCAL_TEXT as u64 + 1)
                        .read_to_end(&mut bytes)?;
                    ensure!(
                        bytes.len() <= run::MAX_LOCAL_TEXT,
                        "评测附件超过本地读取预算"
                    );
                    let target = to.join(&path_in_snapshot);
                    fs::create_dir_all(target.parent().expect("snapshot attachment directory"))?;
                    atomic_write(&target, &bytes)?;
                } else {
                    copy_file(&path, &to.join(&path_in_snapshot))?;
                }
                copied.insert(path, path_in_snapshot.clone());
                path_in_snapshot
            };
            *entry = json!(
                frozen_path
                    .iter()
                    .map(|part| part.to_str().context("附件文件名无效"))
                    .collect::<Result<Vec<_>>>()?
                    .join("/")
            );
        }
    }
    atomic_write(&to.join("dataset-original.json"), &bytes)?;
    atomic_write(&to.join("dataset.json"), &serde_json::to_vec(&suite)?)?;
    Ok(sha256(&bytes))
}

pub(crate) fn freeze_skill_input(from: &Path, to: &Path) -> Result<String> {
    freeze_dataset(Kind::Skill, from, to)
}

fn freeze_models(kind: Kind, from: &Path, to: &Path) -> Result<()> {
    copy_file(from, &to.join("models.toml"))?;
    if !matches!(kind, Kind::Quote | Kind::Skill) {
        return Ok(());
    }
    let plugins = from.with_file_name("plugins");
    let entries = match plugins.read_dir() {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() && model_gateway::ModelPlugin::load(&entry.path())?.is_some()
        {
            copy_file(
                &entry.path().join("model.toml"),
                &to.join("plugins")
                    .join(entry.file_name())
                    .join("model.toml"),
            )?;
        }
    }
    Ok(())
}

fn snapshot(
    manifest: &Manifest,
    definition: &str,
    source_root: &Path,
    output: &Path,
) -> Result<Snapshot> {
    let frozen = output.join("inputs");
    let manifest_sha256 = sha256(definition.as_bytes());
    if frozen.try_exists()? {
        let plan: Snapshot = serde_json::from_slice(&fs::read(frozen.join("snapshot.json"))?)?;
        ensure!(
            plan.manifest_sha256 == manifest_sha256,
            "归档目录属于另一批次，请使用不同目录"
        );
        ensure!(
            plan.lanes.keys().eq(manifest.lanes.keys()),
            "归档评测与批次清单不符"
        );
        ensure!(
            plan.files == input_fingerprints(&frozen)?,
            "批次冻结输入已变化"
        );
        return Ok(plan);
    }
    for entry in fs::read_dir(output)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        ensure!(
            !matches!(name.as_str(), "release.toml" | "release.json")
                && !name.strip_prefix("round-").is_some_and(|round| {
                    !round.is_empty() && round.bytes().all(|byte| byte.is_ascii_digit())
                }),
            "归档目录有未关联的验收文件或轮次，请选择新目录"
        );
    }
    let staging = tempfile::Builder::new()
        .prefix(".batch-inputs-")
        .tempdir_in(output)?;
    atomic_write(&staging.path().join("batch.toml"), definition.as_bytes())?;
    let mut lanes = BTreeMap::new();
    for (&kind, lane) in &manifest.lanes {
        let local = staging.path().join(lane_name(kind));
        fs::create_dir(&local)?;
        let source = source_root.join(&lane.dataset);
        let (dataset_sha256, dataset_snapshot_sha256) = if kind == Kind::Skill && source.is_dir() {
            let (digest, id) = run::skill_eval::freeze_saved_dataset(&source, &local)?;
            (digest, Some(id))
        } else {
            (freeze_dataset(kind, &source, &local)?, None)
        };
        let baseline =
            fs::read_to_string(source_root.join(&lane.baseline)).context("无法读取基线报告")?;
        let parsed = parse_report(&baseline)?;
        ensure!(
            parsed.kind == kind && parsed.body["dataset_sha256"] == dataset_sha256,
            "评测 {kind:?} 的基线不对应本次样本清单"
        );
        parsed.cases()?;
        atomic_write(&local.join("baseline.log"), baseline.as_bytes())?;
        if let Some(file) = &lane.budget {
            copy_file(&source_root.join(file), &local.join("budget.toml"))?;
            budget::Budget::load(&local.join("budget.toml"))?;
        }
        if let Some(path) = &lane.models {
            freeze_models(kind, &source_root.join(path), &local.join("models"))?;
        }
        let plugins = lane
            .plugins
            .as_ref()
            .map(|path| source_root.join(path).canonicalize())
            .transpose()?;
        if let Some(path) = &plugins {
            ensure!(path.is_dir(), "评测插件须为目录：{}", path.display());
        }
        let package = lane
            .package
            .as_ref()
            .map(|source| -> Result<PathBuf> {
                let preview = plugins::market::inspect_skill(&source_root.join(source))?;
                ensure!(
                    parsed.loaded_skill()?.0 == preview.id,
                    "基线报告对应另一份技能"
                );
                let frozen_skill = local.join("skill");
                fs::create_dir_all(frozen_skill.join("plugins"))?;
                preview.apply(&frozen_skill, false)?;
                Ok(PathBuf::from("skill/plugins")
                    .join(preview.id)
                    .join("SKILL.md"))
            })
            .transpose()?;
        lanes.insert(
            kind,
            FrozenLane {
                dataset_sha256,
                plugins,
                package,
                dataset_snapshot_sha256,
            },
        );
    }
    let plan = Snapshot {
        manifest_sha256,
        files: input_fingerprints(staging.path())?,
        lanes,
    };
    atomic_write(
        &staging.path().join("snapshot.json"),
        &serde_json::to_vec(&plan)?,
    )?;
    fs::rename(staging.path(), &frozen).context("无法发布批次冻结输入")?;
    Ok(plan)
}

async fn run_job(
    kind: Kind,
    lane: &Lane,
    frozen: &FrozenLane,
    inputs: &Path,
    job: &Path,
    candidate: &str,
) -> Result<bool> {
    fs::create_dir_all(job)?;
    let raw = job.join("evaluation.log");
    let error = job.join("evaluation-error.log");
    let has_report = raw.try_exists()?;
    let has_error = error.try_exists()?;
    ensure!(
        !has_report || !has_error,
        "评测目录包含两种终态：{}",
        job.display()
    );
    let evaluated = !has_report && !has_error;
    if evaluated {
        let dataset = inputs.join("dataset.json");
        let models = inputs.join("models/models.toml");
        let evaluated = match kind {
            Kind::Intent => {
                plugins::intent::eval::report(
                    &dataset,
                    frozen.plugins.as_deref().context("缺少意图插件目录")?,
                )
                .await
            }
            Kind::Document => {
                edge::document_eval::report(
                    &dataset,
                    &models,
                    lane.model.as_deref().context("缺少文档评测模型")?,
                    frozen.plugins.as_deref(),
                )
                .await
            }
            Kind::Quote => {
                run::quote_eval::report(
                    &dataset,
                    &models,
                    lane.model.as_deref().context("缺少报价评测模型")?,
                )
                .await
            }
            Kind::Skill => {
                let root = inputs.join("skill").canonicalize()?;
                let package = inputs
                    .join(frozen.package.as_ref().context("缺少已冻结的技能包")?)
                    .canonicalize()?;
                ensure!(package.starts_with(root), "技能包须来自冻结的批次目录");
                run::skill_eval::report(
                    &package,
                    &dataset,
                    &models,
                    lane.model.as_deref().context("缺少技能评测模型")?,
                    Some(candidate),
                )
                .await
            }
        };
        match evaluated {
            Ok(mut report) => {
                // Only attachment paths are relocated in the snapshot. Use the original manifest identity.
                report["dataset_sha256"] = json!(frozen.dataset_sha256);
                if let Some(id) = &frozen.dataset_snapshot_sha256 {
                    report["dataset_snapshot_sha256"] = json!(id);
                }
                if kind != Kind::Skill {
                    stamp_report_for(&mut report, candidate)?;
                }
                let marker = match kind {
                    Kind::Intent => "INTENT",
                    Kind::Document => "DOCUMENT",
                    Kind::Quote => "QUOTE",
                    Kind::Skill => "SKILL",
                };
                atomic_write(
                    &raw,
                    format!("MOCON_{marker}_EVAL_JSON={report}\n").as_bytes(),
                )?;
            }
            Err(failure) => atomic_write(&error, format!("评测失败：{failure:#}\n").as_bytes())?,
        }
    }

    let summary = if error.try_exists()? {
        "评测执行失败，详情见 evaluation-error.log\n".to_owned()
    } else {
        let compare_saved = || -> Result<Value> {
            let baseline = parse_report(&fs::read_to_string(inputs.join("baseline.log"))?)?;
            let candidate = parse_report(&fs::read_to_string(&raw)?)?;
            let gate = lane
                .budget
                .as_ref()
                .map(|_| budget::Budget::load(&inputs.join("budget.toml")))
                .transpose()?;
            compare(&baseline, &candidate, gate.as_ref())
        };
        match compare_saved() {
            Ok(result) => format!("MOCON_EVAL_COMPARISON_JSON={result}\n"),
            Err(failure) => format!("无法对照：{:?}\n", format!("{failure:#}")),
        }
    };
    atomic_write(&job.join("comparison.log"), summary.as_bytes())?;
    Ok(evaluated)
}

pub(crate) struct BatchProgress {
    pub(crate) lane: &'static str,
    pub(crate) round: usize,
    pub(crate) rounds: usize,
}

pub(crate) async fn run_batch(source: &str, source_root: &Path, output: &Path) -> Result<Value> {
    run_batch_observed(source, source_root, output, |progress| {
        eprintln!(
            "第 {}/{} 轮，评测 {}",
            progress.round, progress.rounds, progress.lane
        );
        true
    })
    .await
}

pub(crate) async fn run_batch_observed(
    source: &str,
    source_root: &Path,
    output: &Path,
    mut on_job: impl FnMut(BatchProgress) -> bool,
) -> Result<Value> {
    let manifest: Manifest = toml::from_str(source).context("批次清单格式无效")?;
    ensure!(manifest.version == 1, "不支持的批次清单版本");
    validate_candidate_id(&manifest.candidate_id)?;
    ensure!(
        manifest.rounds > 0 && manifest.required_consecutive_runs > 0 && !manifest.lanes.is_empty(),
        "批次需要正整数轮数、连续通过次数和评测项"
    );
    for (&kind, lane) in &manifest.lanes {
        ensure!(
            (0.0..=100.0).contains(&lane.minimum_pass_percent),
            "评测 {kind:?} 的通过率门槛须为 0–100"
        );
        match kind {
            Kind::Intent => ensure!(
                lane.plugins.is_some() && lane.models.is_none() && lane.model.is_none(),
                "意图评测只需要 plugins"
            ),
            Kind::Document | Kind::Quote | Kind::Skill => ensure!(
                lane.models.is_some()
                    && lane
                        .model
                        .as_ref()
                        .is_some_and(|alias| !alias.trim().is_empty()),
                "评测 {kind:?} 需要 models 与 model"
            ),
        }
        ensure!(
            kind != Kind::Quote || lane.plugins.is_none(),
            "报价评测读取模型配置旁的模型插件目录"
        );
        ensure!(
            (kind == Kind::Skill) == lane.package.is_some(),
            "package 用于指定技能评测的 SKILL.md 或 ZIP"
        );
        ensure!(
            kind != Kind::Skill || lane.plugins.is_none(),
            "技能评测通过 package 加载技能"
        );
    }
    fs::create_dir_all(output)?;
    let _lock = History::execution_lock(&output.join("batch-lock.sqlite3"))
        .context("此批次归档目录正在使用")?;
    let frozen = snapshot(&manifest, source, source_root, output)?;

    let lanes: BTreeMap<_, _> = manifest.lanes.iter().map(|(&kind, lane)| {
        let reports: Vec<_> = (1..=manifest.rounds).map(|round| job_dir(kind, round).join("comparison.log")).collect();
        (kind, json!({"reports":reports,"minimum_pass_percent":lane.minimum_pass_percent,"require_budget":lane.budget.is_some()}))
    }).collect();
    let release = toml::to_string(&json!({"version":1,"candidate_id":manifest.candidate_id,
        "required_consecutive_runs":manifest.required_consecutive_runs,"lanes":lanes}))?;
    atomic_write(&output.join("release.toml"), release.as_bytes())?;
    let mut evaluated = 0;
    let mut interrupted = false;
    'rounds: for round in 1..=manifest.rounds {
        for (&kind, lane) in &manifest.lanes {
            if !on_job(BatchProgress {
                lane: lane_name(kind),
                round,
                rounds: manifest.rounds,
            }) {
                // ponytail: stop between lanes so a running evaluator can clean up and save its evidence.
                interrupted = true;
                break 'rounds;
            }
            let inputs = output.join("inputs").join(lane_name(kind));
            let job = output.join(job_dir(kind, round));
            evaluated += usize::from(
                run_job(
                    kind,
                    lane,
                    &frozen.lanes[&kind],
                    &inputs,
                    &job,
                    &manifest.candidate_id,
                )
                .await?,
            );
        }
    }
    let readiness = release::evaluate(&release, output)?;
    atomic_write(
        &output.join("release.json"),
        &serde_json::to_vec_pretty(&readiness)?,
    )?;
    let mut summary = json!({"ready":readiness["ready"],"output":output,"evaluated_this_time":evaluated,"release":readiness});
    if interrupted {
        summary["interrupted"] = json!(true);
    }
    Ok(summary)
}

pub(crate) async fn batch_from_env() -> Result<()> {
    let manifest =
        PathBuf::from(env::var_os("MOCON_EVAL_BATCH").context("请指定 MOCON_EVAL_BATCH")?)
            .canonicalize()?;
    let output = PathBuf::from(
        env::var_os("MOCON_EVAL_BATCH_OUTPUT").context("请指定 MOCON_EVAL_BATCH_OUTPUT")?,
    );
    let source = fs::read_to_string(&manifest).context("无法读取批次清单")?;
    let report = run_batch(
        &source,
        manifest.parent().context("找不到批次清单目录")?,
        &output,
    )
    .await?;
    println!("MOCON_EVAL_BATCH_JSON={report}");
    ensure!(report["ready"] == true, "批次候选尚未通过发布验收");
    Ok(())
}

#[tokio::test]
async fn batch_resumes_from_frozen_inputs_and_terminal_jobs() -> Result<()> {
    let fixture = tempfile::tempdir()?;
    let root = fixture.path();
    let archive = root.join("archive");
    fs::create_dir(&archive)?;
    let source = r#"
version = 1
candidate_id = "test-candidate"

[lanes.document]
dataset = "cases.json"
baseline = "baseline.log"
models = "models.toml"
model = "doc"
"#;
    let dataset = br#"{"version":"test","cases":[{"id":"test","attachments":["doc.txt"]}]}"#;
    fs::write(root.join("cases.json"), dataset)?;
    fs::write(root.join("doc.txt"), "frozen")?;
    fs::write(root.join("models.toml"), "")?;
    let mut report = json!({"dataset_sha256":sha256(dataset), "cases":1, "passed":1,
        "results":[{"id":"test","passed":true,"attachment_sha256":[sha256(b"frozen")]}]});
    fs::write(
        root.join("baseline.log"),
        format!("MOCON_DOCUMENT_EVAL_JSON={report}\n"),
    )?;
    let unrelated = archive.join("Release.TOML");
    fs::write(&unrelated, "unrelated")?;
    assert!(
        run_batch(source, root, &archive)
            .await
            .unwrap_err()
            .to_string()
            .contains("未关联")
    );
    assert_eq!(fs::read_to_string(&unrelated)?, "unrelated");
    fs::remove_file(unrelated)?;
    let manifest: Manifest = toml::from_str(source)?;
    snapshot(&manifest, source, root, &archive)?;

    for name in ["cases.json", "doc.txt", "baseline.log", "models.toml"] {
        fs::write(root.join(name), "changed")?;
    }
    let first = archive.join(job_dir(Kind::Document, 1));
    let second = archive.join(job_dir(Kind::Document, 2));
    fs::create_dir_all(&first)?;
    fs::create_dir_all(&second)?;
    stamp_report_for(&mut report, &manifest.candidate_id)?;
    fs::write(
        first.join("evaluation.log"),
        format!("MOCON_DOCUMENT_EVAL_JSON={report}\n"),
    )?;
    fs::write(
        second.join("evaluation-error.log"),
        "upstream broke\nMOCON_EVAL_COMPARISON_JSON=bad\n",
    )?;

    let stopped = run_batch_observed(source, root, &archive, |progress| {
        assert_eq!(progress.lane, "document");
        assert_eq!(progress.rounds, 2);
        progress.round == 1
    })
    .await?;
    assert_eq!(stopped["interrupted"], true);
    assert_eq!(stopped["ready"], false);
    assert!(first.join("comparison.log").is_file());
    assert!(!second.join("comparison.log").exists());
    assert!(archive.join("release.json").is_file());

    let resumed = run_batch(source, root, &archive).await?;
    let assessments = &resumed["release"]["lanes"]["document"]["assessments"];
    assert_eq!(resumed["evaluated_this_time"], 0);
    assert_eq!(resumed["ready"], false);
    assert_eq!(assessments[0]["status"], "passed");
    assert_eq!(assessments[1]["status"], "missing_comparison");
    let copied = archive.join("inputs/document/attachments/0/doc.txt");
    assert_eq!(fs::read_to_string(&copied)?, "frozen");
    fs::write(copied, "tampered")?;
    assert!(
        run_batch(source, root, &archive)
            .await
            .unwrap_err()
            .to_string()
            .contains("冻结输入已变化")
    );
    Ok(())
}
