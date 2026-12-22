use super::{Gateway, Generation, Response, Target, TokenUsage, VideoInput};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Url};
use serde::Deserialize;
use serde_json::Value;
use std::{net::IpAddr, time::Duration};

const MAX_TASK_RESPONSE: usize = 128 * 1024;
const MAX_IMAGE: usize = 16 * 1024 * 1024;
const MAX_VIDEO: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum MediaProtocol {
    #[default]
    Openai,
    DashscopeWan,
}

pub enum GenerationTaskStatus {
    Pending,
    Running,
    Complete { bytes: Vec<u8>, usage: TokenUsage },
    Failed,
    Cancelled,
    Unknown,
}

pub type ImageTaskStatus = GenerationTaskStatus;

pub(super) fn video_payload(body: &Value, target: &Target) -> Result<Value> {
    let prompt = body["prompt"]
        .as_str()
        .filter(|prompt| !prompt.trim().is_empty())
        .context("视频生成需要非空提示词")?;
    let mut input = serde_json::json!({"prompt": prompt});
    match target.video_generation {
        Some(VideoInput::Text) => ensure!(body["image"].is_null(), "文生视频只接收文本"),
        Some(VideoInput::Image) => {
            let image = body["image"]
                .as_str()
                .filter(|value| {
                    ["data:image/png;base64,", "data:image/jpeg;base64,"]
                        .iter()
                        .any(|prefix| {
                            value.strip_prefix(prefix).is_some_and(|data| {
                                !data.is_empty()
                                    && data.len() <= (1024_usize * 1024).div_ceil(3) * 4
                            })
                        })
                })
                .context("图生视频需要一张 PNG 或 JPEG 首帧")?;
            input["img_url"] = image.into();
        }
        None => bail!("模型未声明视频输入能力"),
    }
    // ponytail: use one short, predictable preset until the workflow exposes explicit video settings.
    Ok(serde_json::json!({
        "model": target.model,
        "input": input,
        "parameters": {"resolution": "720P", "duration": 5}
    }))
}

impl Gateway {
    pub fn is_async_image_route(&self, alias: &str) -> bool {
        self.is_async_generation_route(alias, Generation::Image)
    }

    pub fn is_async_generation_route(&self, alias: &str, kind: Generation) -> bool {
        self.0.routes.get(alias).is_some_and(|targets| {
            let target = &targets[0];
            target.generation() == Some(kind)
                && self.0.providers[&target.provider].media_protocol == MediaProtocol::DashscopeWan
        })
    }

    pub async fn poll_image_task(&self, alias: &str, id: &str) -> Result<ImageTaskStatus> {
        self.poll_generation_task(alias, Generation::Image, id)
            .await
    }

