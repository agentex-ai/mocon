use anyhow::{Context, Result, bail, ensure};
use reqwest::{Response, StatusCode, Url, header::HeaderValue};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{fs, net::SocketAddr, path::Path, time::Duration};

const CONFIG: &str = "plugins/mail-send/mail.toml";
const API: &str = "https://api.resend.com/emails";
const SEND_TIMEOUT: Duration = Duration::from_secs(12);
const NO_RECEIPT: &str = "尚未取得这封邮件的服务回执，无法查询投递状态";
const REPLAY_SECONDS: i64 = 24 * 60 * 60 - SEND_TIMEOUT.as_secs() as i64;
const EXAMPLE: &str =
    "请输入「发邮件给 ops@example.com，主题『现场评审』，正文『请在周五前确认。』」";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    version: u8,
    from: String,
    bearer_token_env: Option<String>,
    status_token_env: Option<String>,
    loopback: Option<SocketAddr>,
}

impl Config {
    fn load(root: &Path) -> Result<Self> {
        let file = super::plugin_file(&root.join(CONFIG), 4096)
            .context("请先配置邮件发送插件 mail.toml")?;
        let config: Self = toml::from_str(std::str::from_utf8(&file)?)?;
        ensure!(
            config.version == 1 && mailbox(&config.from),
            "请配置有效的邮件发件地址"
        );
        Ok(config)
    }

    fn endpoint(&self) -> Result<Url> {
        let endpoint = if let Some(address) = self.loopback {
            ensure!(
                address.ip().is_loopback() && address.port() != 0,
                "邮件测试服务须使用本机回环地址和有效端口"
            );
            format!("http://{address}/emails")
        } else {
            API.to_owned()
        };
        Ok(Url::parse(&endpoint)?)
    }

    fn send_token_env(&self) -> &str {
        self.bearer_token_env
            .as_deref()
            .unwrap_or("MOCON_EMAIL_TOKEN")
    }
}

#[derive(Serialize)]
struct Message<'a> {
    to: &'a str,
    subject: &'a str,
    text: &'a str,
    label: Option<&'a str>,
}

