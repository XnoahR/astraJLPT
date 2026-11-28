//! HTTP clients for the supported providers.
//!
//! - Anthropic: the native Messages API (`POST /v1/messages`). There is no
//!   official Rust SDK, so this is a raw HTTP call.
//! - OpenAI-compatible: `POST {base_url}/chat/completions`.

use reqwest::Client;
use serde_json::{json, Value};

use crate::settings::{LlmSettings, Provider, ANTHROPIC_DEFAULT_BASE_URL};

const ANTHROPIC_VERSION: &str = "2026-10-21";
/// Server-side fallback: if the model's safety classifier declines, the API
/// re-runs the request on Anthropic's recommended fallback model.
const ANTHROPIC_FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self { role: Role::User, content: content.into() }
    }
    pub fn assistant(content: impl Into<String>) -> Self {
        Self { role: Role::Assistant, content: content.into() }
    }
}

#[derive(Clone, Debug)]
pub struct Completion {
    pub text: String,
    /// Model that actually answered (can differ from the request after a fallback).
    pub model: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("{0}")]
    NotReady(String),
    #[error("Gagal menghubungi provider: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("Provider mengembalikan HTTP {status}: {message}")]
    Api { status: u16, message: String },
    #[error("Model menolak menjawab permintaan ini.")]
    Refusal,
    #[error("Jawaban terpotong karena mencapai max_tokens. Naikkan max_tokens di halaman admin.")]
    Truncated,
    #[error("Jawaban provider tidak bisa dibaca: {0}")]
    Malformed(String),
}

pub async fn complete(
    http: &Client,
    settings: &LlmSettings,
    system: &str,
    messages: &[ChatMessage],
) -> Result<Completion, LlmError> {
    settings.check_ready().map_err(LlmError::NotReady)?;
    match settings.provider {
        Provider::Anthropic => anthropic(http, settings, system, messages).await,
        Provider::OpenAiCompatible => openai_compatible(http, settings, system, messages).await,
        Provider::Disabled => Err(LlmError::NotReady("Fitur AI belum diaktifkan oleh admin.".into())),
    }
}

async fn send(req: reqwest::RequestBuilder, body: &Value) -> Result<Value, LlmError> {
    let resp = req.json(body).send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    let parsed: Option<Value> = serde_json::from_str(&text).ok();
    if !status.is_success() {
        let message = parsed
            .as_ref()
            .and_then(|v| v.pointer("/error/message").and_then(Value::as_str).map(str::to_owned))
            .unwrap_or_else(|| text.chars().take(300).collect());
        return Err(LlmError::Api { status: status.as_u16(), message });
    }
    parsed.ok_or_else(|| LlmError::Malformed("bukan JSON".into()))
}

async fn anthropic(
    http: &Client,
    s: &LlmSettings,
    system: &str,
    messages: &[ChatMessage],
) -> Result<Completion, LlmError> {
    let base = match s.base_url.trim() {
        "" => ANTHROPIC_DEFAULT_BASE_URL,
        b => b.trim_end_matches('/'),
    };
    let key = s.api_key().unwrap_or_default();
    let msgs: Vec<Value> =
        messages.iter().map(|m| json!({ "role": m.role.as_str(), "content": m.content })).collect();

    let mut body = json!({
        "model": s.model(),
        "max_tokens": s.max_tokens,
        "system": system,
        "messages": msgs,
    });
    if !s.effort.is_empty() {
        body["output_config"] = json!({ "effort": s.effort });
    }
    let mut req = http
        .post(format!("{base}/v1/messages"))
        .header("x-api-key", key)
        .header("anthropic-version", ANTHROPIC_VERSION);
    if s.fallbacks {
        body["fallbacks"] = json!("default");
        req = req.header("anthropic-beta", ANTHROPIC_FALLBACK_BETA);
    }

    let v = send(req, &body).await?;
    match v.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => return Err(LlmError::Refusal),
        Some("max_tokens") => return Err(LlmError::Truncated),
        _ => {}
    }
    // Thinking blocks are skipped: only `text` blocks are the answer.
    let text: String = v
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    if text.trim().is_empty() {
        return Err(LlmError::Malformed("tidak ada blok teks".into()));
    }
    Ok(Completion {
        text: text.trim().to_owned(),
        model: v.get("model").and_then(Value::as_str).unwrap_or(s.model()).to_owned(),
        input_tokens: v.pointer("/usage/input_tokens").and_then(Value::as_i64),
        output_tokens: v.pointer("/usage/output_tokens").and_then(Value::as_i64),
    })
}

async fn openai_compatible(
    http: &Client,
    s: &LlmSettings,
    system: &str,
    messages: &[ChatMessage],
) -> Result<Completion, LlmError> {
    let base = s.base_url.trim().trim_end_matches('/');
    let mut msgs = vec![json!({ "role": "system", "content": system })];
    msgs.extend(messages.iter().map(|m| json!({ "role": m.role.as_str(), "content": m.content })));
    let body = json!({ "model": s.model(), "messages": msgs });

    let mut req = http.post(format!("{base}/chat/completions"));
    if let Some(key) = s.api_key() {
        req = req.bearer_auth(key);
    }
    let v = send(req, &body).await?;
    let choice = v.pointer("/choices/0").ok_or_else(|| LlmError::Malformed("tidak ada choices".into()))?;
    match choice.get("finish_reason").and_then(Value::as_str) {
        Some("content_filter") => return Err(LlmError::Refusal),
        Some("length") => return Err(LlmError::Truncated),
        _ => {}
    }
    let text = choice
        .pointer("/message/content")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| LlmError::Malformed("pesan kosong".into()))?;
    Ok(Completion {
        text: text.trim().to_owned(),
        model: v.get("model").and_then(Value::as_str).unwrap_or(s.model()).to_owned(),
        input_tokens: v.pointer("/usage/prompt_tokens").and_then(Value::as_i64),
        output_tokens: v.pointer("/usage/completion_tokens").and_then(Value::as_i64),
    })
}
