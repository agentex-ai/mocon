use super::{ApiError, ApiResult, Client, Host, Reply, dispatch, ok, relay};
use crate::store::EdgeAuditAction;
use anyhow::Context;
use axum::{
    Extension, Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, MatchedPath, Path, Request, State},
    http::{HeaderValue, Method, StatusCode, header, uri::Authority},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{StreamExt, stream};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::watch;

#[derive(Clone)]
pub(super) struct Access {
    pub owner: HeaderValue,
    pub client: Client,
    pub device_authority: Option<Authority>,
    pub advertise_relay: bool,
    pub advertise_lan: bool,
}

#[derive(Clone)]
pub(super) struct Session {
    pub id: String,
    revoked: watch::Receiver<()>,
}

impl Session {
    pub(super) fn require_current(&self) -> ApiResult<()> {
        if self.revoked.has_changed().is_err() {
            return Err(unauthorized());
        }
        Ok(())
    }

    #[cfg(feature = "webrtc")]
    pub(super) async fn revoked(&mut self) {
        let _ = self.revoked.changed().await;
    }
}

pub(super) fn require_current(device: Option<Extension<Session>>) -> ApiResult<()> {
    if let Some(Extension(session)) = device {
        session.require_current()?;
    }
    Ok(())
}

pub(super) fn routes() -> Router<Client> {
    Router::new()
        .route("/v1/devices", get(list))
        .route("/v1/devices/invite", post(invite))
        .route("/v1/devices/{id}", delete(revoke))
        .route("/v1/pair", post(pair).layer(DefaultBodyLimit::max(1024)))
}

pub(super) async fn authorize(access: Access, mut request: Request, next: Next) -> Response {
    let path = request
        .extensions()
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);
    if path == Some("/v1/pair") && request.method() == Method::POST {
        return next.run(request).await;
    }
    let auth = request.headers().get(header::AUTHORIZATION);
    if auth.is_some_and(|value| bool::from(value.as_bytes().ct_eq(access.owner.as_bytes()))) {
        if access.device_authority.is_some() {
            return ApiError::new(StatusCode::FORBIDDEN, "设备入口只接受配对设备").into_response();
        }
        if path.is_some_and(|path| {
            path.starts_with("/v1/worker/")
                || path == "/v1/resources"
                || path.starts_with("/v1/resources/")
                || matches!(
                    path,
                    "/v1/camera/requests"
                        | "/v1/capture/requests"
                        | "/v1/notifications/apns"
                        | "/v1/notifications/fcm"
                        | "/v1/runs/{id}/camera/{request}/photo"
                        | "/v1/runs/{id}/microphone/{request}/recording"
                )
        }) {
            return ApiError::new(StatusCode::FORBIDDEN, "该接口必须使用已配对设备密钥")
                .into_response();
        }
        return next.run(request).await;
    }
    let Some(digest) = auth
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .and_then(secret_digest)
    else {
        return unauthorized().into_response();
    };
    let advertise_relay = access.advertise_relay;
    let advertise_lan = access.advertise_lan;
    let result = dispatch(access.client, move |host| {
        let session = host.device_session(&digest)?;
        let relay = if advertise_relay {
            host.relay_site.clone().or_else(|| host.mesh_site.clone())
        } else {
            None
        };
        let lan = if advertise_lan {
            host.lan_site.as_ref().map(super::lan::Site::remote)
        } else {
            None
        };
        Ok(session.map(|session| (session, relay, lan)))
    })
    .await;
    let (session, relay, lan) = match result {
        Ok(Some(paired)) => paired,
        Ok(None) => return unauthorized().into_response(),
        Err(error) => return error.into_response(),
    };
    if !device_route(request.method(), path) {
        return ApiError::new(StatusCode::FORBIDDEN, "该接口需要家庭节点管理员密钥")
            .into_response();
    }
    let mut revoked = session.revoked.clone();
    request.extensions_mut().insert(session);
    let response = tokio::select! {
        biased;
        _ = revoked.changed() => return unauthorized().into_response(),
        response = next.run(request) => response,
    };
    let (mut parts, body) = response.into_parts();
    if parts.status.is_success() {
        for (site, url_header, pin_header) in [
            (relay, relay::URL_HEADER, relay::PIN_HEADER),
            (lan, super::lan::URL_HEADER, super::lan::PIN_HEADER),
        ] {
            if let Some(site) = site
                && let (Ok(url), Ok(pin)) = (
                    HeaderValue::from_str(site.url.as_str()),
                    HeaderValue::from_str(&site.fingerprint),
                )
            {
                parts.headers.insert(url_header, url);
                parts.headers.insert(pin_header, pin);
            }
        }
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    let stream = stream::unfold(
        (body.into_data_stream(), revoked),
        |(mut body, mut revoked)| async move {
            tokio::select! {
                biased;
                _ = revoked.changed() => None,
                chunk = body.next() => chunk.map(|chunk| (chunk, (body, revoked))),
            }
        },
    );
    Response::from_parts(parts, Body::from_stream(stream))
}

