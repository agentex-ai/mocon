use crate::{
    ChatProtocol, Config, ProviderConfig, ProviderLocation, Target, VideoInput, api_url, catalog_text,
    circuit_breaker, credential_header, generation_tasks::MediaProtocol, ollama_show_url,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Read, num::NonZeroU32, path::Path};

pub const OLLAMA_SELECTED_ROUTE: &str = "ollama/local";

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OllamaSelection {
    pub(super) version: u8,
    pub(super) base_url: String,
    pub model: String,
    pub vision: bool,
}

impl OllamaSelection {
    pub const FILE: &str = "ollama-selection.json";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelPlugin {
    id: String,
    pub title: String,
    provider: ProviderConfig,
    models: BTreeMap<String, Model>,
    selected_ollama: Option<Model>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: u8,
    title: String,
    base_url: String,
    api_key_env: Option<String>,
    location: Option<ProviderLocation>,
    #[serde(default)]
    protocol: ChatProtocol,
    #[serde(default, alias = "image_protocol")]
    media_protocol: MediaProtocol,
    circuit_breaker: Option<circuit_breaker::Policy>,
    models: BTreeMap<String, Model>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Model {
    model: String,
    #[serde(default)]
    tools: bool,
    #[serde(default)]
    vision: bool,
    context_window: Option<NonZeroU32>,
    #[serde(default)]
    image_generation: bool,
    video_generation: Option<VideoInput>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 48
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

impl ModelPlugin {
    pub fn load(dir: &Path) -> Result<Option<Self>> {
        const LIMIT: u64 = 16 * 1024;
        let path = dir.join("model.toml");
        let metadata = match path.symlink_metadata() {
            Ok(metadata) => metadata,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(err).context("无法读取 model.toml"),
        };
        ensure!(metadata.is_file(), "model.toml 必须是普通文件");
        let id = dir
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|id| valid_id(id))
            .context("模型插件目录名须为 1–48 个小写字母、数字或连字符")?;
        let mut bytes = Vec::new();
        fs::File::open(path)?
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= LIMIT, "model.toml 超过 16 KiB");
        let mut plugin = Self::parse(id, std::str::from_utf8(&bytes)?)?;
        if plugin.supports_ollama_selection()
            && let Some(selection) = read_ollama_selection(dir)
        {
            // A stale or edited selection leaves the declared models available.
            let _ = plugin.set_ollama_selection(&selection);
        }
        Ok(Some(plugin))
    }

    pub fn parse(id: &str, source: &str) -> Result<Self> {
        ensure!(valid_id(id), "模型插件 ID 无效");
        let manifest: Manifest = toml::from_str(source)?;
        ensure!(manifest.version == 1, "不支持的模型插件版本");
        ensure!(
            !manifest.title.trim().is_empty() && manifest.title.chars().count() <= 48,
            "模型插件标题须为 1–48 个字符"
        );
        let base_url = api_url(&manifest.base_url).context("模型插件的地址无效")?;
        ensure!(!manifest.models.is_empty(), "模型插件至少需要声明一个模型");
        for (alias, model) in &manifest.models {
            ensure!(
                valid_id(alias),
                "模型别名须为 1–48 个小写字母、数字或连字符"
            );
            ensure!(!model.model.trim().is_empty(), "上游模型名不能为空");
        }
        Ok(Self {
            id: id.into(),
            title: manifest.title,
            provider: ProviderConfig {
                base_url: base_url.into(),
                api_key_env: manifest.api_key_env,
                location: manifest.location,
                protocol: manifest.protocol,
                media_protocol: manifest.media_protocol,
                circuit_breaker: manifest.circuit_breaker,
            },
            models: manifest.models,
            selected_ollama: None,
        })
    }

    pub fn supports_ollama_selection(&self) -> bool {
        self.id == "ollama"
            && self.provider.protocol == ChatProtocol::OpenaiChat
            && !self.models.contains_key("local")
            && api_url(&self.provider.base_url).is_ok_and(|url| ollama_show_url(&url).is_some())
    }

    pub fn set_ollama_selection(&mut self, selection: &OllamaSelection) -> Result<()> {
        ensure!(
            self.supports_ollama_selection(),
            "Ollama 插件无法添加 ollama/local 路由"
        );
        ensure!(
            selection.version == 1
                && self.provider.base_url == selection.base_url
                && catalog_text(&selection.model),
            "本机 Ollama 地址或模型选择已变化，请重新查看模型"
        );
        self.selected_ollama = Some(Model {
            model: selection.model.clone(),
            tools: true,
            vision: selection.vision,
            context_window: None,
            image_generation: false,
            video_generation: None,
        });
        Ok(())
    }

    pub fn provider_id(&self) -> String {
        format!("plugin/{}", self.id)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn base_url(&self) -> &str {
        &self.provider.base_url
    }

    pub fn protocol(&self) -> ChatProtocol {
        self.provider.protocol
    }

    pub fn protocol_name(&self) -> &'static str {
        if self.provider.media_protocol == MediaProtocol::DashscopeWan {
            "dashscope-wan"
        } else {
            self.protocol().name()
        }
    }
}

fn read_ollama_selection(directory: &Path) -> Option<OllamaSelection> {
    const LIMIT: u64 = 4096;
    let path = directory.join(OllamaSelection::FILE);
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    serde_json::from_slice(&bytes).ok()
}

impl Config {
    pub fn apply_model_plugin_bearer(
        &mut self,
        plugin: &ModelPlugin,
        secret: &str,
    ) -> Result<bool> {
        let id = plugin.provider_id();
        if plugin.protocol() != ChatProtocol::OpenaiChat
            || self.providers.get(&id) != Some(&plugin.provider)
        {
            return Ok(false);
        }
        self.provider_bearers
            .insert(id, credential_header(secret, true)?);
        Ok(true)
    }

