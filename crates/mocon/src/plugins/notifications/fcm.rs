use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, StatusCode};
use rustls::{
    SignatureScheme,
    pki_types::{PrivateKeyDer, pem::PemObject},
    sign::Signer,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Mutex;

const OAUTH: &str = "https://oauth2.googleapis.com/token";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::plugins) struct Config {
    service_account_env: String,
}

#[derive(Deserialize)]
struct Account {
    project_id: String,
    client_email: String,
    private_key: String,
}

#[derive(Deserialize)]
struct Access {
    access_token: String,
    expires_in: u64,
}

#[derive(Clone)]
pub(crate) struct Fcm(Arc<Sender>);

struct Sender {
    client: Client,
    endpoint: String,
    account: String,
    signer: Option<Box<dyn Signer>>,
    access: Mutex<Option<(String, Instant)>>,
}

impl Fcm {
    pub(in crate::plugins) fn load(config: Config) -> Result<Self> {
        let key = super::credential_file(&config.service_account_env)?;
        let account: Account = serde_json::from_slice(&key).context("FCM 服务账号 JSON 无效")?;
        ensure!(
            !account.project_id.is_empty()
                && account.project_id.len() <= 64
                && account
                    .project_id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-'),
            "FCM 项目 ID 无效"
        );
        let key = PrivateKeyDer::from_pem_slice(account.private_key.as_bytes())
            .context("FCM 服务账号私钥无效")?;
        let signer = rustls::crypto::ring::sign::any_supported_type(&key)?
            .choose_scheme(&[SignatureScheme::RSA_PKCS1_SHA256])
            .context("FCM 服务账号需要 RSA 签名私钥")?;
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(8))
            .build()?;
        Ok(Self(Arc::new(Sender {
            client,
            endpoint: format!(
                "https://fcm.googleapis.com/v1/projects/{}/messages:send",
                account.project_id
            ),
            account: account.client_email,
            signer: Some(signer),
            access: Mutex::new(None),
        })))
    }

    async fn access(&self) -> Result<String> {
        let mut cached = self.0.access.lock().await;
        if let Some((token, _)) = cached.as_ref().filter(|(_, until)| *until > Instant::now()) {
            return Ok(token.clone());
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#);
        let claims = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({
            "iss": self.0.account,
            "scope": "https://www.googleapis.com/auth/firebase.messaging",
            "aud": OAUTH,
            "iat": now,
            "exp": now + 3600,
        }))?);
        let signed = format!("{header}.{claims}");
        let signer = self.0.signer.as_ref().context("缺少 FCM 签名私钥")?;
        let signature = URL_SAFE_NO_PAD.encode(signer.sign(signed.as_bytes())?);
        let assertion = format!("{signed}.{signature}");
        let access: Access = self
            .0
            .client
            .post(OAUTH)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", &assertion),
            ])
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        ensure!(!access.access_token.is_empty(), "FCM 返回空访问令牌");
        let ttl = access.expires_in.min(3600).saturating_sub(30);
        *cached = Some((
            access.access_token.clone(),
            Instant::now() + Duration::from_secs(ttl),
        ));
        Ok(access.access_token)
    }

    pub(crate) async fn deliver(&self, token: &str) -> bool {
        let Ok(access) = self.access().await else {
            eprintln!("FCM 任务通知无法取得访问令牌");
            return false;
        };
        let response = self
            .0
            .client
            .post(&self.0.endpoint)
            .bearer_auth(&access)
            .json(&json!({
                "message": {
                    "token": token,
                    "data": {"mocon_inbox": "1"},
                    "android": {"priority": "HIGH", "ttl": "0s", "collapse_key": "mocon-inbox"}
                }
            }))
            .send()
            .await;
        let Ok(response) = response else {
            eprintln!("FCM 任务通知未收到响应");
            return false;
        };
        let status = response.status();
        if status == StatusCode::UNAUTHORIZED {
            let mut cached = self.0.access.lock().await;
            if cached
                .as_ref()
                .is_some_and(|(current, _)| *current == access)
            {
                *cached = None;
            }
        } else if status == StatusCode::NOT_FOUND
            && let Ok(body) = response.json::<Value>().await
            && body
                .pointer("/error/details")
                .and_then(Value::as_array)
                .is_some_and(|details| {
                    details.iter().any(|item| {
                        item["@type"] == "type.googleapis.com/google.firebase.fcm.v1.FcmError"
                            && item["errorCode"] == "UNREGISTERED"
                    })
                })
        {
            return true;
        }
        if !status.is_success() {
            eprintln!("FCM 任务通知投递失败：HTTP {}", status.as_u16());
        }
        false
    }

    #[cfg(test)]
    pub(crate) fn fixture(endpoint: String) -> Self {
        Self(Arc::new(Sender {
            client: Client::new(),
            endpoint,
            account: String::new(),
            signer: None,
            access: Mutex::new(Some((
                "mock-fcm-access".into(),
                Instant::now() + Duration::from_secs(60),
            ))),
        }))
    }
}
