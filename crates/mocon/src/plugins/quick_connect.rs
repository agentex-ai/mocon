use super::{fs, market};
use anyhow::{Context, Result, ensure};
use keyring::Entry;
use model_gateway::{Config, Gateway, ModelPlugin};
use sha2::{Digest, Sha256};
use std::{io::ErrorKind, path::Path};

pub(crate) const PRESETS: [Preset; 2] = [
    Preset {
        id: "modelscope",
        key_page: "https://modelscope.cn/my/myaccesstoken",
        help: "魔搭推理需要绑定已实名的阿里云账号。使用魔搭的访问令牌。",
    },
    Preset {
        id: "bigmodel",
        key_page: "https://bigmodel.cn/usercenter/proj-mgmt/apikeys",
        help: "在智谱创建「模型标准 API」密钥。使用 GLM-4.7-Flash。",
    },
];

pub(crate) struct Preset {
    pub id: &'static str,
    pub key_page: &'static str,
    pub help: &'static str,
}

impl Preset {
    fn listing(&self) -> &'static market::Listing {
        market::CATEGORIES[0]
            .1
            .iter()
            .find(|listing| listing.id == self.id)
            .expect("bundled model preset")
    }

    pub fn title(&self) -> &'static str {
        self.listing().title
    }

    pub fn alias(&self) -> String {
        format!("{}/chat", self.id)
    }

    pub fn clipboard_key<'a>(&self, text: &'a str) -> Result<&'a str> {
        let key = text.trim();
        let token_part = |part: &str| {
            part.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        };
        // ponytail: recognize existing formats for the clipboard shortcut only.
        // A new format can still be pasted into the field and tested explicitly.
        let recognized = match self.id {
            "modelscope" => key
                .strip_prefix("ms-")
                .is_some_and(|part| part.len() >= 20 && token_part(part)),
            "bigmodel" => key.split_once('.').is_some_and(|(id, secret)| {
                id.len() == 32
                    && id.bytes().all(|byte| byte.is_ascii_hexdigit())
                    && secret.len() >= 16
                    && token_part(secret)
            }),
            _ => false,
        };
        ensure!(
            key.len() <= 1024 && recognized,
            "剪贴板里的内容无法识别为 {} 令牌。请重新复制，或粘贴到上面的输入框后测试。",
            self.title()
        );
        Ok(key)
    }

    fn plugin(&self) -> Result<ModelPlugin> {
        ModelPlugin::parse(self.id, self.listing().bundled())
    }

    pub fn trial_gateway(&self, key: &str) -> Result<Gateway> {
        let plugin = self.plugin()?;
        let mut config = Config::default().with_model_plugins(std::slice::from_ref(&plugin));
        ensure!(
            config.apply_model_plugin_bearer(&plugin, key)?,
            "无法为此平台设置令牌"
        );
        Gateway::new(config)
    }

    pub fn save(&self, root: &Path, installed: &[ModelPlugin], key: &str) -> Result<()> {
        let expected = self.plugin()?;
        let target = root.join("plugins").join(self.id);
        let install = match target.symlink_metadata() {
            Ok(info) => {
                ensure!(
                    info.is_dir() && ModelPlugin::load(&target)?.as_ref() == Some(&expected),
                    "已有同名自定义模型插件，请用高级配置管理它"
                );
                false
            }
            Err(err) if err.kind() == ErrorKind::NotFound => true,
            Err(err) => return Err(err).context("无法读取插件目录"),
        };

        let config = match fs::read_to_string(root.join("models.toml")) {
            Ok(source) => Config::parse(&source).context("请先修正高级模型配置")?,
            Err(err) if err.kind() == ErrorKind::NotFound => Config::default(),
            Err(err) => return Err(err).context("无法读取模型配置"),
        };
        let mut config = config
            .with_model_plugins(installed)
            .with_model_plugins(std::slice::from_ref(&expected));
        let provider = expected.provider_id();
        ensure!(
            config.apply_model_plugin_bearer(&expected, key)?,
            "高级配置已为这个平台设置了其他地址或协议"
        );
        let gateway = Gateway::new(config).context("请先修正高级模型配置")?;
        let probe = self.trial_gateway(key)?;
        let alias = self.alias();
        ensure!(
            gateway
                .routes()
                .get(&alias)
                .is_some_and(|targets| targets.len() == 1
                    && targets[0].provider == provider
                    && targets[0].model == probe.routes()[&alias][0].model
                    && targets[0].tools == Some(true)
                    && targets[0].generation().is_none()),
            "高级配置已有同名路由，请先修改它的别名"
        );

        let entry = entry(root, self.id).context("无法打开系统凭据库")?;
        let previous = password(&entry).context("无法读取已有令牌")?;
        entry
            .set_password(key)
            .context("无法保存令牌到系统凭据库")?;
        if install && let Err(error) = market::install_bundled(root, self.listing()) {
            let rollback = match previous {
                Some(previous) => entry.set_password(&previous),
                None => entry.delete_credential(),
            };
            rollback.with_context(|| format!("安装插件失败，且无法恢复原令牌：{error:#}"))?;
            return Err(error).context("无法安装模型插件");
        }
        Ok(())
    }
}

