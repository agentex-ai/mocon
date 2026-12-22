use super::{ApiError, ApiResult, Client, Host, devices, dispatch};
use crate::{
    plugins::{lut, wiki},
    run::{DocumentFormat, attachment_citation, project_citation, web_citation},
    store::{ConversationReference, History, MemoryRef, Record},
};
use anyhow::{Context, Result};
use axum::{
    Extension, Json,
    body::{Body, Bytes},
    extract::{Path, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::ops::Range;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Source {
    #[serde(rename = "ref")]
    reference: String,
    #[serde(default)]
    file: bool,
    #[serde(default)]
    text: bool,
}

fn missing() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "引用不可用或来源授权已撤销")
}

struct FileRequest<'a> {
    method: Method,
    headers: &'a HeaderMap,
}

impl FileRequest<'_> {
    fn download(
        self,
        name: &str,
        fallback: &str,
        mime: &'static str,
        bytes: &[u8],
    ) -> ApiResult<Response> {
        let digest = format!("{:x}", Sha256::digest(bytes));
        let mut response = self.respond(mime, &digest, bytes.len(), |range| {
            Ok(Bytes::copy_from_slice(&bytes[range]))
        })?;
        let name = url::form_urlencoded::byte_serialize(name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        response.headers_mut().insert(
            header::CONTENT_DISPOSITION,
            HeaderValue::from_str(&format!(
                "attachment; filename=\"{fallback}\"; filename*=UTF-8''{name}"
            ))
            .context("无法设置产物文件名")?,
        );
        Ok(response)
    }

    fn respond(
        self,
        mime: &'static str,
        digest: &str,
        len: usize,
        read: impl FnOnce(Range<usize>) -> Result<Bytes>,
    ) -> ApiResult<Response> {
        let etag = format!("\"{digest}\"");
        let mut validators = self.headers.get_all(header::IF_RANGE).iter();
        let matches = validators
            .next()
            .is_none_or(|value| value.as_bytes() == etag.as_bytes() && validators.next().is_none());
        let mut requested = self.headers.get_all(header::RANGE).iter();
        let range = requested
            .next()
            .filter(|_| self.method == Method::GET && matches && requested.next().is_none())
            .and_then(|value| byte_range(value.to_str().ok()?, len));
        let mut response = axum::http::Response::builder()
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::ETAG, etag)
            .header(header::CONTENT_TYPE, mime)
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff");
        let selected = match range {
            Some(range) if range.is_empty() => {
                return Ok(response
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{len}"))
                    .header(header::CONTENT_LENGTH, HeaderValue::from(0usize))
                    .body(Body::empty())
                    .context("无法返回字节范围错误")?);
            }
            Some(range) => {
                response = response.status(StatusCode::PARTIAL_CONTENT).header(
                    header::CONTENT_RANGE,
                    format!("bytes {}-{}/{len}", range.start, range.end - 1),
                );
                range
            }
            None => 0..len,
        };
        response = response.header(header::CONTENT_LENGTH, HeaderValue::from(selected.len()));
        let body = if self.method == Method::HEAD {
            Body::empty()
        } else {
            Body::from(read(selected)?)
        };
        Ok(response.body(body).context("无法返回预览副本")?)
    }
}

fn byte_range(header: &str, len: usize) -> Option<Range<usize>> {
    let (unit, value) = header.split_once('=')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (first, last) = value.split_once('-')?;
    let number = |digits: &str| {
        (!digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse::<usize>().unwrap_or(usize::MAX))
    };
    if first.is_empty() {
        return Some(len.saturating_sub(number(last)?)..len);
    }
    let start = number(first)?;
    let end = if last.is_empty() {
        len
    } else {
        number(last)?.saturating_add(1).min(len)
    };
    Some(start..end)
}

pub(super) async fn library(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Query(source): Query<Source>,
    method: Method,
    headers: HeaderMap,
) -> ApiResult<Response> {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        host.require_library()?;
        if source.text {
            return Err(ApiError::bad("附件正文入口适用于运行中的附件引用"));
        }
        let reference = library_reference(&source.reference)?;
        let record = library_record(&host.history, reference)?;
        let file = source.file.then_some(FileRequest {
            method,
            headers: &headers,
        });
        attachment(host, &record, reference.index, reference.line, file)
    })
    .await
}