fn device_route(method: &Method, path: Option<&str>) -> bool {
    #[cfg(feature = "webrtc")]
    if path == Some("/v1/rtc") && matches!(*method, Method::GET | Method::POST) {
        return true;
    }
    matches!(
        (method, path),
        (
            &Method::GET,
            Some(
                "/v1/capabilities"
                    | "/v1/node-health"
                    | "/v1/sync"
                    | "/v1/tasks"
                    | "/v1/tasks/{id}"
                    | "/v1/tasks/{id}/outline"
                    | "/v1/artifacts"
                    | "/v1/runs/{id}"
                    | "/v1/runs/{id}/events"
                    | "/v1/runs/{id}/diagnostics"
                    | "/v1/workflows/{id}/runs"
                    | "/v1/skill-review/candidates"
                    | "/v1/reflection/candidates"
                    | "/v1/runtime/metrics"
                    | "/v1/companion/sessions"
                    | "/v1/companion/sessions/{id}"
                    | "/v1/companion/sessions/{id}/events"
                    | "/v1/companion/alerts"
                    | "/v1/runs/{id}/artifacts/{number}"
                    | "/v1/runs/{id}/artifacts/{number}/project-state"
                    | "/v1/runs/{id}/source"
                    | "/v1/library/source"
                    | "/v1/prepared"
                    | "/v1/notifications/inbox"
                    | "/v1/notifications/events"
                    | "/v1/knowledge"
                    | "/v1/knowledge/{id}"
                    | "/v1/memories"
                    | "/v1/memories/candidates"
                    | "/v1/upload-sessions/{id}"
                    | "/v1/schedules"
                    | "/v1/schedules/{id}"
                    | "/v1/schedules/{id}/runs"
                    | "/v1/resources"
                    | "/v1/resources/recipients"
                    | "/v1/workers"
                    | "/v1/camera/requests"
                    | "/v1/capture/requests"
            )
        ) | (
            &Method::POST,
            Some(
                "/v1/workflow-recommendation"
                    | "/v1/notifications/apns"
                    | "/v1/notifications/fcm"
                    | "/v1/library/search"
                    | "/v1/tasks/{id}/library/site"
                    | "/v1/prepared/{id}/{version}/run"
                    | "/v1/knowledge/{id}/ask"
                    | "/v1/runs"
                    | "/v1/upload-sessions"
                    | "/v1/upload-sessions/{id}/complete"
                    | "/v1/schedules"
                    | "/v1/schedules/preview"
                    | "/v1/schedules/{id}/runs"
                    | "/v1/runs/{id}/{action}"
                    | "/v1/runs/{id}/answer"
                    | "/v1/runs/{id}/branch"
                    | "/v1/runs/{id}/handoff"
                    | "/v1/runs/{id}/verify-patch"
                    | "/v1/runs/{id}/camera/{request}/photo"
                    | "/v1/runs/{id}/camera/{request}/cancel"
                    | "/v1/runs/{id}/microphone/{request}/recording"
                    | "/v1/runs/{id}/microphone/{request}/cancel"
                    | "/v1/worker/poll"
                    | "/v1/worker/lease"
                    | "/v1/worker/offline"
                    | "/v1/worker/wiki"
                    | "/v1/worker/web"
                    | "/v1/worker/browser-session"
                    | "/v1/worker/history-artifact"
                    | "/v1/worker/consultation"
                    | "/v1/worker/verify-patch"
                    | "/v1/worker/commit/{id}"
                    | "/v1/wiki/{id}/search"
                    | "/v1/resources/offer"
            )
        ) | (&Method::PUT, Some("/v1/resources/{id}/delivery/{ticket}"))
            | (
                &Method::PUT,
                Some(
                    "/v1/knowledge/{id}"
                        | "/v1/knowledge/{id}/{revision}/resolution"
                        | "/v1/runs/{id}/knowledge"
                        | "/v1/runs/{id}/memory/{line}"
                        | "/v1/runs/{id}/artifacts/{number}/project-state"
                )
            )
            | (
                &Method::DELETE,
                Some("/v1/resources/{id}" | "/v1/memories/{id}/{revision}")
            )
            | (
                &Method::PATCH | &Method::DELETE,
                Some("/v1/upload-sessions/{id}")
            )
            | (&Method::PATCH, Some("/v1/tasks/{id}"))
            | (&Method::PATCH | &Method::DELETE, Some("/v1/schedules/{id}"))
    )
}

