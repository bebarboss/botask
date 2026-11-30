//! OpenAI-compatible client for the organisation's LiteLLM gateway.
//!
//! * `/v1/chat/completions` with tool calling + streaming (SSE)
//! * base URL accepted with or without a trailing `/v1`
//! * 429 → returned with its `Retry-After` (the app's per-minute quota flow waits and resends)
//! * gateway down (unreachable / 5xx / timeout / broken stream) → *pause*: report
//!   `GatewayStatus::Paused`, probe `/v1/models` until it answers, then *resume* and retry
//! * the Bearer key is attached here and nowhere else; error text is redacted
//!
//! This is the only place in the app family that talks to the network for the LLM.

use crate::errors::{AppError, AppResult};
use crate::redact::redact_secret;
use futures_util::StreamExt;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

/// Give up waiting for a dead gateway after this long.
pub const MAX_PAUSE: Duration = Duration::from_secs(30 * 60);

pub static CLIENT: Lazy<reqwest::Client> = Lazy::new(|| {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(180))
        .user_agent("AskFamily/1.0")
        .build()
        .expect("http client")
});

/// `https://gw/v1/` → `https://gw`; `https://gw` stays.
pub fn normalize_base(base: &str) -> String {
    let mut b = base.trim().trim_end_matches('/').to_string();
    if b.to_ascii_lowercase().ends_with("/v1") {
        b.truncate(b.len() - 3);
    }
    b.trim_end_matches('/').to_string()
}

pub fn chat_url(base: &str) -> String {
    format!("{}/v1/chat/completions", normalize_base(base))
}

pub fn validate_base(base: &str) -> AppResult<String> {
    let b = normalize_base(base);
    let ok = (b.starts_with("https://") || b.starts_with("http://")) && b.len() > 10 && !b.contains(' ');
    if !ok {
        return Err(AppError::new("gateway_url", "Gateway URL ต้องขึ้นต้นด้วย https:// (หรือ http://)"));
    }
    Ok(b)
}

/// The host part of the gateway URL — the only host the LLM traffic may reach.
pub fn host_of(base: &str) -> Option<String> {
    let b = normalize_base(base);
    let rest = b.split("://").nth(1)?;
    Some(rest.split(['/', ':']).next()?.to_ascii_lowercase())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// raw JSON text of the arguments, as the model produced it
    pub arguments: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
}

#[derive(Debug, Clone, Default)]
pub struct ChatResult {
    pub content: String,
    pub tool_calls: Vec<ToolCall>,
    pub usage: Option<Usage>,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// discard what was streamed so far (the request is being retried)
    Reset,
    TextDelta(String),
    /// a tool call started streaming (name known)
    ToolCallStarted { index: usize, name: String },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum GatewayStatus {
    Ok,
    /// 429: waiting `wait_secs` before attempt `attempt` of MAX_429_RETRIES
    RateLimited { attempt: u32, wait_secs: u64 },
    /// gateway unreachable — paused, probing
    Paused { reason: String },
    Resumed,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
}

#[derive(Clone)]
pub struct Gateway {
    base: String,
    key: String,
    pub timeout: Duration,
}

impl std::fmt::Debug for Gateway {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Gateway").field("base", &self.base).field("key", &"••••").finish()
    }
}

impl Gateway {
    pub fn new(base: &str, key: &str) -> Self {
        Self { base: normalize_base(base), key: key.trim().to_string(), timeout: Duration::from_secs(300) }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn redact(&self, e: AppError) -> AppError {
        AppError { message: redact_secret(&e.message, Some(&self.key)), ..e }
    }

    async fn error_from(&self, resp: reqwest::Response) -> AppError {
        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| crate::quota::parse_retry_after(v, unix_secs()));
        let text = resp.text().await.unwrap_or_default();
        let mut e = self.redact(AppError::from_status(status, &text));
        e.retry_after_secs = retry_after;
        e
    }

    /// GET /v1/models → model ids. Also the probe used while paused.
    pub async fn list_models(&self) -> AppResult<Vec<String>> {
        let url = format!("{}/v1/models", self.base);
        let resp = CLIENT.get(&url).bearer_auth(&self.key).timeout(Duration::from_secs(15)).send().await?;
        if !resp.status().is_success() {
            return Err(self.error_from(resp).await);
        }
        let v: Value = resp.json().await?;
        let mut ids: Vec<String> = v
            .get("data")
            .and_then(|d| d.as_array())
            .map(|a| a.iter().filter_map(|m| m.get("id").and_then(|i| i.as_str()).map(str::to_string)).collect())
            .unwrap_or_default();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }

