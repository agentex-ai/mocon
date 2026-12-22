use anyhow::{Result, ensure};
use serde::Deserialize;
use std::path::Path;

#[cfg(all(target_os = "macos", feature = "desktop"))]
mod macos;
#[cfg(all(target_os = "macos", feature = "desktop"))]
pub(crate) use macos::{Contact, Outcome, Request, execute};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    kind: String,
}

pub(super) fn load(path: &Path) -> Result<()> {
    let bytes = super::plugin_file(&path.join("system-contacts.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "system-contacts",
        "不支持的系统联系人清单"
    );
    Ok(())
}

#[cfg(any(test, all(target_os = "macos", feature = "desktop")))]
mod input {
    use anyhow::{Result, ensure};

    #[derive(Clone, Default)]
    pub(crate) struct Draft {
        pub given: String,
        pub family: String,
        pub phone: String,
        pub email: String,
    }

    impl Draft {
        pub(super) fn validate(mut self) -> Result<Self> {
            for value in [
                &mut self.given,
                &mut self.family,
                &mut self.phone,
                &mut self.email,
            ] {
                *value = line(value)?.into();
            }
            ensure!(
                !self.given.is_empty() || !self.family.is_empty(),
                "请输入联系人的姓或名"
            );
            ensure!(
                self.phone.is_empty() || valid_phone(&self.phone),
                "请输入有效的电话号码"
            );
            ensure!(
                self.email.is_empty() || valid_email(&self.email),
                "请输入有效的电子邮箱"
            );
            Ok(self)
        }
    }

    #[derive(Clone, Copy)]
    pub(super) enum Query<'a> {
        Name(&'a str),
        Email(&'a str),
        Phone(&'a str),
    }

    impl<'a> Query<'a> {
        pub(super) fn parse(source: &'a str) -> Result<Self> {
            let value = line(source)?;
            ensure!(!value.is_empty(), "请输入姓名、邮箱或电话号码");
            if value.contains('@') {
                ensure!(valid_email(value), "请输入完整的电子邮箱");
                return Ok(Self::Email(value));
            }
            if phone_characters(value) {
                ensure!(valid_phone(value), "请输入完整的电话号码");
                return Ok(Self::Phone(value));
            }
            Ok(Self::Name(value))
        }
    }

    fn line(value: &str) -> Result<&str> {
        ensure!(
            !value.chars().any(char::is_control),
            "联系人字段须为单行文本"
        );
        let value = value.trim();
        ensure!(value.chars().count() <= 120, "联系人字段最多 120 个字符");
        Ok(value)
    }

    fn phone_characters(value: &str) -> bool {
        value
            .strip_prefix('+')
            .unwrap_or(value)
            .chars()
            .all(|ch| ch.is_ascii_digit() || " -()".contains(ch))
    }

    fn valid_phone(value: &str) -> bool {
        phone_characters(value)
            && (3..=15).contains(&value.bytes().filter(u8::is_ascii_digit).count())
    }

    fn valid_email(value: &str) -> bool {
        value.split_once('@').is_some_and(|(name, domain)| {
            !name.is_empty()
                && !domain.is_empty()
                && !domain.contains('@')
                && !value.chars().any(char::is_whitespace)
        })
    }

    #[test]
    fn contacts_are_opt_in_and_require_an_explicit_query_or_name() -> Result<()> {
        let root = tempfile::tempdir()?;
        assert!(!crate::plugins::load(root.path()).system_contacts);
        let path = root.path().join("system-contacts");
        std::fs::create_dir(&path)?;
        let manifest = path.join("system-contacts.toml");
        std::fs::write(
            &manifest,
            include_str!("../../../../plugins/system-contacts/system-contacts.toml"),
        )?;
        let installed = crate::plugins::load(root.path());
        assert!(installed.errors.is_empty());
        assert!(installed.workflows.is_empty());
        assert!(installed.system_contacts);
        std::fs::remove_file(manifest)?;
        assert!(!crate::plugins::load(root.path()).system_contacts);

        let mut draft = Draft {
            given: " 小林 ".into(),
            phone: "+86 (010) 12345678".into(),
            email: "example@company.example".into(),
            ..Draft::default()
        }
        .validate()?;
        assert_eq!(draft.given, "小林");
        assert!(matches!(Query::parse(&draft.email)?, Query::Email(value) if value == draft.email));
        assert!(matches!(Query::parse(&draft.phone)?, Query::Phone(value) if value == draft.phone));
        assert!(matches!(Query::parse(" 李 小林 ")?, Query::Name("李 小林")));
        assert!(Query::parse("  ").is_err() && Query::parse("someone@").is_err());
        draft.given.clear();
        assert!(draft.validate().is_err());
        Ok(())
    }
}

#[cfg(all(target_os = "macos", feature = "desktop"))]
pub(crate) use input::Draft;
