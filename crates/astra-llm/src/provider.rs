//! HTTP clients for the three wire formats, and the fallback chain.
//!
//! - Anthropic Messages: `POST {base}/v1/messages` (raw HTTP; no Rust SDK).
//! - OpenAI Chat Completions: `POST {base}/chat/completions`.
//! - OpenAI Responses: `POST {base}/responses`.
//!
//! [`complete`] tries the ready profiles in order and moves on when one fails
//! for a reason another provider may not have (limits, outages, bad key).

use reqwest::{Client, RequestBuilder};
use serde_json::{json, Value};

use crate::settings::{Format, LlmSettings, NotReady, ProfileWithKey};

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
    /// Name of the profile that answered.
    pub profile: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    /// Profiles tried before this one, with why they failed.
    pub skipped: Vec<(String, String)>,
}

/// Provider failures. `Display` is for logs; the web layer shows localized text.
#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("not ready: {0}")]
    NotReady(NotReady),
    #[error("cannot reach provider: {0}")]
    Transport(#[from] reqwest::Error),
    #[error("provider returned HTTP {status}: {message}")]
    Api { status: u16, message: String },
    #[error("the model declined this request")]
    Refusal,
    #[error("answer cut off at max_tokens")]
    Truncated,
    #[error("unreadable provider response: {0}")]
    Malformed(&'static str),
}

impl LlmError {
    /// Worth trying the next profile: the request itself is not the problem.
    fn next_may_work(&self) -> bool {
        match self {
            LlmError::Transport(_) | LlmError::Malformed(_) => true,
            LlmError::Api { status, .. } => matches!(status, 401 | 402 | 403 | 404 | 408 | 409 | 429) || *status >= 500,
            LlmError::Refusal | LlmError::Truncated | LlmError::NotReady(_) => false,
        }
    }
}

/// Asks the ready profiles in order until one answers.
pub async fn complete(http: &Client, settings: &LlmSettings, system: &str, messages: &[ChatMessage]) -> Result<Completion, LlmError> {
    settings.check_ready().map_err(LlmError::NotReady)?;
    let mut skipped = Vec::new();
    let chain: Vec<&ProfileWithKey> = settings.chain().collect();
    for (i, p) in chain.iter().enumerate() {
        match complete_with(http, p, settings.max_tokens, system, messages).await {
            Ok(mut c) => {
                c.skipped = skipped;
                return Ok(c);
            }
            Err(e) if i + 1 < chain.len() && e.next_may_work() => {
                tracing::warn!("LLM profile {} failed, trying the next one: {e}", p.profile.name);
                skipped.push((p.profile.name.clone(), e.to_string()));
            }
            Err(e) => return Err(e),
        }
    }
    Err(LlmError::NotReady(NotReady::Disabled))
}

/// One profile, no fallback (admin test).
pub async fn complete_with(
    http: &Client,
    p: &ProfileWithKey,
    max_tokens: u32,
    system: &str,
    messages: &[ChatMessage],
) -> Result<Completion, LlmError> {
    p.check_ready().map_err(LlmError::NotReady)?;
    let mut c = match p.profile.format {
        Format::Anthropic => anthropic(http, p, max_tokens, system, messages).await?,
        Format::OpenaiChat => openai_chat(http, p, max_tokens, system, messages).await?,
        Format::OpenaiResponses => openai_responses(http, p, max_tokens, system, messages).await?,
    };
    c.profile = p.profile.name.clone();
    Ok(c)
}

fn with_headers(mut req: RequestBuilder, p: &ProfileWithKey) -> RequestBuilder {
    for (name, value) in &p.profile.headers {
        req = req.header(name, value);
    }
    req
}

fn bearer(req: RequestBuilder, p: &ProfileWithKey) -> RequestBuilder {
    match p.api_key() {
        Some(key) => req.bearer_auth(key),
        None => req,
    }
}

async fn read(resp: reqwest::Response) -> Result<Value, LlmError> {
    let status = resp.status();
    let text = resp.text().await?;
    let parsed: Option<Value> = serde_json::from_str(&text).ok();
    if !status.is_success() {
        let message = parsed
            .as_ref()
            .and_then(|v| {
                v.pointer("/error/message")
                    .or_else(|| v.pointer("/message"))
                    .or_else(|| v.pointer("/error"))
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| text.chars().take(300).collect());
        return Err(LlmError::Api { status: status.as_u16(), message });
    }
    parsed.ok_or(LlmError::Malformed("not JSON"))
}

async fn send(req: RequestBuilder, body: &Value) -> Result<Value, LlmError> {
    read(req.json(body).send().await?).await
}

fn completion(v: &Value, p: &ProfileWithKey, text: String, input: &str, output: &str) -> Completion {
    Completion {
        text: text.trim().to_owned(),
        model: v.get("model").and_then(Value::as_str).unwrap_or(p.profile.model()).to_owned(),
        profile: String::new(),
        input_tokens: v.pointer(input).and_then(Value::as_i64),
        output_tokens: v.pointer(output).and_then(Value::as_i64),
        skipped: vec![],
    }
}

/// Anthropic reads `x-api-key`; gateways speaking its format (Command Code,
/// OpenCode Zen, ...) also accept a bearer token, so they get both.
fn anthropic_auth(req: RequestBuilder, p: &ProfileWithKey, key: &str) -> RequestBuilder {
    let req = req.header("x-api-key", key);
    if p.profile.base_url().contains("api.anthropic.com") {
        req
    } else {
        req.bearer_auth(key)
    }
}

async fn anthropic(http: &Client, p: &ProfileWithKey, max_tokens: u32, system: &str, messages: &[ChatMessage]) -> Result<Completion, LlmError> {
    let msgs: Vec<Value> = messages.iter().map(|m| json!({ "role": m.role.as_str(), "content": m.content })).collect();
    let mut body = json!({
        "model": p.profile.model(),
        "max_tokens": max_tokens,
        "system": system,
        "messages": msgs,
    });
    if !p.profile.effort.is_empty() {
        body["output_config"] = json!({ "effort": p.profile.effort });
    }
    let mut req = with_headers(http.post(format!("{}/v1/messages", p.profile.base_url())), p).header("anthropic-version", ANTHROPIC_VERSION);
    if let Some(key) = p.api_key() {
        req = anthropic_auth(req, p, key);
    }
    if p.profile.server_fallbacks {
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
        .collect();
    if text.trim().is_empty() {
        return Err(LlmError::Malformed("no text block"));
    }
    Ok(completion(&v, p, text, "/usage/input_tokens", "/usage/output_tokens"))
}

async fn openai_chat(http: &Client, p: &ProfileWithKey, max_tokens: u32, system: &str, messages: &[ChatMessage]) -> Result<Completion, LlmError> {
    let mut msgs = vec![json!({ "role": "system", "content": system })];
    msgs.extend(messages.iter().map(|m| json!({ "role": m.role.as_str(), "content": m.content })));
    let body = json!({ "model": p.profile.model(), "messages": msgs, "max_tokens": max_tokens });
    let req = bearer(with_headers(http.post(format!("{}/chat/completions", p.profile.base_url())), p), p);
    let v = send(req, &body).await?;
    let choice = v.pointer("/choices/0").ok_or(LlmError::Malformed("no choices"))?;
    match choice.get("finish_reason").and_then(Value::as_str) {
        Some("content_filter") => return Err(LlmError::Refusal),
        Some("length") => return Err(LlmError::Truncated),
        _ => {}
    }
    let text = choice
        .pointer("/message/content")
        .and_then(Value::as_str)
        .filter(|t| !t.trim().is_empty())
        .ok_or(LlmError::Malformed("empty message"))?;
    Ok(completion(&v, p, text.to_owned(), "/usage/prompt_tokens", "/usage/completion_tokens"))
}

async fn openai_responses(http: &Client, p: &ProfileWithKey, max_tokens: u32, system: &str, messages: &[ChatMessage]) -> Result<Completion, LlmError> {
    let input: Vec<Value> = messages.iter().map(|m| json!({ "role": m.role.as_str(), "content": m.content })).collect();
    let body = json!({
        "model": p.profile.model(),
        "instructions": system,
        "input": input,
        "max_output_tokens": max_tokens,
        "store": false,
    });
    let req = bearer(with_headers(http.post(format!("{}/responses", p.profile.base_url())), p), p);
    let v = send(req, &body).await?;
    if v.get("status").and_then(Value::as_str) == Some("incomplete") {
        return Err(match v.pointer("/incomplete_details/reason").and_then(Value::as_str) {
            Some("content_filter") => LlmError::Refusal,
            _ => LlmError::Truncated,
        });
    }
    let parts: Vec<&Value> = v
        .get("output")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|o| o.get("type").and_then(Value::as_str) == Some("message"))
        .flat_map(|o| o.get("content").and_then(Value::as_array).into_iter().flatten())
        .collect();
    if parts.iter().any(|c| c.get("type").and_then(Value::as_str) == Some("refusal")) {
        return Err(LlmError::Refusal);
    }
    let text: String = parts
        .iter()
        .filter(|c| c.get("type").and_then(Value::as_str) == Some("output_text"))
        .filter_map(|c| c.get("text").and_then(Value::as_str))
        .collect();
    if text.trim().is_empty() {
        return Err(LlmError::Malformed("no output_text"));
    }
    Ok(completion(&v, p, text, "/usage/input_tokens", "/usage/output_tokens"))
}

/// Model ids offered by the provider: `GET {base}/models` (OpenAI formats) or
/// `GET {base}/v1/models` (Anthropic format).
pub async fn list_models(http: &Client, p: &ProfileWithKey) -> Result<Vec<String>, LlmError> {
    let base = p.profile.base_url();
    if base.is_empty() {
        return Err(LlmError::NotReady(NotReady::MissingBaseUrl));
    }
    let req = match p.profile.format {
        Format::Anthropic => {
            let mut r = with_headers(http.get(format!("{base}/v1/models?limit=1000")), p).header("anthropic-version", ANTHROPIC_VERSION);
            if let Some(key) = p.api_key() {
                r = anthropic_auth(r, p, key);
            }
            r
        }
        Format::OpenaiChat | Format::OpenaiResponses => bearer(with_headers(http.get(format!("{base}/models")), p), p),
    };
    let v = read(req.send().await?).await?;
    let list = v.get("data").or_else(|| v.get("models")).and_then(Value::as_array).ok_or(LlmError::Malformed("no model list"))?;
    let mut ids: Vec<String> = list
        .iter()
        .filter_map(|m| m.get("id").or_else(|| m.get("name")).and_then(Value::as_str))
        .map(|s| s.trim_start_matches("models/").to_owned())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_errors_fall_through() {
        assert!(LlmError::Api { status: 429, message: String::new() }.next_may_work());
        assert!(LlmError::Api { status: 503, message: String::new() }.next_may_work());
        assert!(LlmError::Api { status: 401, message: String::new() }.next_may_work());
        assert!(!LlmError::Api { status: 400, message: String::new() }.next_may_work());
        assert!(!LlmError::Refusal.next_may_work());
    }
}