    /// Time a `/v1/models` round trip (setup wizard "เชื่อมต่อ (ms)").
    pub async fn ping(&self) -> AppResult<(u128, Vec<String>)> {
        let t = Instant::now();
        let models = self.list_models().await?;
        Ok((t.elapsed().as_millis(), models))
    }

    /// LiteLLM `GET /key/info` → `Ok(None)` when the gateway doesn't expose it.
    pub async fn key_info(&self) -> AppResult<Option<KeyInfo>> {
        let url = format!("{}/key/info", self.base);
        let resp = CLIENT.get(&url).bearer_auth(&self.key).timeout(Duration::from_secs(15)).send().await?;
        if matches!(resp.status().as_u16(), 400 | 401 | 403 | 404 | 405 | 501) {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(self.error_from(resp).await);
        }
        let v: Value = resp.json().await?;
        let info = v.get("info").filter(|i| i.is_object()).unwrap_or(&v);
        Ok(Some(KeyInfo {
            spend: info.get("spend").and_then(Value::as_f64),
            max_budget: info.get("max_budget").and_then(Value::as_f64),
            key_alias: info.get("key_alias").and_then(Value::as_str).map(str::to_string),
            budget_reset_at: info.get("budget_reset_at").and_then(Value::as_str).map(str::to_string),
        }))
    }

