use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

mod fcm;
pub(crate) use fcm::Fcm;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    version: u8,
    kind: String,
    #[serde(default)]
    notify_failed: bool,
    pub(super) apns: Option<ApnsConfig>,
    pub(super) fcm: Option<fcm::Config>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    Standard,
    IncludeFailures,
}

pub(super) fn load(path: &Path) -> Result<(Policy, Manifest)> {
    let bytes = super::plugin_file(&path.join("notifications.toml"), 4096)?;
    let manifest: Manifest = toml::from_str(std::str::from_utf8(&bytes)?)?;
    ensure!(
        manifest.version == 1 && manifest.kind == "run-notifications",
        "不支持的任务通知清单"
    );
    let policy = if manifest.notify_failed {
        Policy::IncludeFailures
    } else {
        Policy::Standard
    };
    Ok((policy, manifest))
}

fn credential_file(variable: &str) -> Result<Vec<u8>> {
    ensure!(
        !variable.is_empty()
            && variable
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_'),
        "推送凭据环境变量名称无效"
    );
    let path = PathBuf::from(std::env::var_os(variable).context("缺少推送凭据路径")?);
    ensure!(path.is_absolute(), "推送凭据需要绝对路径");
    super::plugin_file(&path, 64 * 1024).context("无法读取推送凭据")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApnsConfig {
    certificate_env: String,
    sandbox: bool,
}

#[derive(Clone)]
pub(crate) struct Apns {
    client: reqwest::Client,
    endpoint: String,
}

impl Apns {
    pub(super) fn load(config: ApnsConfig) -> Result<Self> {
        let pem = credential_file(&config.certificate_env)?;
        let identity = reqwest::Identity::from_pem(&pem).context("APNs 证书或私钥格式无效")?;
        let client = reqwest::Client::builder()
            .http2_prior_knowledge()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .identity(identity)
            .build()?;
        Ok(Self {
            client,
            endpoint: if config.sandbox {
                "https://api.sandbox.push.apple.com"
            } else {
                "https://api.push.apple.com"
            }
            .into(),
        })
    }

    pub(crate) async fn deliver(&self, token: &str) -> bool {
        // The phone opens the authorized inbox. The push carries no task content or identifier.
        let result = self
            .client
            .post(format!("{}/3/device/{token}", self.endpoint))
            .header("apns-topic", "ai.agentex.mocon.iphone")
            .header("apns-push-type", "alert")
            .header("apns-collapse-id", "mocon-inbox")
            .header("apns-expiration", "0")
            .json(&serde_json::json!({
                "aps": {"alert": {"title": "Mocon", "body": "你有新的任务通知"}},
                "mocon_inbox": true,
            }))
            .send()
            .await;
        match result {
            Ok(response) if response.status() == reqwest::StatusCode::GONE => true,
            Ok(response) if !response.status().is_success() => {
                eprintln!("APNs 任务通知投递失败：HTTP {}", response.status().as_u16());
                false
            }
            Err(_) => {
                eprintln!("APNs 任务通知未收到响应");
                false
            }
            Ok(_) => false,
        }
    }

    #[cfg(test)]
    pub(crate) fn fixture(endpoint: String) -> Self {
        Self {
            client: reqwest::Client::new(),
            endpoint,
        }
    }
}