fn library_reference(citation: &str) -> ApiResult<local_search::Reference> {
    local_search::Reference::parse(citation)
        .ok_or_else(|| ApiError::bad("无法识别资料库原文引用格式"))
}

fn library_record(history: &History, reference: local_search::Reference) -> ApiResult<Record> {
    if !history.library_granted(reference.record)? {
        return Err(missing());
    }
    Ok(history.turn(reference.record)?)
}

pub(super) fn library_line_value(
    history: &History,
    reference: local_search::Reference,
) -> ApiResult<Value> {
    let record = library_record(history, reference)?;
    attachment_value(history, &record, reference.index, reference.line)
}

pub(super) async fn library_line(
    client: Client,
    device: Option<Extension<devices::Session>>,
    citation: String,
) -> ApiResult<Value> {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        host.require_library()?;
        library_line_value(&host.history, library_reference(&citation)?)
    })
    .await
}

pub(super) async fn get(
    State(client): State<Client>,
    device: Option<Extension<devices::Session>>,
    Path(id): Path<String>,
    Query(source): Query<Source>,
    method: Method,
    headers: HeaderMap,
) -> ApiResult<Response> {
    dispatch(client, move |host| {
        devices::require_current(device)?;
        let run = host.run(&id)?;
        if source.text {
            if source.file {
                return Err(ApiError::bad("请选择附件正文或原件"));
            }
            let (index, _) = attachment_citation(&source.reference)
                .filter(|(_, line)| *line == 0)
                .ok_or_else(|| ApiError::bad("附件正文需使用该运行的附件编号及首行引用"))?;
            run.record.turn.attachments.get(index).ok_or_else(missing)?;
            let text = host
                .history
                .attachment_text(run.record.id, index)?
                .ok_or_else(missing)?;
            let digest = format!("{:x}", Sha256::digest(text.as_bytes()));
            let data = Bytes::from(text);
            return FileRequest {
                method,
                headers: &headers,
            }
            .respond("text/plain; charset=utf-8", &digest, data.len(), |range| {
                Ok(data.slice(range))
            });
        }
        if let Some(reference) = ConversationReference::parse(&source.reference) {
            if source.file
                || !host
                    .history
                    .prior_conversation_turn(run.record.id, reference.record)?
            {
                return Err(missing());
            }
            let hit = run
                .record
                .turn
                .conversation_hit(reference)
                .ok_or_else(missing)?;
            let source_run_id = host
                .history
                .edge_run_id(reference.record)?
                .ok_or_else(missing)?;
            return Ok(Json(json!({
                "name": reference.title(),
                "source_run_id": source_run_id,
                "role": reference.role(),
                "line": reference.line,
                "text": hit.text,
                "truncated": hit.truncated,
                "format": "text",
                "location": null,
                "preview": false,
            }))
            .into_response());
        }
        if let Some(reference) = MemoryRef::parse(&source.reference) {
            let scope = run
                .record
                .turn
                .workflow_id
                .as_deref()
                .filter(|id| host.memory_scope(id))
                .ok_or_else(missing)?;
            if source.file
                || !run
                    .record
                    .turn
                    .checkpoint
                    .as_ref()
                    .is_some_and(|point| point.knows_memory(reference))
            {
                return Err(missing());
            }
            let memory = host
                .history
                .memory(reference)?
                .filter(|note| note.workflow == scope)
                .ok_or_else(missing)?;
            let reply = host.history.turn(memory.turn)?.turn.reply;
            let line = memory.line;
            let range = local_search::line_range(&reply, line.checked_sub(1).ok_or_else(missing)?)
                .ok_or_else(missing)?;
            let excerpt: String = reply[range.clone()].chars().take(2048).collect();
            return Ok(Json(json!({
                "name": memory.title,
                "source_run_id": host.history.edge_run_id(memory.turn)?,
                "line": line,
                "text": excerpt,
                "truncated": excerpt.len() < range.len(),
                "format": "text",
                "location": null,
                "preview": false,
            }))
            .into_response());
        }
        if let Some(reference) = project_citation(&source.reference) {
            let (pack, file) = run
                .record
                .turn
                .project_source(&reference)
                .ok_or_else(missing)?;
            let line_text = &file.text
                [local_search::line_range(&file.text, reference.line).ok_or_else(missing)?];
            if source.file {
                return FileRequest {
                    method,
                    headers: &headers,
                }
                .respond(
                    "text/plain; charset=utf-8",
                    &file.sha256,
                    file.text.len(),
                    |range| Ok(Bytes::copy_from_slice(&file.text.as_bytes()[range])),
                );
            }
            let excerpt: String = line_text.chars().take(2048).collect();
            return Ok(Json(json!({
                "name": file.name,
                "project_id": pack.id,
                "revision": pack.revision,
                "sha256": file.sha256,
                "line": reference.line + 1,
                "text": excerpt,
                "truncated": excerpt.len() < line_text.len(),
                "format": "text",
                "location": null,
                "preview": true,
            }))
            .into_response());
        }
        if let Some(reference) = wiki::Reference::parse(&source.reference) {
            let (_, article) = run.record.turn.wiki_source(&reference.sha256).ok_or_else(missing)?;
            let line = local_search::line_range(&article.text, reference.line).ok_or_else(missing)?;
            if source.file {
                return FileRequest { method, headers: &headers }.respond(
                    "text/plain; charset=utf-8", &article.sha256, article.text.len(),
                    |range| Ok(Bytes::copy_from_slice(&article.text.as_bytes()[range])),
                );
            }
            let excerpt: String = article.text[line.clone()].chars().take(2048).collect();
            return Ok(Json(json!({
                "name": article.title, "book": article.book, "edition": article.edition,
                "path": article.path, "sha256": article.sha256, "line": reference.line + 1,
                "text": excerpt, "truncated": excerpt.len() < line.len(),
                "article_truncated": article.truncated, "format": "text", "location": null, "preview": true,
            })).into_response());
        }
        if let Some(reference) = web_citation(&source.reference) {
            let page = run.record.turn.web_source(&reference).ok_or_else(missing)?;
            let text = page["text"].as_str().ok_or_else(missing)?;
            let range = local_search::line_range(text, reference.line).ok_or_else(missing)?;
            if source.file {
                return FileRequest { method, headers: &headers }.respond(
                    "text/plain; charset=utf-8", &reference.sha256, text.len(),
                    |range| Ok(Bytes::copy_from_slice(&text.as_bytes()[range])),
                );
            }
            let excerpt: String = text[range.clone()].chars().take(2048).collect();
            let url = page["url"].as_str().ok_or_else(missing)?;
            let title = page["title"].as_str().filter(|name| !name.is_empty()).unwrap_or(url);
            return Ok(Json(json!({
                "name": title, "url": url, "sha256": reference.sha256,
                "line": reference.line + 1, "text": excerpt,
                "truncated": excerpt.len() < range.len(), "page_truncated": page["truncated"],
                "format": "text", "location": null, "preview": true,
            })).into_response());
        }
        let (record, index, line) =
            if let Some((index, line)) = attachment_citation(&source.reference) {
                if source.file && line == 0 && run.record.turn.images.contains(&index) {
                    let data = host.history.image(run.record.id, index)?;
                    let mime = match image::guess_format(&data) {
                        Ok(image::ImageFormat::Png) => "image/png",
                        Ok(image::ImageFormat::Jpeg) => "image/jpeg",
                        _ => return Err(missing()),
                    };
                    let digest = format!("{:x}", Sha256::digest(&data));
                    let data = Bytes::from(data);
                    return FileRequest {
                        method,
                        headers: &headers,
                    }
                    .respond(mime, &digest, data.len(), |range| Ok(data.slice(range)));
                }
                (run.record, index, line)
            } else if let Some(reference) = local_search::Reference::parse(&source.reference) {
                if !run
                    .record
                    .turn
                    .checkpoint
                    .as_ref()
                    .is_some_and(|checkpoint| checkpoint.knows_library_source(reference))
                    || !host.history.library_granted(reference.record)?
                {
                    return Err(missing());
                }
                (
                    host.history.turn(reference.record)?,
                    reference.index,
                    reference.line,
                )
            } else {
                return Err(ApiError::bad("无法识别 Mocon 原文引用格式"));
            };
        let file = source.file.then_some(FileRequest {
            method,
            headers: &headers,
        });
        attachment(host, &record, index, line, file)
    })
    .await
}