    /// Non-streaming completion (summaries, tests).
    pub async fn complete(&self, req: &ChatRequest) -> AppResult<ChatResult> {
        let mut body = serde_json::to_value(req)?;
        body["stream"] = json!(false);
        let resp = CLIENT.post(chat_url(&self.base)).bearer_auth(&self.key).json(&body).timeout(self.timeout).send().await?;
        if !resp.status().is_success() {
            return Err(self.error_from(resp).await);
        }
        let v: Value = resp.json().await?;
        let msg = v.pointer("/choices/0/message").cloned().unwrap_or(Value::Null);
        let tool_calls = msg
            .get("tool_calls")
            .and_then(|t| t.as_array())
            .map(|a| {
                a.iter()
                    .map(|c| ToolCall {
                        id: c.get("id").and_then(Value::as_str).unwrap_or_default().to_string(),
                        name: c.pointer("/function/name").and_then(Value::as_str).unwrap_or_default().to_string(),
                        arguments: c.pointer("/function/arguments").and_then(Value::as_str).unwrap_or("{}").to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(ChatResult {
            content: msg.get("content").and_then(Value::as_str).unwrap_or_default().to_string(),
            tool_calls,
            usage: parse_usage(&v),
            finish_reason: v.pointer("/choices/0/finish_reason").and_then(Value::as_str).map(str::to_string),
        })
    }

    /// One streaming attempt, no retry.
    pub async fn stream_once(
        &self,
        req: &ChatRequest,
        on_event: &mut (dyn FnMut(StreamEvent) + Send),
        cancel: &CancellationToken,
    ) -> AppResult<ChatResult> {
        let mut body = serde_json::to_value(req)?;
        body["stream"] = json!(true);
        body["stream_options"] = json!({"include_usage": true});
        let send = CLIENT.post(chat_url(&self.base)).bearer_auth(&self.key).json(&body).timeout(self.timeout).send();
        let resp = tokio::select! {
            r = send => r?,
            _ = cancel.cancelled() => return Err(AppError::cancelled()),
        };
        if !resp.status().is_success() {
            return Err(self.error_from(resp).await);
        }
        let mut stream = resp.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        let mut out = ChatResult::default();
        let mut calls: Vec<ToolCall> = Vec::new();
        let mut done = false;
        while !done {
            let chunk = tokio::select! {
                c = stream.next() => c,
                _ = cancel.cancelled() => return Err(AppError::cancelled()),
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.map_err(|e| {
                let mut a = AppError::from(e);
                if a.code == "http" {
                    a.code = "stream_broken".into();
                }
                a
            })?;
            buf.extend_from_slice(&chunk);
            while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = buf.drain(..=pos).collect();
                let line = String::from_utf8_lossy(&line);
                let line = line.trim();
                let Some(data) = line.strip_prefix("data:") else { continue };
                let data = data.trim();
                if data == "[DONE]" {
                    done = true;
                    break;
                }
                let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                if let Some(err) = v.get("error") {
                    let m = err.get("message").and_then(Value::as_str).unwrap_or("gateway error");
                    return Err(self.redact(AppError::new("http_5xx", format!("gateway: {m}"))));
                }
                if let Some(u) = parse_usage(&v) {
                    out.usage = Some(u);
                }
                let Some(choice) = v.pointer("/choices/0") else { continue };
                if let Some(fr) = choice.get("finish_reason").and_then(Value::as_str) {
                    out.finish_reason = Some(fr.to_string());
                }
                let Some(delta) = choice.get("delta") else { continue };
                if let Some(t) = delta.get("content").and_then(Value::as_str) {
                    if !t.is_empty() {
                        out.content.push_str(t);
                        on_event(StreamEvent::TextDelta(t.to_string()));
                    }
                }
                if let Some(tcs) = delta.get("tool_calls").and_then(Value::as_array) {
                    for tc in tcs {
                        let idx = tc.get("index").and_then(Value::as_u64).unwrap_or(calls.len() as u64) as usize;
                        while calls.len() <= idx {
                            calls.push(ToolCall::default());
                        }
                        let c = &mut calls[idx];
                        if let Some(id) = tc.get("id").and_then(Value::as_str) {
                            if !id.is_empty() {
                                c.id = id.to_string();
                            }
                        }
                        if let Some(n) = tc.pointer("/function/name").and_then(Value::as_str) {
                            if !n.is_empty() && c.name.is_empty() {
                                c.name = n.to_string();
                                on_event(StreamEvent::ToolCallStarted { index: idx, name: c.name.clone() });
                            }
                        }
                        if let Some(a) = tc.pointer("/function/arguments").and_then(Value::as_str) {
                            c.arguments.push_str(a);
                        }
                    }
                }
            }
        }
        for (i, c) in calls.iter_mut().enumerate() {
            if c.id.is_empty() {
                c.id = format!("call_{i}_{}", now_ms());
            }
            if c.arguments.trim().is_empty() {
                c.arguments = "{}".into();
            }
        }
        out.tool_calls = calls.into_iter().filter(|c| !c.name.is_empty()).collect();
        Ok(out)
    }

    /// Streaming chat with pause/resume when the gateway is down. A 429 is returned at once
    /// (with `retry_after_secs`): the caller's per-minute quota flow waits and resends.
    pub async fn stream_chat(
        &self,
        req: &ChatRequest,
        on_event: &mut (dyn FnMut(StreamEvent) + Send),
        on_status: &mut (dyn FnMut(GatewayStatus) + Send),
        cancel: &CancellationToken,
    ) -> AppResult<ChatResult> {
        let mut first = true;
        loop {
            if !first {
                on_event(StreamEvent::Reset);
            }
            first = false;
            match self.stream_once(req, on_event, cancel).await {
                Ok(r) => return Ok(r),
                Err(e) if e.code == "cancelled" || e.is_rate_limited() => return Err(e),
                Err(e) if e.is_gateway_down() => {
                    on_status(GatewayStatus::Paused { reason: e.message.clone() });
                    self.wait_until_up(cancel).await?;
                    on_status(GatewayStatus::Resumed);
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Probe `/v1/models` with growing intervals until it answers (or cancel / MAX_PAUSE).
    pub async fn wait_until_up(&self, cancel: &CancellationToken) -> AppResult<()> {
        let started = Instant::now();
        let mut wait = 5u64;
        loop {
            sleep_or_cancel(Duration::from_secs(wait), cancel).await?;
            if self.list_models().await.is_ok() {
                return Ok(());
            }
            if started.elapsed() > MAX_PAUSE {
                return Err(AppError::new("unreachable", "gateway ล่มนานเกิน 30 นาที — หยุดงานนี้ไว้ก่อน"));
            }
            wait = (wait * 2).min(60);
        }
    }

    /// Setup test: does the model return `tool_calls` for a trivial tool?
    pub async fn test_tool_calling(&self, model: &str) -> AppResult<bool> {
        let req = ChatRequest {
            model: model.into(),
            messages: vec![
                json!({"role":"system","content":"You are a test. Always call the provided tool."}),
                json!({"role":"user","content":"Call get_time with timezone \"Asia/Bangkok\"."}),
            ],
            tools: vec![json!({"type":"function","function":{
                "name":"get_time","description":"Get the current time",
                "parameters":{"type":"object","properties":{"timezone":{"type":"string"}},"required":["timezone"]}}})],
            max_tokens: Some(100),
            temperature: Some(0.0),
        };
        let r = self.complete(&req).await?;
        Ok(r.tool_calls.iter().any(|c| c.name == "get_time"))
    }

    /// Setup test: can the model read an image? (`vision_probe` + `vision_verdict`)
    pub async fn test_vision(&self, model: &str) -> AppResult<bool> {
        vision_verdict(self.complete(&vision_probe(model)).await).map(|(ok, _)| ok)
    }
}

/// Vision probe: an 8×8 red PNG and `max_tokens: 1`. The model "supports vision" when the
/// gateway accepts the image and answers at all; any refusal means it doesn't.
pub const VISION_PROBE_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAEUlEQVR42mO4o6GBFTEMLQkAe3tLAYZNzu4AAAAASUVORK5CYII=";

pub fn vision_probe(model: &str) -> ChatRequest {
    ChatRequest {
        model: model.into(),
        messages: vec![json!({"role":"user","content":[
            {"type":"text","text":"What colour is this image?"},
            {"type":"image_url","image_url":{"url": format!("data:image/png;base64,{VISION_PROBE_PNG}")}}
        ]})],
        tools: vec![],
        max_tokens: Some(1),
        temperature: Some(0.0),
    }
}

/// Supported when the request succeeded; not supported on any gateway/model error. Errors
/// that say nothing about the model (no key, gateway down, rate limit, cancelled) are passed on
/// so the caller can report them instead of caching a wrong "no".
pub fn vision_verdict(res: AppResult<ChatResult>) -> AppResult<(bool, String)> {
    match res {
        Ok(_) => Ok((true, String::new())),
        Err(e) if matches!(e.code.as_str(), "http_401" | "unreachable" | "http_timeout" | "http_5xx" | "stream_broken" | "http_429" | "quota_exhausted" | "cancelled" | "no_key") => Err(e),
        Err(e) => Ok((false, e.message)),
    }
}

#[cfg(test)]
mod vision_tests {
    use super::*;

    #[test]
    fn probe_is_a_valid_8x8_png_and_one_token() {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::STANDARD.decode(VISION_PROBE_PNG).unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&bytes[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(bytes[16..20].try_into().unwrap()), 8);
        assert_eq!(u32::from_be_bytes(bytes[20..24].try_into().unwrap()), 8);
        let req = vision_probe("m");
        assert_eq!(req.max_tokens, Some(1));
        assert!(req.messages[0]["content"][1]["image_url"]["url"].as_str().unwrap().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn verdicts() {
        assert!(vision_verdict(Ok(ChatResult::default())).unwrap().0);
        let bad = AppError::from_status(400, r#"{"error":{"message":"image input is not supported"}}"#);
        let (ok, why) = vision_verdict(Err(bad)).unwrap();
        assert!(!ok && why.contains("not supported"));
        assert!(!vision_verdict(Err(AppError::from_status(404, "no model"))).unwrap().0);
        // these say nothing about the model: don't cache them
        assert!(vision_verdict(Err(AppError::from_status(401, ""))).is_err());
        assert!(vision_verdict(Err(AppError::from_status(503, ""))).is_err());
        assert!(vision_verdict(Err(AppError::from_status(429, ""))).is_err());
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    pub spend: Option<f64>,
    pub max_budget: Option<f64>,
    pub key_alias: Option<String>,
    pub budget_reset_at: Option<String>,
}

fn parse_usage(v: &Value) -> Option<Usage> {
    let u = v.get("usage")?;
    if u.is_null() {
        return None;
    }
    Some(Usage {
        prompt_tokens: u.get("prompt_tokens").and_then(Value::as_u64).unwrap_or(0),
        completion_tokens: u.get("completion_tokens").and_then(Value::as_u64).unwrap_or(0),
    })
}

async fn sleep_or_cancel(d: Duration, cancel: &CancellationToken) -> AppResult<()> {
    tokio::select! {
        _ = tokio::time::sleep(d) => Ok(()),
        _ = cancel.cancelled() => Err(AppError::cancelled()),
    }
}

fn unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}