    pub fn with_model_plugins(mut self, plugins: &[ModelPlugin]) -> Self {
        // ponytail: each plugin model gets one namespaced route. Cross-provider
        // fallback is explicit in the user's route config.
        if self.preferred_route.is_none() {
            self.preferred_route = self.routes.keys().next().cloned();
        }
        for plugin in plugins {
            let provider = plugin.provider_id();
            if self.providers.contains_key(&provider) {
                continue;
            }
            self.providers
                .insert(provider.clone(), plugin.provider.clone());
            for (alias, model) in plugin
                .models
                .iter()
                .map(|(alias, model)| (alias.as_str(), model))
                .chain(
                    plugin
                        .selected_ollama
                        .as_ref()
                        .map(|model| ("local", model)),
                )
            {
                let alias = format!("{}/{alias}", plugin.id);
                self.routes.entry(alias).or_insert_with(|| {
                    vec![Target {
                        provider: provider.clone(),
                        model: model.model.clone(),
                        tools: Some(model.tools),
                        vision: Some(model.vision),
                        context_window: model.context_window,
                        image_generation: model.image_generation,
                        video_generation: model.video_generation,
                    }]
                });
            }
        }
        self
    }

    pub fn load_file(path: &Path) -> Result<(Self, Vec<String>)> {
        let config = Self::parse(
            &fs::read_to_string(path).with_context(|| format!("无法读取 {}", path.display()))?,
        )?;
        let directory = path.parent().unwrap_or_else(|| Path::new("."));
        let config = config
            .with_usage_plugin(directory)
            .with_upstream_diagnostics_plugin(directory);
        let root = path.with_file_name("plugins");
        let entries = match root.read_dir() {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok((config, vec![])),
            Err(err) => return Ok((config.with_provider_maintenance_plugin(directory)?,
                vec![format!("无法读取 {}：{err}", root.display())])),
        };
        let mut plugins = Vec::new();
        let mut errors = Vec::new();
        for entry in entries {
            let (kind, path) = match entry.and_then(|entry| Ok((entry.file_type()?, entry.path())))
            {
                Ok(item) => item,
                Err(err) => {
                    errors.push(format!("无法读取插件项：{err}"));
                    continue;
                }
            };
            if kind.is_dir() {
                match ModelPlugin::load(&path) {
                    Ok(Some(plugin)) => plugins.push(plugin),
                    Ok(None) => {}
                    Err(err) => errors.push(format!("{}：{err:#}", path.display())),
                }
            }
        }
        let config = config.with_model_plugins(&plugins).with_provider_maintenance_plugin(directory)?;
        Ok((config, errors))
    }
}
