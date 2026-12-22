use super::service_endpoint;
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;
use url::Url;

pub(crate) const DEFAULT_MINIMUM_SIMILARITY: f64 = 0.60;
pub(crate) const DEFAULT_HYBRID_SCORE: f64 = 0.0;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SemanticConfig {
    endpoint: String,
    model: String,
    minimum_similarity: Option<f64>,
}

pub(crate) struct Semantic {
    client: reqwest::Client,
    endpoint: Url,
    model: String,
    minimum_similarity: f64,
    pub(crate) hybrid_recall: bool,
}

#[derive(Deserialize)]
struct Embeddings {
    data: Vec<Embedding>,
}

#[derive(Deserialize)]
struct Embedding {
    index: usize,
    embedding: Vec<f32>,
}

impl Semantic {
    pub(super) fn new(config: SemanticConfig, hybrid_recall: bool) -> Result<Self> {
        let endpoint = service_endpoint(&config.endpoint)?;
        ensure!(
            endpoint.scheme() == "http",
            "嵌入接口须使用本机回环 HTTP 地址"
        );
        let model = config.model.trim().to_owned();
        ensure!(
            (1..=200).contains(&model.len()) && !model.chars().any(char::is_control),
            "无效的嵌入模型名称"
        );
        let minimum_similarity = config.minimum_similarity.unwrap_or(if hybrid_recall {
            DEFAULT_HYBRID_SCORE
        } else {
            DEFAULT_MINIMUM_SIMILARITY
        });
        ensure!(
            (0.0..=1.0).contains(&minimum_similarity),
            "相似度门槛须为 0–1"
        );
        let client = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(1))
            .timeout(Duration::from_secs(5))
            .build()?;
        Ok(Self {
            client,
            endpoint,
            model,
            minimum_similarity,
            hybrid_recall,
        })
    }

    pub(crate) fn identity(&self) -> (&Url, &str, u64) {
        (
            &self.endpoint,
            &self.model,
            self.minimum_similarity.to_bits(),
        )
    }

    pub(crate) fn minimum_similarity(&self) -> f64 {
        self.minimum_similarity
    }

    pub(crate) async fn embed(&self, input: &[&str]) -> Result<Vec<Vec<f32>>> {
        let mut response = self
            .client
            .post(self.endpoint.clone())
            .json(&json!({"model": self.model, "input": input, "encoding_format": "float"}))
            .send()
            .await?;
        ensure!(
            response.status().is_success(),
            "嵌入服务返回 HTTP {}",
            response.status()
        );
        const MAX_RESPONSE: usize = 4 * 1024 * 1024;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                chunk.len() <= MAX_RESPONSE - body.len(),
                "嵌入响应超过 4 MiB"
            );
            body.extend_from_slice(&chunk);
        }
        let mut embeddings: Embeddings = serde_json::from_slice(&body)?;
        embeddings.data.sort_unstable_by_key(|item| item.index);
        ensure!(
            embeddings.data.len() == input.len()
                && embeddings
                    .data
                    .iter()
                    .enumerate()
                    .all(|(index, item)| index == item.index),
            "嵌入响应缺少有效的输入索引"
        );
        let dim = embeddings
            .data
            .first()
            .map_or(0, |item| item.embedding.len());
        ensure!(
            (1..=4096).contains(&dim)
                && embeddings
                    .data
                    .iter()
                    .all(|item| item.embedding.len() == dim
                        && item.embedding.iter().all(|value| value.is_finite())
                        && item.embedding.iter().any(|&value| value != 0.0)),
            "无效的嵌入向量"
        );
        Ok(embeddings
            .data
            .into_iter()
            .map(|item| item.embedding)
            .collect())
    }
}

pub(crate) fn cosine(a: &[f32], b: impl ExactSizeIterator<Item = f32>) -> Option<f64> {
    if !(1..=4096).contains(&a.len()) || a.len() != b.len() {
        return None;
    }
    let (mut dot, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, y) in a.iter().zip(b) {
        let (x, y) = (f64::from(x), f64::from(y));
        dot += x * y;
        aa += x * x;
        bb += y * y;
    }
    let score = dot / (aa * bb).sqrt();
    score.is_finite().then(|| score.clamp(-1.0, 1.0))
}