#[derive(Deserialize)]
pub(super) struct ArtifactPreview {
    #[serde(default)]
    text: bool,
}

fn project_store(
    host: &Host,
    id: &str,
    number: usize,
) -> ApiResult<crate::plugins::software::state::Store> {
    let index = number.checked_sub(1).ok_or_else(missing)?;
    let run = host.run(id)?;
    if !matches!(run.record.turn.status, crate::run::RunStatus::Complete) {
        return Err(ApiError::conflict("项目尚未完成交付"));
    }
    let artifact = run.record.turn.artifacts.get(index).ok_or_else(missing)?;
    let source = crate::plugins::software::saved_source(&artifact.name, &artifact.content)
        .ok_or_else(missing)?;
    crate::plugins::software::state::Store::for_source(&host.root, source)?.ok_or_else(missing)
}

pub(super) async fn read_project_state(
    State(client): State<Client>,
    device: Option<axum::Extension<super::devices::Session>>,
    Path((id, number)): Path<(String, usize)>,
) -> ApiResult<Response> {
    dispatch(client, move |host| {
        super::devices::require_current(device)?;
        let snapshot = project_store(host, &id, number)?.read()?;
        Ok(crate::plugins::software::host::snapshot_response(
            StatusCode::OK,
            snapshot,
        ))
    })
    .await
}

