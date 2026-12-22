use crate::store::atomic_write;
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(crate) const MAX_ENTRIES: usize = 128;
pub(crate) const MAX_BYTES: usize = 512 * 1024;
const MAX_KEY_BYTES: usize = 256;
const MAX_VALUE_BYTES: usize = 64 * 1024;
const STATE_FILE: &str = "context-cache.json";
const STATE_LIMIT: usize = MAX_BYTES + MAX_ENTRIES * (MAX_KEY_BYTES + 128);

#[derive(Clone, Default, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    #[serde(default)]
    persistent: bool,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) struct Config {
    pub(crate) persistent: bool,
}

pub(super) fn load(path: &Path) -> Result<Config> {
    let bytes = super::plugin_file(&path.join("context-cache.toml"), 1024)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "context-cache",
        "不支持的上下文缓存插件清单"
    );
    Ok(Config {
        persistent: manifest.persistent,
    })
}

struct Entry {
    value: String,
    expires_at: Instant,
    expires_unix_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    version: u8,
    entries: BTreeMap<String, PersistedEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PersistedEntry {
    value: String,
    expires_unix_ms: u64,
}

#[derive(Serialize)]
struct SavedState<'a> {
    version: u8,
    entries: BTreeMap<&'a str, SavedEntry<'a>>,
}

#[derive(Serialize)]
struct SavedEntry<'a> {
    value: &'a str,
    expires_unix_ms: u64,
}

#[derive(Default)]
pub(crate) struct Cache {
    entries: BTreeMap<String, Entry>,
    bytes: usize,
    hits: u64,
    misses: u64,
    state_path: Option<PathBuf>,
}

#[derive(Serialize)]
pub(crate) struct Snapshot {
    pub(crate) entries: usize,
    pub(crate) bytes: usize,
    pub(crate) max_entries: usize,
    pub(crate) max_bytes: usize,
    pub(crate) hits: u64,
    pub(crate) misses: u64,
    pub(crate) persistent: bool,
}

impl Cache {
    pub(crate) fn open(root: &Path, persistent: bool) -> Self {
        let mut cache = Self {
            state_path: persistent.then(|| root.join(STATE_FILE)),
            ..Self::default()
        };
        if let Some(path) = cache.state_path.clone() {
            cache.load(&path);
        }
        cache
    }

    pub(crate) fn put(&mut self, key: String, value: String, ttl: Duration) -> Result<()> {
        validate_key(&key)?;
        ensure!(
            !value.is_empty() && value.len() <= MAX_VALUE_BYTES,
            "上下文缓存值须为 1–65536 字节"
        );
        ensure!(
            (1..=3600).contains(&ttl.as_secs()) && ttl.subsec_nanos() == 0,
            "上下文缓存 TTL 须为 1–3600 秒"
        );
        self.expire();
        if let Some(old) = self.entries.remove(&key) {
            self.bytes -= old.value.len();
        }
        // ponytail: evict the first key when the bounded cache is full. Add an
        // LRU queue only if explicit cache clients need recency-based eviction.
        while self.entries.len() >= MAX_ENTRIES || self.bytes + value.len() > MAX_BYTES {
            let Some(key) = self.entries.keys().next().cloned() else {
                break;
            };
            if let Some(old) = self.entries.remove(&key) {
                self.bytes -= old.value.len();
            }
        }
        self.bytes += value.len();
        let expires_unix_ms = now_unix_ms().saturating_add(ttl.as_millis() as u64);
        self.entries.insert(
            key,
            Entry {
                value,
                expires_at: Instant::now() + ttl,
                expires_unix_ms,
            },
        );
        self.persist();
        Ok(())
    }

    pub(crate) fn get(&mut self, key: &str) -> Option<String> {
        if validate_key(key).is_err() {
            self.misses = self.misses.saturating_add(1);
            return None;
        }
        self.expire();
        match self.entries.get(key) {
            Some(entry) => {
                self.hits = self.hits.saturating_add(1);
                Some(entry.value.clone())
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                None
            }
        }
    }