pub(super) fn with_saved_credentials(
    root: &Path,
    mut config: Config,
    installed: &[ModelPlugin],
) -> Config {
    for preset in &PRESETS {
        let Ok(expected) = preset.plugin() else {
            continue;
        };
        if !installed.iter().any(|plugin| plugin.id() == preset.id) {
            continue;
        }
        let credential = entry(root, preset.id).and_then(|entry| password(&entry));
        match credential {
            Ok(Some(key)) => {
                if let Err(error) = config.apply_model_plugin_bearer(&expected, &key) {
                    eprintln!("{}：系统凭据无法使用：{error}", preset.title());
                }
            }
            Ok(None) => {}
            Err(error) => eprintln!("{}：无法打开系统凭据：{error}", preset.title()),
        }
    }
    config
}

fn entry(root: &Path, id: &str) -> Result<Entry> {
    let path = root.canonicalize().context("无法定位数据目录")?;
    let digest = Sha256::digest(path.as_os_str().as_encoded_bytes());
    Ok(Entry::new(
        "cc.mocon.model-api",
        &format!("{id}/{digest:x}"),
    )?)
}

fn password(entry: &Entry) -> Result<Option<String>> {
    match entry.get_password() {
        Ok(password) => Ok(Some(password)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
#[test]
fn clipboard_shortcut_accepts_the_selected_platform_key_only() -> Result<()> {
    let [modelscope, bigmodel] = &PRESETS;
    let ms_key = "ms-abcdefghijklmnopqrstuvwxyz123456";
    let glm_key = "1234567890abcdef1234567890abcdef.abcdefghijklmnop";
    assert_eq!(
        modelscope.clipboard_key(&format!("  {ms_key}\r\n"))?,
        ms_key
    );
    assert_eq!(bigmodel.clipboard_key(glm_key)?, glm_key);
    assert!(modelscope.clipboard_key(glm_key).is_err());
    assert!(bigmodel.clipboard_key(ms_key).is_err());
    assert!(modelscope.clipboard_key("ms-unrelated").is_err());
    assert!(
        modelscope
            .clipboard_key(&format!("{ms_key}\nnotes"))
            .is_err()
    );
    assert!(
        bigmodel
            .clipboard_key("unrelated-clipboard-content.example.com")
            .is_err()
    );
    Ok(())
}

#[cfg(all(test, feature = "desktop"))]
#[test]
#[ignore = "uses the running user's system credential store with a temporary test entry"]
fn preset_saves_installs_and_reopens_without_environment_variables() -> Result<()> {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    fs::create_dir(root.join("plugins"))?;
    let preset = &PRESETS[0];
    let vault = entry(root, preset.id)?;
    let result = (|| -> Result<()> {
        let sample = "[providers.existing]\nbase_url='http://127.0.0.1:11434/v1'\n[routes]\nexisting=[{provider='existing',model='existing',tools=true}]\n";
        fs::write(root.join("models.toml"), sample)?;
        preset.save(root, &[], "fixture-initial-api-key")?;
        let installed = super::load(&root.join("plugins"));
        preset.save(root, &installed.models, "fixture-updated-api-key")?;
        let (config, gateway) = super::read_models(root, &installed.models);
        let gateway = gateway?.context("saved preset gateway")?;
        ensure!(config == sample && gateway.routes().contains_key("existing"));
        ensure!(gateway.can_chat(&preset.alias(), false));
        ensure!(password(&vault)?.as_deref() == Some("fixture-updated-api-key"));
        ensure!(
            fs::read_to_string(root.join("plugins/modelscope/model.toml"))?
                == preset.listing().bundled()
        );
        Ok(())
    })();
    match vault.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => result,
        Err(error) => Err(error).context("could not clean up the temporary credential"),
    }
}