pub(super) async fn write_project_state(
    State(client): State<Client>,
    device: Option<axum::Extension<super::devices::Session>>,
    Path((id, number)): Path<(String, usize)>,
    Json(snapshot): Json<crate::plugins::software::state::Snapshot>,
) -> ApiResult<Response> {
    let data = snapshot
        .update_data()
        .map_err(|(status, message)| ApiError::new(status, message))?;
    dispatch(client, move |host| {
        super::devices::require_current(device)?;
        let (status, snapshot) = project_store(host, &id, number)?.update(snapshot, &data)?;
        Ok(crate::plugins::software::host::snapshot_response(
            status, snapshot,
        ))
    })
    .await
}

pub(super) async fn artifact_file(
    State(client): State<Client>,
    Path((id, number)): Path<(String, usize)>,
    Query(preview): Query<ArtifactPreview>,
    method: Method,
    headers: HeaderMap,
) -> ApiResult<Response> {
    dispatch(client, move |host| {
        let index = number.checked_sub(1).ok_or_else(missing)?;
        let run = host.run(&id)?;
        let artifact = run.record.turn.artifacts.get(index).ok_or_else(missing)?;
        if preview.text {
            if artifact.document.is_none() {
                return Err(missing());
            }
            return Ok(Json(json!({ "text": artifact.plain_content()? })).into_response());
        }
        let request = FileRequest {
            method,
            headers: &headers,
        };
        if let Some(content) = crate::plugins::calendar_event::file_content(artifact) {
            return request.download(
                &artifact.name,
                "event.ics",
                "text/calendar; charset=utf-8",
                content.as_bytes(),
            );
        }
        if let Some(content) = crate::plugins::cad_plate::file_content(artifact) {
            return request.download(
                &artifact.name,
                "plate.dxf",
                "image/vnd.dxf",
                content.as_bytes(),
            );
        }
        if let Some(content) = crate::plugins::pcb_board::file_content(artifact) {
            return request.download(
                &artifact.name,
                "board.kicad_pcb",
                "application/octet-stream",
                content.as_bytes(),
            );
        }
        if matches!(
            artifact.name.as_str(),
            crate::plugins::native_file::TEXT_RESULT | crate::plugins::pdf_forms::FIELD_CATALOG
        ) && let Some(content) = artifact.text_file()
        {
            return request.download(
                &artifact.name,
                &artifact.name,
                "text/plain; charset=utf-8",
                content.as_bytes(),
            );
        }
        if artifact.name == deep_analysis::SUMMARY_FILE
            && let Some(content) = artifact.text_file()
        {
            return request.download(
                &artifact.name,
                "checked-summary.md",
                "text/markdown; charset=utf-8",
                content.as_bytes(),
            );
        }
        if let Some(source) = artifact.analysis_report_source() {
            return request.download(
                &artifact.name,
                "analysis-report.html",
                "text/html; charset=utf-8",
                deep_analysis::report_html(source)?.as_bytes(),
            );
        }
        if artifact.name.starts_with("patch-test-")
            && artifact.name.ends_with(".txt")
            && let Some(content) = artifact.text_file()
        {
            return request.download(
                &artifact.name,
                "patch-test.txt",
                "text/plain; charset=utf-8",
                content.as_bytes(),
            );
        }
        if artifact.name.starts_with("patch-writeback-")
            && artifact.name.ends_with(".json")
            && let Some(content) = artifact.text_file()
        {
            return request.download(
                &artifact.name,
                "patch-writeback.json",
                "application/json; charset=utf-8",
                content.as_bytes(),
            );
        }
        if let Some(title) = crate::plugins::library_site::file_title(artifact) {
            let html = crate::plugins::library_site::file_html(
                title,
                &run.record.turn.attachments,
                |attachment, name| {
                    host.history
                        .text_attachment(run.record.id, attachment, name)
                },
            )?;
            return request.download(
                &artifact.name,
                "knowledge.html",
                "text/html; charset=utf-8",
                html.as_bytes(),
            );
        }
        if let Some(source) =
            crate::plugins::software::saved_source(&artifact.name, &artifact.content)
        {
            return request.download(
                &artifact.name,
                "web-project.zip",
                "application/zip",
                &crate::plugins::software::archive(source)?,
            );
        }
        if let Some(content) = crate::plugins::screenplay::file_content(artifact) {
            return request.download(
                &artifact.name,
                "screenplay.fountain",
                "text/plain; charset=utf-8",
                content.as_bytes(),
            );
        }
        if let Some(content) = crate::plugins::investment_review::file_content(artifact) {
            return request.download(
                &artifact.name,
                "investment.csv",
                "text/csv; charset=utf-8",
                content.as_bytes(),
            );
        }
        let file = lut::file_content(artifact)
            .map(|content| (content, "filter.cube"))
            .or_else(|| artifact.software_source());
        if let Some((content, filename)) = file {
            return request.download(
                &artifact.name,
                filename,
                "application/octet-stream",
                content.as_bytes(),
            );
        }
        if let Some(document) = artifact.document(
            |attachment| host.history.document(run.record.id, attachment),
            |attachment| host.history.image(run.record.id, attachment),
        )? {
            return request.download(
                &artifact.name,
                &format!("document.{}", document.format.extension()),
                document.format.mime(),
                &document.bytes,
            );
        }
        let media = artifact.binary().ok_or_else(missing)?;
        let mime = match (artifact.video.is_some(), media.mime.as_str()) {
            (false, "application/pdf") if artifact.pdf().is_some() => "application/pdf",
            (false, "image/png") => "image/png",
            (false, "image/jpeg") => "image/jpeg",
            (true, crate::plugins::video::MIME) => crate::plugins::video::MIME,
            _ => return Err(missing()),
        };
        request.respond(mime, &media.sha256, media.length, |range| {
            Ok(Bytes::from(host.history.artifact_blob(
                run.record.id,
                index,
                range,
            )?))
        })
    })
    .await
}

