use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::Path;

const MANIFEST: &str = "reply-autoplay.toml";
const LIMIT: u64 = 4096;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Speed {
    #[default]
    System,
    Slow,
    Fast,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Settings {
    pub(crate) autoplay: bool,
    pub(crate) voice: Option<String>,
    pub(crate) speed: Speed,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            autoplay: true,
            voice: None,
            speed: Speed::System,
        }
    }
}

pub(super) fn load(package: &Path) -> Result<Settings> {
    parse(&super::plugin_file(&package.join(MANIFEST), LIMIT)?)
}

fn parse(bytes: &[u8]) -> Result<Settings> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Manifest {
        version: u8,
        kind: String,
        autoplay: Option<bool>,
        voice: Option<String>,
        #[serde(default)]
        speed: Speed,
    }

    let manifest: Manifest = toml::from_str(std::str::from_utf8(bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "reply-autoplay",
        "不支持的自动朗读回复清单"
    );
    ensure!(
        manifest.voice.as_ref().is_none_or(|voice| {
            !voice.is_empty()
                && voice.len() <= 1024
                && voice.trim() == voice
                && !voice.chars().any(char::is_control)
        }),
        "无效的系统语音标识"
    );
    Ok(Settings {
        autoplay: manifest.autoplay.unwrap_or(true),
        voice: manifest.voice,
        speed: manifest.speed,
    })
}

#[cfg(feature = "desktop")]
pub(crate) struct Edit {
    package: std::path::PathBuf,
    source: Vec<u8>,
    pub(crate) settings: Settings,
}

#[cfg(feature = "desktop")]
impl Edit {
    pub(crate) fn open(root: &Path, id: &str) -> Result<Self> {
        ensure!(super::valid_plugin_id(id), "无效的插件标识");
        let package = root.join(id);
        ensure!(
            super::context_pack::plain_directory(&package.symlink_metadata()?)
                && !super::plugin_disabled(&package)?,
            "请启用使用普通目录的自动朗读回复插件"
        );
        let source = super::plugin_file(&package.join(MANIFEST), LIMIT)?;
        let settings = parse(&source)?;
        Ok(Self {
            package,
            source,
            settings,
        })
    }

    pub(crate) fn save(&self, settings: &Settings) -> Result<()> {
        use toml_edit::{DocumentMut, Item, Value};

        let path = self.package.join(MANIFEST);
        // ponytail: the desktop holds the execution lock. Preserve newer edits made outside it.
        ensure!(
            super::context_pack::plain_directory(&self.package.symlink_metadata()?)
                && !super::plugin_disabled(&self.package)?
                && super::plugin_file(&path, LIMIT)? == self.source,
            "朗读设置已修改，请重新打开"
        );
        let mut document = std::str::from_utf8(&self.source)?.parse::<DocumentMut>()?;
        let mut set = |key: &str, mut value: Value| {
            if let Some(old) = document.get(key).and_then(Item::as_value) {
                *value.decor_mut() = old.decor().clone();
            }
            document[key] = Item::Value(value);
        };
        if settings.autoplay != self.settings.autoplay {
            set("autoplay", settings.autoplay.into());
        }
        if settings.speed != self.settings.speed {
            let speed = match settings.speed {
                Speed::System => "system",
                Speed::Slow => "slow",
                Speed::Fast => "fast",
            };
            set("speed", speed.into());
        }
        if settings.voice != self.settings.voice {
            if let Some(voice) = &settings.voice {
                set("voice", voice.as_str().into());
            } else {
                document.remove("voice");
            }
        }
        let updated = document.to_string();
        ensure!(updated.len() as u64 <= LIMIT, "朗读设置超过大小上限");
        parse(updated.as_bytes())?;
        crate::store::atomic_write(&path, updated.as_bytes())
    }
}

#[cfg(all(test, feature = "desktop"))]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn reply_autoplay_saves_settings_and_preserves_a_newer_external_edit() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let package = directory.path().join("reader");
        fs::create_dir(&package)?;
        let path = package.join(MANIFEST);
        let old = b"version = 1 # version\nkind = 'reply-autoplay'\n";
        fs::write(&path, old)?;
        let edit = Edit::open(directory.path(), "reader")?;
        assert_eq!(edit.settings, Settings::default());
        let candidate = Settings {
            autoplay: false,
            voice: Some("Huihui".into()),
            speed: Speed::Fast,
        };
        edit.save(&candidate)?;
        assert_eq!(load(&package)?, candidate);
        assert!(fs::read_to_string(&path)?.contains("# version"));
        assert!(edit.save(&Settings::default()).is_err());
        let reset = Edit::open(directory.path(), "reader")?;
        reset.save(&Settings::default())?;
        assert_eq!(load(&package)?, Settings::default());
        assert!(parse(b"version=1\nkind='reply-autoplay'\nvoice=\"bad\\nvoice\"").is_err());
        Ok(())
    }
}