fn unauthorized() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "缺少有效的边缘端或设备密钥")
}

pub(super) fn secret() -> ApiResult<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|error| anyhow::anyhow!("无法生成设备密钥：{error}"))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub(super) fn valid_secret(secret: &str) -> bool {
    secret.len() == 43
        && secret
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

fn secret_digest(secret: &str) -> Option<[u8; 32]> {
    valid_secret(secret).then(|| Sha256::digest(secret.as_bytes()).into())
}

async fn list(State(client): State<Client>) -> Reply {
    dispatch(client, |host| {
        ok(json!({"devices": host.history.edge_devices()?}))
    })
    .await
}

async fn invite(State(client): State<Client>) -> Reply {
    dispatch(client, move |host| {
        let (code, expires_at) = host.new_device_invite()?;
        let mut invite = json!({"code": code, "expires_at": expires_at});
        if let Some(site) = &host.lan_site {
            invite["lan"] = serde_json::to_value(site).context("无法编码局域网入口")?;
        }
        if let Some(site) = &host.relay_site {
            invite["relay"] = serde_json::to_value(site).context("无法编码中继入口")?;
        }
        if let Some(site) = &host.mesh_site {
            invite["mesh"] = serde_json::to_value(site).context("无法编码组网入口")?;
        }
        Ok((StatusCode::CREATED, Json(invite)))
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pair {
    code: String,
    name: String,
}

async fn pair(State(client): State<Client>, Json(request): Json<Pair>) -> Reply {
    let name = request.name.trim();
    if !(1..=64).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(ApiError::bad("设备名称须为 1–64 个字符，且不能换行"));
    }
    let name = name.to_owned();
    let invite = secret_digest(&request.code).ok_or_else(|| ApiError::bad("配对邀请码无效"))?;
    let token = secret()?;
    let digest = secret_digest(&token).context("设备密钥无效")?;
    dispatch(client, move |host| {
        let device = host
            .history
            .edge_pair(&invite, &name, &digest)?
            .ok_or_else(|| ApiError::conflict("配对邀请已失效或已达设备上限"))?;
        host.record_audit(EdgeAuditAction::Paired, Some((&device.id, &device.name)));
        Ok((
            StatusCode::CREATED,
            Json(json!({"device": device, "token": token})),
        ))
    })
    .await
}

async fn revoke(State(client): State<Client>, Path(id): Path<String>) -> Reply {
    dispatch(client, move |host| {
        let Some(name) = host.history.revoke_edge_device(&id)? else {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "找不到这台设备"));
        };
        host.device_sessions.remove(&id);
        host.drop_worker(&id);
        host.file_shares.retain(|_, share| !share.involves(&id));
        host.record_audit(EdgeAuditAction::Revoked, Some((&id, &name)));
        ok(json!({"revoked": id}))
    })
    .await
}

impl Host {
    pub(super) fn new_device_invite(&mut self) -> ApiResult<(String, i64)> {
        let code = secret()?;
        let digest = secret_digest(&code).context("邀请密钥无效")?;
        let expires_at = self
            .history
            .edge_invite(&digest)?
            .ok_or_else(|| ApiError::conflict("未使用的配对邀请已达上限"))?;
        Ok((code, expires_at))
    }

    fn device_session(&mut self, digest: &[u8]) -> ApiResult<Option<Session>> {
        let device = self.history.edge_device(digest)?;
        Ok(device.map(|id| Session {
            id: id.clone(),
            revoked: self
                .device_sessions
                .entry(id)
                .or_insert_with(|| watch::Sender::new(()))
                .subscribe(),
        }))
    }
}
