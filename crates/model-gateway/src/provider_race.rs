use anyhow::{Result, ensure};
use serde::Deserialize;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRace {
    version: u8,
    kind: String,
    #[serde(default)]
    routes: BTreeMap<String, u64>,
}

impl ProviderRace {
    fn read(directory: &Path) -> Result<Self> {
        const LIMIT: u64 = 16 * 1024;
        let manifest = directory.join("provider-race.toml");
        ensure!(
            manifest.symlink_metadata()?.is_file(),
            "竞速清单须为普通文件"
        );
        let mut text = String::new();
        File::open(manifest)?
            .take(LIMIT + 1)
            .read_to_string(&mut text)?;
        ensure!(text.len() as u64 <= LIMIT, "竞速清单超过 16 KiB");
        let policy: Self = toml::from_str(&text)?;
        ensure!(
            policy.version == 1 && policy.kind == "provider-race",
            "不支持的竞速清单版本"
        );
        ensure!(
            policy
                .routes
                .iter()
                .all(|(alias, ms)| !alias.trim().is_empty() && *ms <= 30_000),
            "竞速别名须为非空字符串，延迟须为 0 至 30000 毫秒"
        );
        Ok(policy)
    }
}

pub fn validate_provider_race_plugin(directory: &Path) -> Result<()> {
    ProviderRace::read(directory).map(|_| ())
}

#[cfg(feature = "server")]
mod http {
    use super::*;
    use crate::{
        Attempt, ChatDecoder, ChatProtocol, Endpoint, Gateway, RequestError, Response,
        RoutedResponse, Target, is_event_stream, retryable_status, upstream_diagnostics,
    };
    use anyhow::{Context, bail};
    use bytes::Bytes;
    use eventsource_stream::Eventsource;
    use futures_util::{StreamExt, stream};
    use serde_json::Value;
    use std::{
        io::ErrorKind,
        sync::atomic::{AtomicU8, Ordering},
        time::Duration,
    };

    type Routed = std::result::Result<RoutedResponse, RequestError>;

    impl ProviderRace {
        pub fn load(config: &Path, gateway: &Gateway) -> Result<Self> {
            let directory = config.with_file_name("plugins").join("provider-race");
            match directory.symlink_metadata() {
                Ok(metadata) => ensure!(metadata.is_dir(), "竞速插件须使用普通目录"),
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Self::default()),
                Err(error) => return Err(error.into()),
            }
            match directory.join(".mocon-disabled").symlink_metadata() {
                Ok(_) => return Ok(Self::default()),
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            let policy = Self::read(&directory)?;
            for alias in policy.routes.keys() {
                let route = gateway
                    .routes()
                    .get(alias)
                    .with_context(|| format!("竞速路由 {alias} 未配置"))?;
                ensure!(
                    matches!(route.as_slice(), [first, second]
                    if first.generation().is_none() && second.generation().is_none() && first.provider != second.provider),
                    "竞速路由 {alias} 须由两个不同供应商提供对话能力"
                );
            }
            Ok(policy)
        }

