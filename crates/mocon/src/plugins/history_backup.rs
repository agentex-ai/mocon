use crate::store::History;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    thread::{self, JoinHandle},
    time::{Duration, Instant, SystemTime},
};

const RETRY: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(250);
const PREFIX: &str = "history-auto-";
const SUFFIX: &str = ".sqlite3";
const MANIFEST: &str = "history-backup.toml";
const MANIFEST_LIMIT: u64 = 4096;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    interval_hours: Option<u16>,
    keep: Option<usize>,
    directory: Option<PathBuf>,
}

#[derive(Clone, Eq, PartialEq)]
pub(crate) struct Policy {
    pub(crate) interval_hours: u16,
    pub(crate) keep: usize,
    pub(crate) directory: Option<PathBuf>,
}

pub(super) fn load(path: &Path) -> Result<Policy> {
    parse(&super::plugin_file(&path.join(MANIFEST), MANIFEST_LIMIT)?)
}

fn parse(bytes: &[u8]) -> Result<Policy> {
    let manifest: Manifest = toml::from_str(std::str::from_utf8(bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "history-backup",
        "不支持的自动历史备份清单"
    );
    let hours = manifest.interval_hours.unwrap_or(24);
    let keep = manifest.keep.unwrap_or(3);
    ensure!(hours > 0 && keep > 0, "备份间隔和保留份数须大于零");
    ensure!(
        manifest
            .directory
            .as_ref()
            .is_none_or(|path| path.is_absolute()),
        "自定义备份目录须为绝对路径"
    );
    Ok(Policy {
        interval_hours: hours,
        keep,
        directory: manifest.directory,
    })
}

#[cfg(feature = "desktop")]
pub(crate) struct SettingsEdit {
    package: PathBuf,
    source: Vec<u8>,
    pub(crate) original: Policy,
}

#[cfg(feature = "desktop")]
impl SettingsEdit {
    pub(crate) fn open(root: &Path, id: &str) -> Result<Self> {
        ensure!(super::valid_plugin_id(id), "无效的插件标识");
        let package = root.join(id);
        ensure!(
            super::context_pack::plain_directory(&package.symlink_metadata()?),
            "插件须使用普通目录"
        );
        let source = super::plugin_file(&package.join(MANIFEST), MANIFEST_LIMIT)?;
        let original = parse(&source)?;
        Ok(Self {
            package,
            source,
            original,
        })
    }

    pub(crate) fn save(&self, policy: &Policy) -> Result<()> {
        let mut document = std::str::from_utf8(&self.source)?.parse::<toml_edit::DocumentMut>()?;
        let mut set = |key: &str, mut value: toml_edit::Value| {
            if let Some(old) = document.get(key).and_then(toml_edit::Item::as_value) {
                *value.decor_mut() = old.decor().clone();
            }
            document[key] = toml_edit::Item::Value(value);
        };
        if policy.interval_hours != self.original.interval_hours {
            set("interval_hours", i64::from(policy.interval_hours).into());
        }
        if policy.keep != self.original.keep {
            set("keep", i64::try_from(policy.keep)?.into());
        }
        if policy.directory != self.original.directory {
            if let Some(path) = &policy.directory {
                set(
                    "directory",
                    path.to_str().context("备份目录须能用 UTF-8 表示")?.into(),
                );
            } else {
                document.remove("directory");
            }
        }
        let updated = document.to_string();
        ensure!(
            updated.len() as u64 <= MANIFEST_LIMIT,
            "插件文件超过大小上限"
        );
        parse(updated.as_bytes())?;
        let path = self.package.join(MANIFEST);
        // ponytail: the desktop holds the execution lock. Compare the original bytes
        // before writing so a newer edit made outside the app is preserved.
        ensure!(
            super::context_pack::plain_directory(&self.package.symlink_metadata()?)
                && super::plugin_file(&path, MANIFEST_LIMIT)? == self.source,
            "备份清单已修改，请重新打开设置"
        );
        if *policy == self.original {
            return Ok(());
        }
        crate::store::atomic_write(&path, updated.as_bytes())
    }
}

struct Backup {
    latest: Option<PathBuf>,
    next: Duration,
    cleanup_error: Option<anyhow::Error>,
}

fn same_snapshot(snapshot: &Path, previous: &Path) -> Result<bool> {
    if previous.with_extension("sqlite3-wal").try_exists()?
        || previous.with_extension("sqlite3-journal").try_exists()?
    {
        return Ok(false);
    }
    let mut snapshot = File::open(snapshot)?;
    let mut previous = File::open(previous)?;
    let mut remaining = snapshot.metadata()?.len();
    if previous.metadata()?.len() != remaining {
        return Ok(false);
    }
    let mut current_bytes = [0; 64 * 1024];
    let mut saved_bytes = [0; 64 * 1024];
    while remaining > 0 {
        let count = remaining.min(current_bytes.len() as u64) as usize;
        snapshot.read_exact(&mut current_bytes[..count])?;
        previous.read_exact(&mut saved_bytes[..count])?;
        if current_bytes[..count] != saved_bytes[..count] {
            return Ok(false);
        }
        remaining -= count as u64;
    }
    Ok(true)
}

impl Policy {
    fn interval(&self) -> Duration {
        Duration::from_secs(u64::from(self.interval_hours) * 3600)
    }

    fn directory(&self, profile: &Path) -> Result<PathBuf> {
        if let Some(base) = &self.directory {
            let profile = profile.canonicalize()?;
            // ponytail: isolate profiles in a shared destination by their resolved paths.
            // A moved profile starts a new rotation and can still restore earlier files.
            let key = Sha256::digest(profile.as_os_str().as_encoded_bytes());
            return Ok(base.join(format!("mocon-{key:x}")));
        }
        Ok(profile.join("backups").join("history"))
    }

    fn check(&self, profile: &Path, source: &Path, now: SystemTime) -> Result<Backup> {
        let interval = self.interval();
        let directory = self.directory(profile)?;
        fs::create_dir_all(&directory)
            .with_context(|| format!("无法创建备份目录 {}", directory.display()))?;
        let mut files = BTreeMap::new();
        for entry in directory.read_dir()? {
            let entry = entry?;
            if let Some(sequence) = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(PREFIX)?.strip_suffix(SUFFIX))
                .filter(|part| part.len() == 20 && part.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|number| number.parse::<u64>().ok())
                && entry.file_type()?.is_file()
            {
                files.insert(sequence, entry.path());
            }
        }
        let previous = files.last_key_value();
        if let Some((_, latest)) = previous {
            let modified = fs::metadata(latest)?.modified()?;
            if let Ok(age) = now.duration_since(modified)
                && age < interval
            {
                return Ok(Backup {
                    latest: Some(latest.clone()),
                    next: interval - age,
                    cleanup_error: None,
                });
            }
        }
        let Some(snapshot) = History::snapshot_nonempty(source, &directory)
            .with_context(|| format!("无法创建自动备份 {}", directory.display()))?
        else {
            return Ok(Backup {
                latest: previous.map(|(_, path)| path.clone()),
                next: RETRY,
                cleanup_error: None,
            });
        };
        // ponytail: compare verified SQLite copies at the scheduled interval.
        // If copying a large idle database becomes costly, track commits before taking a snapshot.
        // An unreadable previous copy must not prevent a new verified backup.
        if let Some((_, previous)) = previous
            && same_snapshot(snapshot.path(), previous).unwrap_or(false)
        {
            return Ok(Backup {
                latest: Some(previous.clone()),
                next: interval,
                cleanup_error: None,
            });
        }
        let sequence = previous
            .map_or(Some(1), |(sequence, _)| sequence.checked_add(1))
            .context("自动备份编号已用尽")?;
        let latest = directory.join(format!("{PREFIX}{sequence:020}{SUFFIX}"));
        snapshot.as_file().sync_all()?;
        snapshot
            .persist_noclobber(&latest)
            .with_context(|| format!("无法保存自动备份 {}", latest.display()))?;
        let remove = (files.len() + 1).saturating_sub(self.keep);
        let cleanup_error = files
            .into_values()
            .take(remove)
            .try_for_each(|path| {
                fs::remove_file(&path).with_context(|| format!("无法清理旧备份 {}", path.display()))
            })
            .err();
        Ok(Backup {
            latest: Some(latest),
            next: interval,
            cleanup_error,
        })
    }
}

