use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
    trigger: String,
    locale: String,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Settings {
    pub trigger: String,
    pub locale: String,
}

pub(super) fn load(path: &Path) -> Result<Settings> {
    let raw = super::plugin_file(&path.join("voice-wake.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&raw)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "voice-wake",
        "不支持的语音唤醒清单"
    );
    let trigger = manifest.trigger.trim();
    ensure!(
        (2..=32).contains(&trigger.chars().count())
            && trigger.chars().filter(|ch| ch.is_alphanumeric()).count() >= 2
            && trigger.chars().all(|ch| ch.is_alphanumeric() || ch == ' '),
        "唤醒词须为 2–32 个文字、数字或空格"
    );
    let locale = manifest.locale.trim();
    ensure!(
        (2..=35).contains(&locale.len())
            && locale.split('-').all(|part| {
                (1..=8).contains(&part.len())
                    && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }),
        "唤醒语言须使用 zh-CN 或 en-US 等语言标签"
    );
    Ok(Settings {
        trigger: trigger.into(),
        locale: locale.into(),
    })
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
impl Settings {
    fn after_trigger<'a>(&self, text: &'a str) -> Option<&'a str> {
        // ponytail: match a configured phrase at the start of an utterance. Use a
        // keyword detector if the plugin needs to wake from the middle of speech.
        let separators = |ch: char| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    ',' | '.'
                        | '!'
                        | '?'
                        | ':'
                        | ';'
                        | '，'
                        | '。'
                        | '！'
                        | '？'
                        | '：'
                        | '；'
                        | '、'
                        | '…'
                )
        };
        let mut rest = text.trim_start();
        for expected in self.trigger.chars().filter(|ch| !ch.is_whitespace()) {
            rest = rest.trim_start_matches(separators);
            let actual = rest.chars().next()?;
            if !actual.to_lowercase().eq(expected.to_lowercase()) {
                return None;
            }
            rest = &rest[actual.len_utf8()..];
        }
        // Word-delimited languages need a word boundary. Chinese speech may have
        // no space between the trigger and the command.
        let language = self.locale.split('-').next().unwrap_or_default();
        let unspaced = language.eq_ignore_ascii_case("zh") || language.eq_ignore_ascii_case("ja");
        if !unspaced && rest.starts_with(char::is_alphanumeric) {
            return None;
        }
        Some(rest.trim_start_matches(separators).trim_end())
    }
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
#[derive(Default)]
pub(crate) struct Gate {
    pub follow_up: bool,
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
impl Gate {
    pub(crate) fn accept(&mut self, settings: &Settings, heard: Option<String>) -> Option<String> {
        let follow_up = std::mem::take(&mut self.follow_up);
        let heard = heard?;
        match settings.after_trigger(&heard) {
            Some("") => {
                self.follow_up = true;
                None
            }
            Some(command) => Some(command.into()),
            None if follow_up => Some(heard),
            None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wake_requires_a_prefix_and_rearms_after_an_empty_follow_up() -> Result<()> {
        let root = tempfile::tempdir()?;
        let plugin = root.path().join("voice-wake");
        std::fs::create_dir(&plugin)?;
        std::fs::write(
            plugin.join("voice-wake.toml"),
            include_str!("../../../../plugins/voice-wake/voice-wake.toml"),
        )?;
        let settings = load(&plugin)?;
        let installed = crate::plugins::load(root.path());
        assert!(installed.errors.is_empty() && installed.workflows.is_empty());
        assert_eq!(
            installed.voice_wake.is_some(),
            cfg!(all(target_os = "macos", feature = "desktop"))
        );
        let mut gate = Gate::default();
        assert_eq!(
            gate.accept(&settings, Some("有人说你好墨控。".into())),
            None
        );
        assert_eq!(
            gate.accept(&settings, Some("你好，墨控，核对报价。".into()))
                .as_deref(),
            Some("核对报价。")
        );
        assert_eq!(gate.accept(&settings, Some("你好墨控。".into())), None);
        assert!(gate.follow_up);
        assert_eq!(gate.accept(&settings, None), None);
        assert!(!gate.follow_up);
        assert_eq!(gate.accept(&settings, Some("检查报价。".into())), None);
        gate.accept(&settings, Some("你好墨控。".into()));
        assert_eq!(
            gate.accept(&settings, Some("检查报价。".into())).as_deref(),
            Some("检查报价。")
        );
        let english = Settings {
            trigger: "Hey Mocon".into(),
            locale: "en-US".into(),
        };
        assert_eq!(
            english.after_trigger("Hey, MOCON, check it."),
            Some("check it.")
        );
        assert_eq!(english.after_trigger("Hey Moconauts"), None);
        Ok(())
    }
}