    pub(crate) fn remove(&mut self, key: &str) -> bool {
        self.expire();
        let Some(entry) = self.entries.remove(key) else {
            return false;
        };
        self.bytes -= entry.value.len();
        self.persist();
        true
    }

    pub(crate) fn snapshot(&mut self) -> Snapshot {
        self.expire();
        Snapshot {
            entries: self.entries.len(),
            bytes: self.bytes,
            max_entries: MAX_ENTRIES,
            max_bytes: MAX_BYTES,
            hits: self.hits,
            misses: self.misses,
            persistent: self.state_path.is_some(),
        }
    }

    fn expire(&mut self) {
        let now = Instant::now();
        let expired: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.expires_at <= now)
            .map(|(key, _)| key.clone())
            .collect();
        let changed = !expired.is_empty();
        for key in expired {
            if let Some(entry) = self.entries.remove(&key) {
                self.bytes -= entry.value.len();
            }
        }
        if changed {
            self.persist();
        }
    }

    fn load(&mut self, path: &Path) {
        if fs::metadata(path)
            .ok()
            .is_some_and(|metadata| metadata.len() > STATE_LIMIT as u64)
        {
            return;
        }
        let Ok(bytes) = fs::read(path) else {
            return;
        };
        if bytes.len() > STATE_LIMIT {
            return;
        }
        let Ok(state) = serde_json::from_slice::<State>(&bytes) else {
            return;
        };
        if state.version != 1 || state.entries.len() > MAX_ENTRIES {
            return;
        }
        let now = now_unix_ms();
        for (key, entry) in state.entries {
            if validate_key(&key).is_err()
                || entry.value.is_empty()
                || entry.value.len() > MAX_VALUE_BYTES
                || entry.expires_unix_ms <= now
                || self.bytes + entry.value.len() > MAX_BYTES
            {
                continue;
            }
            let remaining = Duration::from_millis(entry.expires_unix_ms - now);
            self.bytes += entry.value.len();
            self.entries.insert(
                key,
                Entry {
                    value: entry.value,
                    expires_at: Instant::now() + remaining,
                    expires_unix_ms: entry.expires_unix_ms,
                },
            );
        }
    }

    fn persist(&self) {
        let Some(path) = &self.state_path else {
            return;
        };
        let entries = self
            .entries
            .iter()
            .map(|(key, entry)| {
                (
                    key.as_str(),
                    SavedEntry {
                        value: &entry.value,
                        expires_unix_ms: entry.expires_unix_ms,
                    },
                )
            })
            .collect();
        let state = SavedState {
            version: 1,
            entries,
        };
        let result = serde_json::to_vec(&state)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| {
                ensure!(bytes.len() <= STATE_LIMIT, "上下文缓存状态超过大小上限");
                atomic_write(path, &bytes)
            });
        if let Err(error) = result {
            eprintln!("上下文缓存持久化失败：{error:#}");
        }
    }
}

fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as u64)
}

fn validate_key(key: &str) -> Result<()> {
    ensure!(
        !key.is_empty() && key.len() <= MAX_KEY_BYTES && !key.chars().any(char::is_control),
        "上下文缓存键须为 1–256 字节且不含控制字符"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_is_bounded_and_tracks_hits() -> Result<()> {
        let mut cache = Cache::default();
        cache.put("run".into(), "context".into(), Duration::from_secs(10))?;
        assert_eq!(cache.get("run").as_deref(), Some("context"));
        assert_eq!(cache.get("missing"), None);
        let snapshot = cache.snapshot();
        assert_eq!(snapshot.entries, 1);
        assert_eq!(snapshot.hits, 1);
        assert_eq!(snapshot.misses, 1);
        assert!(
            cache
                .put("bad".into(), String::new(), Duration::from_secs(1))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn persistent_cache_round_trips_live_entries() -> Result<()> {
        let root = tempfile::tempdir()?;
        let mut cache = Cache::open(root.path(), true);
        cache.put("run".into(), "context".into(), Duration::from_secs(60))?;
        let mut reopened = Cache::open(root.path(), true);
        assert_eq!(reopened.get("run").as_deref(), Some("context"));
        assert!(root.path().join(STATE_FILE).is_file());
        Ok(())
    }
}