        pub async fn request(&self, gateway: &Gateway, body: Value) -> Routed {
            let candidates = body["model"]
                .as_str()
                .and_then(|alias| self.routes.get(alias).zip(gateway.routes().get(alias)));
            let Some((delay, targets)) = candidates.filter(|_| plain_chat(&body)) else {
                return gateway.request(Endpoint::Chat, body).await;
            };
            let [first, second] = targets.as_slice() else {
                return gateway.request(Endpoint::Chat, body).await;
            };
            if gateway.provider_paused(&first.provider) || gateway.provider_paused(&second.provider) {
                return gateway.request(Endpoint::Chat, body).await;
            }
            let primary_route = Flight::new(gateway, first);
            let standby_route = Flight::new(gateway, second);
            let primary = primary_route.send(body.clone());
            tokio::pin!(primary);
            tokio::select! {
                biased;
                result = &mut primary => {
                    let wider = second.wider_context_than(first) && result.as_ref().is_ok_and(|route| {
                        upstream_diagnostics::context_rejected(
                            route.response.status(),
                            route.attempts.last().and_then(|attempt| attempt.failure),
                        )
                    });
                    if terminal(&result) && !wider {
                        return result;
                    }
                    let backup = standby_route.send(body).await;
                    return combine(result, backup);
                }
                _ = tokio::time::sleep(Duration::from_millis(*delay)) => {}
            }
            let standby = standby_route.send(body);
            tokio::pin!(standby);
            tokio::select! {
                biased;
                result = &mut primary => {
                    if success(&result) {
                        result
                    } else {
                        combine(result, standby.await)
                    }
                }
                result = &mut standby => {
                    if success(&result) {
                        result
                    } else {
                        combine(primary.await, result)
                    }
                }
            }
        }
    }

    fn plain_chat(body: &Value) -> bool {
        ["tools", "functions"].iter().all(|key| {
            body.get(key)
                .is_none_or(|value| value.as_array().is_some_and(Vec::is_empty))
        }) && ["tool_choice", "function_call"]
            .iter()
            .all(|key| body.get(key).is_none_or(|value| value == "none"))
            && body.get("audio").is_none()
            && body.get("modalities").is_none_or(|value| {
                value
                    .as_array()
                    .is_some_and(|items| items.len() == 1 && items[0] == "text")
            })
            && body["messages"].as_array().is_some_and(|messages| {
                !messages.is_empty()
                    && messages.iter().all(|message| {
                        matches!(
                            message["role"].as_str(),
                            Some("system" | "developer" | "user" | "assistant")
                        ) && (message["content"].is_string()
                            || message["content"].as_array().is_some_and(|parts| {
                                !parts.is_empty()
                                    && parts.iter().all(|part| {
                                        part["type"] == "text" && part["text"].is_string()
                                    })
                            }))
                            && ["tool_calls", "function_call", "audio"]
                                .iter()
                                .all(|field| message.get(field).is_none())
                    })
            })
    }

