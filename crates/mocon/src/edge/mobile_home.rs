use super::{Command, DeviceConnections, Host, devices, dispatch, serve_with_client};
use anyhow::{Context, Result, ensure};
use axum::http::HeaderValue;
use model_gateway::Gateway;
use std::{net::Ipv4Addr, path::PathBuf, time::Duration};
use tokio::{
    net::TcpListener,
    runtime::{Builder, Runtime},
    sync::{mpsc, oneshot},
    task::JoinHandle,
};

pub(crate) struct LocalHome {
    runtime: Option<Runtime>,
    commands: mpsc::WeakSender<Command>,
    shutdown: Option<oneshot::Sender<()>>,
    serving: JoinHandle<Result<()>>,
    #[cfg(target_os = "android")]
    system: Option<JoinHandle<std::io::Result<()>>>,
    pub(crate) port: u16,
}

impl LocalHome {
    pub(crate) fn token() -> Result<String> {
        devices::secret().map_err(|error| anyhow::anyhow!(error.message))
    }

    pub(crate) fn start(root: PathBuf, token: &str) -> Result<Self> {
        ensure!(devices::valid_secret(token), "Invalid local workspace key");
        let authorization = HeaderValue::from_str(&format!("Bearer {token}"))?;
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let (host, listener) = runtime.block_on(async {
            let mut host = Host::open(root)?;
            host.gateway = None;
            Ok::<_, anyhow::Error>((host, TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?))
        })?;
        let port = listener.local_addr()?.port();
        let (shutdown, stopped) = oneshot::channel();
        let (ready, opened) = oneshot::channel();
        // The personal workspace has no device listener and no public route.
        let serving = runtime.spawn(serve_with_client(
            listener,
            authorization,
            host,
            DeviceConnections::default(),
            async {
                let _ = stopped.await;
            },
            move |commands| {
                let _ = ready.send(commands);
            },
        ));
        Ok(Self {
            commands: runtime
                .block_on(opened)
                .context("Could not open the local workspace")?,
            runtime: Some(runtime),
            shutdown: Some(shutdown),
            serving,
            #[cfg(target_os = "android")]
            system: None,
            port,
        })
    }

    fn update(&self, gateway: Option<Gateway>) -> Result<()> {
        let commands = self
            .commands
            .upgrade()
            .context("Local workspace is closed")?;
        self.runtime
            .as_ref()
            .context("Local workspace is closed")?
            .block_on(dispatch(commands, move |host| {
                if gateway.is_none()
                    && let Some(job) = host.job.take()
                {
                    job.abort();
                    host.updates.send_replace(());
                }
                host.gateway = gateway;
                Ok(())
            }))
            .map_err(|error| anyhow::anyhow!(error.message))
    }

    pub(crate) fn model(&mut self, port: u16, bearer: &str) -> Result<()> {
        let gateway = if port == 0 {
            None
        } else {
            Some(Gateway::new_embedded_chat(port, "local".into(), bearer)?)
        };
        self.update(gateway)?;
        #[cfg(target_os = "android")]
        if let Some(previous) = self.system.take() {
            previous.abort();
        }
        Ok(())
    }

    #[cfg(target_os = "android")]
    pub(crate) fn system_model(
        &mut self,
        generate: impl Fn(String) -> Result<String> + Send + Sync + 'static,
    ) -> Result<()> {
        let runtime = self.runtime.as_ref().context("Local workspace is closed")?;
        let (gateway, task) =
            runtime.block_on(super::system_model::start("local".into(), generate))?;
        if let Err(error) = self.update(Some(gateway)) {
            task.abort();
            return Err(error);
        }
        if let Some(previous) = self.system.replace(task) {
            previous.abort();
        }
        Ok(())
    }
}

impl Drop for LocalHome {
    fn drop(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(runtime) = self.runtime.take() {
            runtime.block_on(async {
                let _ = tokio::time::timeout(Duration::from_secs(1), &mut self.serving).await;
            });
            runtime.shutdown_timeout(Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
#[test]
fn phone_starts_a_run_with_its_files_and_reopens_the_same_history() -> Result<()> {
    use axum::{Json, Router, routing::post};
    use serde_json::{Value, json};

    let root = tempfile::tempdir()?;
    let owner = LocalHome::token()?;
    let runtime = Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()?;
    let (fixture, port) = runtime.block_on(async {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let api = Router::new().route("/v1/chat/completions", post(|Json(request): Json<Value>| async move {
            let transcript = request["messages"].to_string();
            let tool = if transcript.contains("proof.md") {
                None
            } else if transcript.contains("forty-two") {
                Some(("draft_artifact", json!({"name":"proof.md", "content":"forty-two"})))
            } else {
                Some(("read_attachment", json!({"index":1})))
            };
            Json(match tool {
                Some((name, args)) => json!({"choices":[{"message":{"role":"assistant","tool_calls":[{
                    "id":format!("call_{name}"),"type":"function","function":{"name":name,"arguments":args.to_string()}
                }]},"finish_reason":"tool_calls"}]}),
                None => json!({"choices":[{"message":{"role":"assistant","content":"Saved the source note."},"finish_reason":"stop"}]}),
            })
        }));
        Ok::<_, anyhow::Error>((tokio::spawn(async move { axum::serve(listener, api).await }), port))
    })?;
    let mut home = LocalHome::start(root.path().to_owned(), &owner)?;
    let base = format!("http://127.0.0.1:{}/v1", home.port);
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    home.model(port, &"a".repeat(64))?;
    let run = runtime.block_on(async {
        assert_eq!(
            client.get(format!("{base}/tasks")).send().await?.status(),
            reqwest::StatusCode::UNAUTHORIZED
        );
        let started: Value = client
            .post(format!("{base}/runs"))
            .bearer_auth(&owner)
            .header("Idempotency-Key", "personal-run")
            .json(
                &json!({"prompt":"Read the attachment and produce a note.","generic":true,
                "attachments":[{"name":"source.txt","text":"forty-two"}]}),
            )
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let id = started["id"].as_str().context("Missing local run ID")?;
        let finished = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                let run: Value = client
                    .get(format!("{base}/runs/{id}"))
                    .bearer_auth(&owner)
                    .send()
                    .await?
                    .error_for_status()?
                    .json()
                    .await?;
                if run["status"] != "running" {
                    return Ok::<_, anyhow::Error>(run);
                }
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        })
        .await??;
        assert_eq!(finished["status"], "complete", "{finished}");
        assert_eq!(finished["artifacts"][0]["name"], "proof.md");
        assert_eq!(finished["artifacts"][0]["content"], "forty-two");
        Ok::<_, anyhow::Error>(id.to_owned())
    })?;
    drop(home);
    fixture.abort();
    let reopened = LocalHome::start(root.path().to_owned(), &owner)?;
    let saved: Value = runtime.block_on(async {
        client
            .get(format!("http://127.0.0.1:{}/v1/runs/{run}", reopened.port))
            .bearer_auth(&owner)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await
    })?;
    assert_eq!(saved["id"], run);
    assert_eq!(saved["artifacts"][0]["content"], "forty-two");
    Ok(())
}