pub(crate) struct State {
    policy: Option<Policy>,
    next: Instant,
    job: Option<(Policy, JoinHandle<Result<Backup>>)>,
    pub(crate) latest: Option<PathBuf>,
    pub(crate) error: Option<String>,
}

impl State {
    pub(crate) fn new(policy: Option<Policy>) -> Self {
        Self {
            policy,
            next: Instant::now(),
            job: None,
            latest: None,
            error: None,
        }
    }

    pub(crate) fn enabled(&self) -> bool {
        self.policy.is_some()
    }

    pub(crate) fn configure(&mut self, policy: Option<Policy>) {
        if self.policy != policy {
            self.policy = policy;
            self.next = Instant::now();
            self.latest = None;
            self.error = None;
        }
    }

    pub(crate) fn running(&self) -> bool {
        self.job.is_some()
    }

    pub(crate) fn poll(&mut self, source: &Path, can_start: bool) -> Option<Duration> {
        if self.job.as_ref().is_some_and(|(_, job)| job.is_finished()) {
            let (policy, job) = self.job.take().unwrap();
            let result = job
                .join()
                .unwrap_or_else(|_| Err(anyhow::anyhow!("自动备份进程意外结束")));
            if self.policy.as_ref() == Some(&policy) {
                match result {
                    Ok(backup) => {
                        self.latest = backup.latest;
                        self.next = Instant::now() + backup.next;
                        self.set_error(backup.cleanup_error);
                    }
                    Err(error) => self.retry(error),
                }
            }
        }
        if self.running() {
            return Some(POLL);
        }
        let policy = self.policy.as_ref().filter(|_| can_start)?;
        let remaining = self.next.saturating_duration_since(Instant::now());
        if !remaining.is_zero() {
            return Some(remaining);
        }
        let running_policy = policy.clone();
        let profile = source
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf();
        let source = source.to_path_buf();
        match thread::Builder::new()
            .name("history-backup".into())
            .spawn(move || running_policy.check(&profile, &source, SystemTime::now()))
        {
            Ok(job) => {
                self.job = Some((policy.clone(), job));
                Some(POLL)
            }
            Err(error) => {
                self.retry(error.into());
                Some(RETRY)
            }
        }
    }