    struct Flight<'a> {
        gateway: &'a Gateway,
        target: &'a Target,
        pending: AtomicU8,
    }

    const IDLE: u8 = 0;
    const WAITING_HEADERS: u8 = 1;
    const WAITING_OUTPUT: u8 = 2;

    impl<'a> Flight<'a> {
        fn new(gateway: &'a Gateway, target: &'a Target) -> Self {
            Self {
                gateway,
                target,
                pending: AtomicU8::new(IDLE),
            }
        }

        async fn send(&self, body: Value) -> Routed {
            let mut result = self
                .gateway
                .request_targets(
                    Endpoint::Chat,
                    body,
                    std::slice::from_ref(self.target),
                    None,
                    None,
                    |_| async {
                        self.pending.store(WAITING_HEADERS, Ordering::Relaxed);
                        Ok(())
                    },
                )
                .await;
            if let Ok(route) = &mut result
                && route.response.status().is_success()
                && is_event_stream(&route.response)
            {
                self.pending.store(WAITING_OUTPUT, Ordering::Relaxed);
                let ready = tokio::time::timeout(
                    Duration::from_secs(90),
                    read_prefix(&mut route.response, route.protocol),
                )
                .await;
                let failure = match ready {
                    Ok(Ok(prefix)) => {
                        route.stream_prefix = prefix;
                        None
                    }
                    Ok(Err(error)) => Some((502, format!("上游流缺少首段有效输出。{error:#}"))),
                    Err(_) => {
                        self.gateway.report_stream_stall(&self.target.provider);
                        Some((504, "等待上游首段有效输出超时".into()))
                    }
                };
                if let Some((status, message)) = failure {
                    result = Err(RequestError {
                        status,
                        message,
                        attempts: std::mem::take(&mut route.attempts),
                        retry_after_seconds: None,
                    });
                }
            }
            self.pending.store(IDLE, Ordering::Relaxed);
            result
        }
    }

    impl Drop for Flight<'_> {
        fn drop(&mut self) {
            let pending = *self.pending.get_mut();
            if pending != IDLE {
                let mut stats = self.gateway.0.stats.lock().unwrap();
                let stats = stats
                    .get_mut(&self.target.provider)
                    .expect("registered provider");
                stats.attempts += u64::from(pending == WAITING_HEADERS);
                stats.race_cancelled += 1;
            }
        }
    }

    async fn read_prefix(response: &mut Response, protocol: ChatProtocol) -> Result<Vec<Bytes>> {
        const LIMIT: usize = 64 * 1024;
        let mut prefix = Vec::new();
        {
            // Inspect a bounded prefix, retaining complete transport chunks for exact replay.
            let chunks = stream::try_unfold(
                (response, &mut prefix, LIMIT),
                |(response, prefix, remaining)| async move {
                    ensure!(remaining > 0, "首段流检查超过 64 KiB");
                    let Some(bytes) = response.chunk().await? else {
                        return Ok::<_, anyhow::Error>(None);
                    };
                    let length = bytes.len().min(remaining);
                    let inspected = bytes.slice(..length);
                    prefix.push(bytes);
                    Ok(Some((inspected, (response, prefix, remaining - length))))
                },
            );
            let events = chunks.eventsource();
            tokio::pin!(events);
            let mut decoder = ChatDecoder::new(protocol);
            loop {
                let event = events
                    .next()
                    .await
                    .transpose()?
                    .context("上游在首段输出前结束")?;
                if matches!(event.event.as_str(), "ping" | "heartbeat")
                    || event.data.trim().is_empty()
                {
                    continue;
                }
                if event.data.trim() == "[DONE]" {
                    bail!("上游在首段输出前结束");
                }
                // Let the normal response handler deliver explicit provider errors and refusals.
                match decoder.decode(serde_json::from_str(&event.data)?, true) {
                    Err(_) => break,
                    Ok(Some(packet)) if has_output(&packet) => break,
                    _ => {}
                }
            }
        }
        Ok(prefix)
    }

    fn has_output(packet: &Value) -> bool {
        packet.get("error").is_some_and(|value| !value.is_null())
            || packet["choices"].as_array().is_some_and(|choices| {
                choices.iter().any(|choice| {
                    choice["finish_reason"] == "content_filter"
                        || ["delta", "message"].iter().any(|part| {
                            ["content", "refusal"].iter().any(|field| {
                                choice[*part][*field]
                                    .as_str()
                                    .is_some_and(|text| !text.trim().is_empty())
                            })
                        })
                })
            })
    }

    fn success(result: &Routed) -> bool {
        result
            .as_ref()
            .is_ok_and(|route| route.response.status().is_success())
    }

    fn terminal(result: &Routed) -> bool {
        result
            .as_ref()
            .is_ok_and(|route| !retryable_status(route.response.status()))
    }

    fn attempts(result: &mut Routed) -> &mut Vec<Attempt> {
        match result {
            Ok(route) => &mut route.attempts,
            Err(error) => &mut error.attempts,
        }
    }

    fn combine(mut primary: Routed, mut standby: Routed) -> Routed {
        let mut completed = std::mem::take(attempts(&mut primary));
        completed.append(attempts(&mut standby));
        let mut selected = match (&primary, &standby) {
            _ if success(&standby) => standby,
            _ if terminal(&primary) => primary,
            (_, Ok(_)) => standby,
            (Ok(_), _) => primary,
            (Err(first), Err(second))
                if first.retry_after_seconds.unwrap_or(u64::MAX)
                    < second.retry_after_seconds.unwrap_or(u64::MAX) =>
            {
                primary
            }
            _ => standby,
        };
        *attempts(&mut selected) = completed;
        selected
    }
}