fn attachment(
    host: &super::Host,
    record: &Record,
    index: usize,
    line: usize,
    file: Option<FileRequest<'_>>,
) -> ApiResult<Response> {
    if let Some(file) = file {
        if !record.turn.documents.contains(&index) {
            return Err(ApiError::new(StatusCode::NOT_FOUND, "原件预览副本不可用"));
        }
        if line != 0 {
            attachment_value(&host.history, record, index, line)?;
        }
        let (format, digest, data) = host.history.document_preview(record.id, index)?;
        return file.respond(format.mime(), &digest, data.len(), |range| {
            let mut bytes = vec![0; range.len()];
            data.read_at_exact(&mut bytes, range.start)?;
            Ok(Bytes::from(bytes))
        });
    }
    Ok(Json(attachment_value(&host.history, record, index, line)?).into_response())
}

fn attachment_value(
    history: &History,
    record: &Record,
    index: usize,
    line: usize,
) -> ApiResult<Value> {
    let name = record.turn.attachments.get(index).ok_or_else(missing)?;
    let (text, format) = history
        .attachment_source(record.id, index)?
        .ok_or_else(missing)?;
    let line_text = &text[local_search::line_range(&text, line).ok_or_else(missing)?];
    let excerpt: String = line_text.chars().take(2048).collect();
    Ok(json!({
        "name": name,
        "attachment": index + 1,
        "line": line + 1,
        "text": excerpt,
        "truncated": excerpt.len() < line_text.len(),
        "format": format.map(DocumentFormat::extension),
        "location": format.and_then(|format| format.source_location(line_text)),
        "preview": record.turn.documents.contains(&index),
    }))
}