    fn retry(&mut self, error: anyhow::Error) {
        self.set_error(Some(error));
        self.next = Instant::now() + RETRY;
    }

    fn set_error(&mut self, error: Option<anyhow::Error>) {
        let message = error.map(|error| format!("{error:#}"));
        if message != self.error
            && let Some(message) = &message
        {
            eprintln!("自动历史备份：{message}");
        }
        self.error = message;
    }
}

impl Drop for State {
    fn drop(&mut self) {
        // Finish publishing or dropping the temporary file before the host releases its execution lock.
        if let Some((_, job)) = self.job.take() {
            let _ = job.join();
        }
    }
}

#[test]
fn rotation_keeps_verified_history_until_a_new_copy_succeeds() -> Result<()> {
    use crate::run::Attachment;
    use serde_json::json;

    let directory = tempfile::tempdir()?;
    let profile = directory.path();
    let plugins = profile.join("plugins");
    let manifest = plugins.join("history-backup/history-backup.toml");
    fs::create_dir_all(manifest.parent().unwrap())?;
    fs::write(
        &manifest,
        "version = 1\nkind = 'history-backup'\ninterval_hours = 1\nkeep = 1\n",
    )?;
    let load_policy = || {
        super::load(&plugins)
            .history_backup
            .context("未启用测试插件")
    };
    let policy = load_policy()?;
    let source = History::path(profile)?;
    let mut live = History::open(&source)?;
    let turn = || {
        serde_json::from_value(json!({
            "prompt": "验证资料", "model": "local", "reply": "已完成", "status": "Complete",
            "attachments": ["note.txt"], "activities": [], "artifacts": []
        }))
    };
    let attachment = Attachment::from_bytes("note.txt".into(), b"Keep this evidence".to_vec())?;
    let (task, _) = live.begin(None, turn()?, std::slice::from_ref(&attachment))?;
    let first = policy
        .check(profile, &source, SystemTime::now())?
        .latest
        .unwrap();
    assert_eq!(
        load_policy()?
            .check(profile, &source, SystemTime::now())?
            .latest,
        Some(first.clone())
    );

    let manual = first.with_file_name("manual.sqlite3");
    History::backup(&source, &manual)?;
    let later = fs::metadata(&first)?.modified()? + policy.interval();
    drop(live);
    let mut live = History::open(&source)?;
    let unchanged = load_policy()?.check(profile, &source, later)?;
    assert_eq!(unchanged.latest.as_ref(), Some(&first));
    assert_eq!(unchanged.next, policy.interval());

    let invalid = profile.join("invalid.sqlite3");
    fs::write(&invalid, b"not a history database")?;
    assert!(policy.check(profile, &invalid, later).is_err());
    assert!(first.is_file());
    let blank = profile.join("empty.sqlite3");
    drop(History::open(&blank)?);
    assert_eq!(
        policy.check(profile, &blank, later)?.latest,
        Some(first.clone())
    );
    assert!(first.is_file());

    let (_, second_turn) = live.begin(Some(task), turn()?, &[attachment])?;
    let next = policy.check(profile, &source, later)?;
    assert!(next.cleanup_error.is_none());
    assert!(!first.exists());
    assert!(manual.is_file());
    let newest = next.latest.unwrap();
    let restored = History::open_read_only(&newest)?;
    assert_eq!(restored.turns(task)?.len(), 2);
    assert_eq!(
        restored.attachment_text(second_turn.id, 0)?.as_deref(),
        Some("Keep this evidence")
    );
    drop(restored);
    let original = fs::read(&newest)?;
    let mut damaged = original.clone();
    damaged[0] ^= 1;
    fs::write(&newest, damaged)?;
    let later = fs::metadata(&newest)?.modified()? + policy.interval();
    let replacement = load_policy()?
        .check(profile, &source, later)?
        .latest
        .unwrap();
    assert_ne!(replacement, newest);
    assert_eq!(fs::read(replacement)?, original);
    Ok(())
}