fn mailbox(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    value.len() <= 254
        && (1..=64).contains(&local.len())
        && !local.starts_with('.')
        && !local.ends_with('.')
        && !local.contains("..")
        && local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+-/=?^_`{|}~".contains(&byte))
        && domain.contains('.')
        && domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

fn field<'a>(input: &'a str, name: &str) -> Result<(&'a str, &'a str)> {
    let value = input
        .trim_start()
        .strip_prefix(name)
        .context(EXAMPLE)?
        .trim_start();
    let value = value
        .strip_prefix(['是', '：', ':'])
        .unwrap_or(value)
        .trim_start();
    let open = value.chars().next().context(EXAMPLE)?;
    let close = match open {
        '「' => '」',
        '『' => '』',
        '“' => '”',
        _ => bail!("{EXAMPLE}"),
    };
    value[open.len_utf8()..].split_once(close).context(EXAMPLE)
}

fn separator(input: &str) -> Option<&str> {
    input
        .trim_start_matches([' ', '\t', '\r'])
        .strip_prefix(['，', ',', '\n'])
}

fn command(instruction: &str) -> &str {
    let request = instruction.trim();
    let request = request.strip_prefix('请').unwrap_or(request).trim_start();
    request.strip_prefix("帮我").unwrap_or(request).trim_start()
}

impl<'a> Message<'a> {
    fn parse(instruction: &'a str) -> Result<Self> {
        ensure!(
            instruction.len() <= crate::run::MAX_PROMPT,
            "邮件请求超过 16 KiB"
        );
        let request = command(instruction);
        let (to, rest) = if let Some(details) = ["发送邮件给", "发邮件给"]
            .iter()
            .find_map(|command| request.strip_prefix(command))
        {
            details.split_once(['，', ',', '\n']).context(EXAMPLE)?
        } else {
            let (address, rest) = request
                .strip_prefix('给')
                .context(EXAMPLE)?
                .split_once(['，', ',', '\n'])
                .context(EXAMPLE)?;
            let to = ["发一封邮件", "发送邮件", "发邮件"]
                .iter()
                .find_map(|suffix| address.trim_end().strip_suffix(suffix))
                .context(EXAMPLE)?;
            (to, rest)
        };
        let to = to.trim();
        ensure!(mailbox(to), "请填写一个完整的收件邮箱地址");
        let (subject, rest) = field(rest, "主题")?;
        ensure!(
            !subject.trim().is_empty()
                && subject.len() <= 512
                && !subject.chars().any(char::is_control),
            "主题需要一行文字，最多 512 字节"
        );
        let (text, tail) = field(separator(rest).context(EXAMPLE)?, "正文")?;
        ensure!(
            !text.trim().is_empty()
                && !text
                    .chars()
                    .any(|ch| ch.is_control() && !matches!(ch, '\r' | '\n' | '\t')),
            "请提供可发送的纯文本正文"
        );
        let (label, tail) = if let Some(rest) = separator(tail) {
            let (label, tail) = field(rest, "发送编号")?;
            ensure!(
                !label.trim().is_empty()
                    && label.len() <= 128
                    && !label.chars().any(char::is_control),
                "发送编号需要一行文字，最多 128 字节"
            );
            (Some(label), tail)
        } else {
            (None, tail)
        };
        ensure!(
            tail.trim().trim_end_matches(['。', '！', '!']).is_empty(),
            "{EXAMPLE}"
        );
        Ok(Self {
            to,
            subject,
            text,
            label,
        })
    }
}

struct Operation {
    id: String,
    from: String,
    to: String,
    subject: String,
    endpoint: String,
    credential: Vec<u8>,
    created_at: i64,
    provider_id: Option<String>,
}

#[derive(Deserialize)]
struct ProviderDelivery {
    object: String,
    id: String,
    last_event: String,
}

struct DeliveryCheck {
    event: String,
    checked_at: String,
}

impl DeliveryCheck {
    fn latest(db: &Connection, operation_id: &str) -> Result<Option<Self>> {
        Ok(db.query_row(
            "SELECT event, checked_at FROM mail_delivery_checks WHERE operation_id=?1 ORDER BY id DESC LIMIT 1",
            [operation_id],
            |row| Ok(Self { event: row.get(0)?, checked_at: row.get(1)? }),
        ).optional()?)
    }

    fn report(&self) -> String {
        let state = match self.event.as_str() {
            "scheduled" => "已计划发送",
            "queued" => "已排队",
            "sent" => "服务已发出邮件，等待投递确认",
            "delivered" => "收件服务器已接收邮件",
            "delivery_delayed" => "投递延迟",
            "bounced" => "收件服务器退回邮件",
            "failed" => "发送失败",
            "complained" => "收到垃圾邮件投诉",
            "suppressed" => "服务已抑制发送",
            "canceled" => "发送计划已取消",
            "opened" => "服务记录到打开事件",
            "clicked" => "服务记录到链接点击事件",
            _ => "服务报告了尚未识别的状态",
        };
        format!(
            "投递状态 {state}\n服务事件 {}\n核对时间 {}",
            self.event, self.checked_at
        )
    }
}

impl Operation {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            from: row.get(1)?,
            to: row.get(2)?,
            subject: row.get(3)?,
            endpoint: row.get(4)?,
            credential: row.get(5)?,
            created_at: row.get(6)?,
            provider_id: row.get(7)?,
        })
    }

    fn report(&self) -> String {
        let state = match &self.provider_id {
            Some(id) => format!("邮件服务已受理\n服务回执 {id}"),
            None => "等待核对邮件服务回执".into(),
        };
        let created = jiff::Timestamp::from_second(self.created_at)
            .map(|time| time.to_string())
            .unwrap_or_else(|_| self.created_at.to_string());
        format!(
            "{state}\n操作编号 {}\n记录时间 {created}\n发件人 {}\n收件人 {}\n主题 {}",
            self.id, self.from, self.to, self.subject
        )
    }
}

fn journal(root: &Path) -> Result<Connection> {
    fs::create_dir_all(root)?;
    // Keep external send receipts independent of a historical task database restore.
    let path = root.join("mail.sqlite3");
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
        {
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error.into()),
        }
    }
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_millis(150))?;
    db.execute_batch(
        "PRAGMA synchronous=FULL;
         CREATE TABLE IF NOT EXISTS mail_operations(
            fingerprint BLOB PRIMARY KEY,
            id TEXT NOT NULL UNIQUE,
            sender TEXT NOT NULL,
            recipient TEXT NOT NULL,
            subject TEXT NOT NULL,
            body TEXT NOT NULL,
            endpoint TEXT NOT NULL,
            credential BLOB NOT NULL,
            created_at INTEGER NOT NULL,
            provider_id TEXT
         );
         CREATE TABLE IF NOT EXISTS mail_delivery_checks(
            id INTEGER PRIMARY KEY,
            operation_id TEXT NOT NULL REFERENCES mail_operations(id),
            event TEXT NOT NULL,
            checked_at TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS mail_delivery_checks_by_operation
         ON mail_delivery_checks(operation_id, id)",
    )?;
    Ok(db)
}

const RECORD: &str = "SELECT id, sender, recipient, subject, endpoint, credential, created_at, provider_id FROM mail_operations";

fn operation(db: &Connection, fingerprint: &[u8]) -> Result<Option<Operation>> {
    Ok(db
        .query_row(
            &format!("{RECORD} WHERE fingerprint=?1"),
            [fingerprint],
            Operation::read,
        )
        .optional()?)
}

#[derive(Deserialize)]
struct Accepted {
    id: String,
}

enum Lookup {
    Receipt,
    Delivery,
}

fn lookup_request(instruction: &str) -> Option<(Lookup, &str)> {
    let request = command(instruction);
    [
        ("查看邮件回执", Lookup::Receipt),
        ("查询邮件投递状态", Lookup::Delivery),
        ("查看邮件投递状态", Lookup::Delivery),
        ("查邮件投递状态", Lookup::Delivery),
    ]
    .into_iter()
    .find_map(|(prefix, lookup)| request.strip_prefix(prefix).map(|id| (lookup, id)))
}

pub(crate) async fn run(root: &Path, instruction: &str) -> Result<String> {
    if let Some((lookup, id)) = lookup_request(instruction) {
        let id = id.trim().trim_start_matches(['：', ':']).trim_start();
        let id = id
            .strip_prefix("操作编号")
            .unwrap_or(id)
            .trim_start_matches(|ch: char| ch.is_whitespace() || matches!(ch, '：' | ':'));
        let id = id.trim_end_matches(['。', '！', '!', '？', '?']).trim_end();
        let id = id
            .strip_prefix('「')
            .and_then(|id| id.strip_suffix('」'))
            .unwrap_or(id);
        ensure!(
            id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "请输入邮件操作编号"
        );
        ensure!(root.join("mail.sqlite3").is_file(), "尚无邮件发送记录");
        let db = journal(root)?;
        let operation = db
            .query_row(
                &format!("{RECORD} WHERE id=?1"),
                [id.to_ascii_lowercase()],
                Operation::read,
            )
            .optional()?
            .context("找不到邮件操作")?;
        return match lookup {
            Lookup::Receipt => {
                let report = operation.report();
                Ok(match DeliveryCheck::latest(&db, &operation.id)? {
                    Some(check) => format!("{report}\n最近一次服务核对\n{}", check.report()),
                    None => report,
                })
            }
            Lookup::Delivery => {
                ensure!(operation.provider_id.is_some(), "{NO_RECEIPT}");
                let config = Config::load(root)?;
                let endpoint = config.endpoint()?;
                let auth = model_gateway::bearer_from_env(
                    config
                        .status_token_env
                        .as_deref()
                        .unwrap_or_else(|| config.send_token_env()),
                )?;
                let check = check_delivery(&db, &operation, &endpoint, auth)
                    .await
                    .with_context(|| format!("未取得邮件操作 {} 的最新投递状态", operation.id))?;
                Ok(format!("{}\n{}", check.report(), operation.report()))
            }
        };
    }
    let message = Message::parse(instruction)?;
    let db = journal(root)?;
    let fingerprint = Sha256::digest(serde_json::to_vec(&message)?);
    if let Some(operation) = operation(&db, &fingerprint)?
        && operation.provider_id.is_some()
    {
        return Ok(operation.report());
    }
    let config = Config::load(root)?;
    let endpoint = config.endpoint()?;
    let auth = model_gateway::bearer_from_env(config.send_token_env())?;
    send(&db, &fingerprint, &message, &config.from, &endpoint, auth).await
}

fn valid_provider_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

async fn check_delivery(
    db: &Connection,
    operation: &Operation,
    endpoint: &Url,
    auth: HeaderValue,
) -> Result<DeliveryCheck> {
    let receipt = operation.provider_id.as_deref().context(NO_RECEIPT)?;
    ensure!(valid_provider_id(receipt), "邮件服务回执编号无效");
    ensure!(
        operation.endpoint == endpoint.as_str(),
        "请使用原发件服务地址查询投递状态"
    );
    let mut url = endpoint.clone();
    url.path_segments_mut()
        .map_err(|_| anyhow::anyhow!("邮件服务地址无效"))?
        .push(receipt);
    let response = mail_client()?
        .get(url)
        .header(reqwest::header::AUTHORIZATION, auth)
        .send()
        .await
        .context("邮件服务查询中断或超时")?;
    ensure!(
        !matches!(
            response.status(),
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
        ),
        "邮件服务拒绝读取投递状态（HTTP {}），请检查查询凭据的读取权限",
        response.status().as_u16()
    );
    let delivery: ProviderDelivery = response_json(response, 256 * 1024).await?;
    ensure!(
        delivery.object == "email" && delivery.id == receipt,
        "邮件服务返回的记录与本机回执不符"
    );
    ensure!(
        (1..=64).contains(&delivery.last_event.len())
            && delivery
                .last_event
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'),
        "邮件服务返回了无效的投递事件"
    );
    let check = DeliveryCheck {
        event: delivery.last_event,
        checked_at: jiff::Timestamp::now().to_string(),
    };
    db.execute(
        "INSERT INTO mail_delivery_checks(operation_id,event,checked_at) VALUES (?1,?2,?3)",
        params![operation.id, check.event, check.checked_at],
    )
    .context("已读取投递状态，但写入本机核对记录失败")?;
    Ok(check)
}

async fn send(
    db: &Connection,
    fingerprint: &[u8],
    message: &Message<'_>,
    from: &str,
    endpoint: &Url,
    auth: HeaderValue,
) -> Result<String> {
    let credential = Sha256::digest(auth.as_bytes());
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|error| anyhow::anyhow!("无法生成邮件操作编号：{error}"))?;
    let candidate = bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    db.execute(
        "INSERT INTO mail_operations(fingerprint,id,sender,recipient,subject,body,endpoint,credential,created_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9) ON CONFLICT(fingerprint) DO NOTHING",
        params![fingerprint, candidate, from, message.to, message.subject, message.text, endpoint.as_str(), &credential[..], jiff::Timestamp::now().as_second()],
    )?;
    let mut operation = operation(db, fingerprint)?.context("找不到已保存的邮件操作")?;
    if operation.provider_id.is_some() {
        return Ok(operation.report());
    }
    let id = &operation.id;
    ensure!(
        operation.from == from
            && operation.endpoint == endpoint.as_str()
            && operation.credential == &credential[..],
        "邮件操作 {id} 等待核对，请用原发件配置与凭据继续"
    );
    let age = jiff::Timestamp::now()
        .as_second()
        .checked_sub(operation.created_at);
    ensure!(
        age.is_some_and(|age| (0..REPLAY_SECONDS).contains(&age)),
        "邮件操作 {id} 已无法按服务幂等窗口核对，请在邮件服务中查看原发送记录"
    );

    let result = submit(message, from, endpoint, auth, id)
        .await
        .with_context(|| format!("尚未取得邮件操作 {id} 的回执，可重复原指令核对"))?;
    let rows = db.execute(
        "UPDATE mail_operations SET provider_id=?1 WHERE id=?2 AND (provider_id IS NULL OR provider_id=?1)",
        params![result.id, id],
    ).with_context(|| format!("邮件服务已受理操作 {id}，服务回执 {}。本地写入失败，可重复原指令核对", result.id))?;
    ensure!(rows == 1, "邮件操作 {id} 返回了不一致的服务回执");
    operation.provider_id = Some(result.id);
    Ok(operation.report())
}

async fn submit(
    message: &Message<'_>,
    from: &str,
    endpoint: &Url,
    auth: HeaderValue,
    id: &str,
) -> Result<Accepted> {
    let response = mail_client()?.post(endpoint.clone())
        .header(reqwest::header::AUTHORIZATION, auth)
        .header("Idempotency-Key", format!("mocon-mail/{id}"))
        .json(&serde_json::json!({"from":from,"to":[message.to],"subject":message.subject,"text":message.text}))
        .send().await.context("邮件服务连接中断或超时")?;
    let accepted: Accepted = response_json(response, 8192).await?;
    ensure!(valid_provider_id(&accepted.id), "邮件服务回执编号无效");
    Ok(accepted)
}

fn mail_client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(SEND_TIMEOUT)
        .user_agent(concat!("mocon/", env!("CARGO_PKG_VERSION")))
        .no_proxy()
        .build()?)
}

async fn response_json<T: DeserializeOwned>(mut response: Response, limit: usize) -> Result<T> {
    ensure!(
        response.status().is_success(),
        "邮件服务本次返回 HTTP {}",
        response.status().as_u16()
    );
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            chunk.len() <= limit - body.len(),
            "邮件服务响应超过读取上限"
        );
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&body).context("邮件服务返回了无法识别的响应")
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        Json, Router,
        body::Bytes,
        http::HeaderMap,
        routing::{get, post},
    };
    use serde_json::Value;
    use std::sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    };

    #[tokio::test]
    async fn unknown_result_reuses_the_same_operation_after_reopening() -> Result<()> {
        let root = tempfile::tempdir()?;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let calls = Arc::clone(&seen);
        let checks = Arc::new(AtomicUsize::new(0));
        let queries = Arc::clone(&checks);
        let app = Router::new()
            .route(
                "/emails",
                post(move |headers: HeaderMap, payload: Bytes| {
                    let calls = Arc::clone(&calls);
                    async move {
                        let key = headers["idempotency-key"].to_str().unwrap().to_owned();
                        let body: Value = serde_json::from_slice(&payload).unwrap();
                        let mut calls = calls.lock().unwrap();
                        calls.push((key, body));
                        if calls.len() == 1 {
                            (StatusCode::SERVICE_UNAVAILABLE, Json(serde_json::json!({})))
                        } else {
                            (
                                StatusCode::OK,
                                Json(serde_json::json!({"id":"test-receipt"})),
                            )
                        }
                    }
                }),
            )
            .route(
                "/emails/test-receipt",
                get(move |headers: HeaderMap| {
                    let queries = Arc::clone(&queries);
                    async move {
                        assert_eq!(headers["authorization"], "Bearer synthetic-status");
                        assert!(!headers.contains_key("idempotency-key"));
                        let (status, id, event) = match queries.fetch_add(1, Ordering::Relaxed) {
                            0 => (StatusCode::OK, "test-receipt", "sent"),
                            1 => (StatusCode::OK, "test-receipt", "delivered"),
                            2 => (StatusCode::OK, "other-receipt", "bounced"),
                            _ => (StatusCode::FORBIDDEN, "test-receipt", "bounced"),
                        };
                        (
                            status,
                            Json(serde_json::json!({"object":"email","id":id,"last_event":event})),
                        )
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let endpoint = Url::parse(&format!("http://{}/emails", listener.local_addr()?))?;
        let service = tokio::spawn(async move { axum::serve(listener, app).await });
        let message = Message::parse(
            "请帮我发邮件给 qa@example.test\n主题是「复检，确认」\n正文是「周五复检。\n请带记录。」",
        )?;
        assert!(
            Message::parse("发邮件给 qa@example.test,b@example.test，主题「复检」，正文「确认」")
                .is_err()
        );
        let fingerprint = Sha256::digest(serde_json::to_vec(&message)?);
        let auth = HeaderValue::from_static("Bearer synthetic-test");
        let query_auth = HeaderValue::from_static("Bearer synthetic-status");
        let db = journal(root.path())?;
        let error = send(
            &db,
            &fingerprint,
            &message,
            "demo@example.test",
            &endpoint,
            auth.clone(),
        )
        .await
        .unwrap_err();
        assert!(format!("{error:#}").contains("HTTP 503"));
        let pending = operation(&db, &fingerprint)?.context("尚未保存操作")?;
        assert!(pending.provider_id.is_none());
        assert!(
            check_delivery(&db, &pending, &endpoint, query_auth.clone())
                .await
                .is_err()
        );
        assert_eq!(checks.load(Ordering::Relaxed), 0);
        drop(db);
        let db = journal(root.path())?;
        let foreign = HeaderValue::from_static("Bearer other-synthetic-test");
        assert!(
            send(
                &db,
                &fingerprint,
                &message,
                "demo@example.test",
                &endpoint,
                foreign
            )
            .await
            .unwrap_err()
            .to_string()
            .contains("原发件配置")
        );
        let received = send(
            &db,
            &fingerprint,
            &message,
            "demo@example.test",
            &endpoint,
            auth.clone(),
        )
        .await?;
        assert!(received.contains("服务回执 test-receipt"));
        assert!(received.contains(&pending.id));
        assert_eq!(
            send(
                &db,
                &fingerprint,
                &message,
                "demo@example.test",
                &endpoint,
                auth
            )
            .await?,
            received
        );
        let saved = operation(&db, &fingerprint)?.context("找不到邮件回执")?;
        let elsewhere = Url::parse("http://127.0.0.1:1/emails")?;
        assert!(
            check_delivery(&db, &saved, &elsewhere, query_auth.clone())
                .await
                .is_err()
        );
        let sent = check_delivery(&db, &saved, &endpoint, query_auth.clone()).await?;
        assert!(sent.report().contains("等待投递确认"));
        let delivered = check_delivery(&db, &saved, &endpoint, query_auth.clone()).await?;
        assert!(delivered.report().contains("收件服务器已接收邮件"));
        let mismatch = check_delivery(&db, &saved, &endpoint, query_auth.clone())
            .await
            .err()
            .context("服务回执不符时应拒绝查验结果")?;
        assert!(mismatch.to_string().contains("与本机回执不符"));
        let permission = check_delivery(&db, &saved, &endpoint, query_auth)
            .await
            .err()
            .context("查询凭据权限不足时应返回错误")?;
        assert!(permission.to_string().contains("HTTP 403"));
        assert_eq!(checks.load(Ordering::Relaxed), 4);
        assert_eq!(
            db.query_row("SELECT COUNT(*) FROM mail_delivery_checks", [], |row| row
                .get::<_, i64>(
                0
            ))?,
            2
        );
        drop(db);
        service.abort();
        let offline = run(root.path(), &format!("请查看邮件回执「{}」。", saved.id)).await?;
        assert!(offline.contains("最近一次服务核对\n投递状态 收件服务器已接收邮件"));
        assert!(offline.contains(&delivered.checked_at));
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0], seen[1]);
        assert_eq!(seen[0].1["text"], "周五复检。\n请带记录。");
        Ok(())
    }
}