    pub async fn poll_generation_task(
        &self,
        alias: &str,
        kind: Generation,
        id: &str,
    ) -> Result<GenerationTaskStatus> {
        let label = kind.label();
        ensure!(
            self.is_async_generation_route(alias, kind),
            "{label}任务原路由不可用"
        );
        ensure!(valid_task_id(id), "上游{label}任务 ID 无效");
        let target = &self.0.routes[alias][0];
        let provider = &self.0.providers[&target.provider];
        let auth = provider
            .auth
            .as_ref()
            .map_err(|error| anyhow::anyhow!("供应商凭据不可用：{error}"))?;
        let url = provider.base_url.join(&format!("tasks/{id}"))?;
        let client = self
            .0
            .media_client
            .as_ref()
            .expect("configured media route")
            .get();
        let response = provider
            .headers(client.get(url), auth.as_ref(), provider.protocol)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(reqwest::Error::without_url)
            .with_context(|| format!("无法查询上游{label}任务，可继续查询"))?;
        let body = task_response(response).await?;
        let output = &body["output"];
        ensure!(
            output["task_id"] == id,
            "{label}任务状态的 ID 与已保存任务不符"
        );
        match output["task_status"].as_str() {
            Some("PENDING") => Ok(GenerationTaskStatus::Pending),
            Some("RUNNING") => Ok(GenerationTaskStatus::Running),
            Some("FAILED") => Ok(GenerationTaskStatus::Failed),
            Some("CANCELED") => Ok(GenerationTaskStatus::Cancelled),
            Some("UNKNOWN") => Ok(GenerationTaskStatus::Unknown),
            Some("SUCCEEDED") => {
                let (raw, limit) = match kind {
                    Generation::Image => (image_url(output)?, MAX_IMAGE),
                    Generation::Video => (
                        output["video_url"]
                            .as_str()
                            .context("视频任务未返回下载地址")?,
                        MAX_VIDEO,
                    ),
                };
                let url = result_url(raw, &provider.base_url)?;
                // ponytail: one download per completed task. Reuse a dedicated pool if bursts warrant it.
                let response = Client::builder()
                    .no_proxy()
                    .redirect(reqwest::redirect::Policy::none())
                    .retry(reqwest::retry::never())
                    .connect_timeout(Duration::from_secs(10))
                    .build()?
                    .get(url)
                    .timeout(Duration::from_secs(45))
                    .send()
                    .await
                    .map_err(reqwest::Error::without_url)
                    .with_context(|| format!("无法下载{label}任务结果，可继续查询"))?;
                let bytes = read_limited(response, limit).await?;
                Ok(GenerationTaskStatus::Complete {
                    bytes,
                    usage: TokenUsage::from_json(&body["usage"]),
                })
            }
            _ => bail!("{label}供应商返回未知任务状态，可继续查询"),
        }
    }
}

pub async fn accepted_image_task(response: Response) -> Result<String> {
    accepted_task(response, Generation::Image).await
}

pub async fn accepted_task(response: Response, kind: Generation) -> Result<String> {
    let value = task_response(response).await?;
    let id = value["output"]["task_id"]
        .as_str()
        .filter(|id| valid_task_id(id))
        .with_context(|| format!("{}供应商未返回有效任务 ID", kind.label()))?;
    Ok(id.into())
}

fn valid_task_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn image_url(output: &Value) -> Result<&str> {
    let entries = output["choices"].as_array().context("图片任务未返回结果")?;
    let mut images = entries
        .iter()
        .filter_map(|choice| choice["message"]["content"].as_array())
        .flatten()
        .filter_map(|item| item["image"].as_str());
    let raw = images.next().context("图片任务未返回下载地址")?;
    ensure!(images.next().is_none(), "一次图片任务须返回一张图片");
    Ok(raw)
}

fn result_url(raw: &str, base: &Url) -> Result<Url> {
    let url = Url::parse(raw).map_err(|_| anyhow::anyhow!("生成任务的下载地址无效"))?;
    let same_loopback = url.origin() == base.origin()
        && base
            .host_str()
            .and_then(|host| host.trim_matches(['[', ']']).parse::<IpAddr>().ok())
            .is_some_and(|ip| ip.is_loopback());
    let oss = url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.host_str().is_some_and(|host| {
            host.strip_suffix(".aliyuncs.com")
                .and_then(|host| host.split_once('.'))
                .is_some_and(|(bucket, region)| {
                    bucket.starts_with("dashscope-result-")
                        && region.starts_with("oss-")
                        && !region.contains('.')
                })
        });
    ensure!(
        (oss || same_loopback)
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "生成任务的下载地址不属于允许的结果服务"
    );
    Ok(url)
}

async fn task_response(response: Response) -> Result<Value> {
    let bytes = read_limited(response, MAX_TASK_RESPONSE).await?;
    serde_json::from_slice(&bytes).context("生成任务响应不是有效的 JSON")
}

async fn read_limited(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        response.status().is_success(),
        "上游生成请求返回 HTTP {}",
        response.status().as_u16()
    );
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(reqwest::Error::without_url)?
    {
        ensure!(
            body.len().saturating_add(chunk.len()) <= limit,
            "上游生成响应超过大小上限"
        );
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
