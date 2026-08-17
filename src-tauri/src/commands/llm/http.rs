use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{RequestBuilder, Response};
use serde::de::DeserializeOwned;
use tauri::ipc::Channel;

use super::error::LlmError;
use super::protocol::{ChatResponse, PullLine, StreamChunk};
use super::types::PullProgress;

pub(super) const PING_TIMEOUT: Duration = Duration::from_secs(2);
pub(super) const CHAT_TIMEOUT: Duration = Duration::from_secs(90);
pub(super) const PULL_TIMEOUT: Duration = Duration::from_secs(60 * 60);
pub(super) const SHOW_TIMEOUT: Duration = Duration::from_secs(5);
pub(super) const DELETE_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) fn with_auth(request: RequestBuilder, key: &str) -> RequestBuilder {
    let key = key.trim();
    if key.is_empty() {
        request
    } else {
        request.bearer_auth(key)
    }
}

pub(super) async fn send(
    request: RequestBuilder,
    action: &str,
    base: &str,
) -> Result<Response, LlmError> {
    request
        .send()
        .await
        .map_err(|err| map_reqwest(err, action, base))
}

pub(super) async fn json_ok<T: DeserializeOwned>(response: Response) -> Result<T, LlmError> {
    let body = read_body(response).await?;
    serde_json::from_str(&body).map_err(|err| LlmError::other(err.to_string()))
}

pub(super) async fn read_body(response: Response) -> Result<String, LlmError> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| LlmError::other(err.to_string()))?;
    if status.is_success() {
        Ok(body)
    } else {
        Err(parse_api_error(status.as_u16(), &body))
    }
}

pub(super) async fn each_line(
    response: Response,
    mut cancelled: impl FnMut() -> Result<(), LlmError>,
    mut on_line: impl FnMut(&str) -> Result<(), LlmError>,
    action: &str,
    base: &str,
) -> Result<(), LlmError> {
    let mut stream = response.bytes_stream();
    let mut buffer = String::new();
    while let Some(item) = stream.next().await {
        cancelled()?;
        let bytes = item.map_err(|err| map_reqwest(err, action, base))?;
        buffer.push_str(&String::from_utf8_lossy(&bytes));
        while let Some(idx) = buffer.find('\n') {
            cancelled()?;
            let line = buffer[..idx].trim().to_string();
            buffer.drain(..=idx);
            if !line.is_empty() {
                on_line(&line)?;
            }
        }
    }
    let rest = buffer.trim();
    if !rest.is_empty() {
        on_line(rest)?;
    }
    Ok(())
}

pub(super) async fn ensure_stream(response: Response) -> Result<Response, LlmError> {
    if response.status().is_success() {
        return Ok(response);
    }
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|err| LlmError::other(err.to_string()))?;
    Err(parse_api_error(status.as_u16(), &body))
}

pub(super) fn consume_sse_line(
    line: &str,
    full: &mut String,
    model_name: &mut String,
    on_chunk: &Channel<String>,
) -> Result<(), LlmError> {
    let Some(data) = line.strip_prefix("data:") else {
        return Ok(());
    };
    let data = data.trim();
    if data.is_empty() || data == "[DONE]" {
        return Ok(());
    }

    let parsed: StreamChunk =
        serde_json::from_str(data).map_err(|err| LlmError::other(err.to_string()))?;
    if let Some(error) = parsed.error {
        return Err(LlmError::http(500, &error.as_text()));
    }
    if let Some(model) = parsed.model.filter(|value| !value.is_empty()) {
        *model_name = model;
    }
    let Some(text) = parsed
        .choices
        .first()
        .and_then(|choice| choice.delta.as_ref())
        .and_then(|delta| delta.content.as_ref())
        .filter(|content| !content.is_empty())
    else {
        return Ok(());
    };

    full.push_str(text);
    on_chunk
        .send(text.clone())
        .map_err(|err| LlmError::other(err.to_string()))?;
    Ok(())
}

pub(super) fn consume_pull_line(
    line: &str,
    on_progress: &Channel<PullProgress>,
) -> Result<(), LlmError> {
    let parsed: PullLine =
        serde_json::from_str(line).map_err(|err| LlmError::other(err.to_string()))?;
    if let Some(error) = parsed.error.filter(|value| !value.is_empty()) {
        return Err(LlmError::http(500, &error));
    }
    on_progress
        .send(PullProgress {
            status: parsed.status.unwrap_or_else(|| "baixando".into()),
            completed: parsed.completed,
            total: parsed.total,
            done: false,
        })
        .map_err(|err| LlmError::other(err.to_string()))?;
    Ok(())
}

fn map_reqwest(err: reqwest::Error, action: &str, base_url: &str) -> LlmError {
    if err.is_timeout() {
        LlmError::timeout(action)
    } else if err.is_connect() {
        LlmError::offline(base_url)
    } else {
        LlmError::other(err.without_url().to_string())
    }
}

fn parse_api_error(status: u16, body: &str) -> LlmError {
    if let Ok(parsed) = serde_json::from_str::<ChatResponse>(body) {
        if let Some(error) = parsed.error {
            return LlmError::http(status, &error.as_text());
        }
    }
    LlmError::http(status, body)
}
