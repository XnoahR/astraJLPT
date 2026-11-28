//! Admin page: choose the LLM provider, model and API key.

use axum::extract::{Query, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;

use astra_db::llm_log;
use astra_llm::settings::{self, ANTHROPIC_DEFAULT_MODEL, EFFORTS};
use astra_llm::{ChatMessage, LlmError, LlmSettings, NotReady, Provider, SettingsError, SettingsUpdate};

use crate::error::AppResult;
use crate::i18n::{tr, tr_with};
use crate::session::{MaybeUser, RequireAdmin};
use crate::state::AppState;
use crate::views::{render, AdminPage, Chrome, SelectOpt, UsageView};

pub fn not_ready_message(reason: NotReady) -> String {
    tr(match reason {
        NotReady::Disabled => "ai.not_ready.disabled",
        NotReady::MissingApiKey => "ai.not_ready.api_key",
        NotReady::MissingBaseUrl => "ai.not_ready.base_url",
        NotReady::MissingModel => "ai.not_ready.model",
    })
}

pub fn llm_error_message(e: &LlmError) -> String {
    match e {
        LlmError::NotReady(r) => not_ready_message(*r),
        LlmError::Transport(err) => tr_with("ai.err.transport", &[("detail", &err.to_string())]),
        LlmError::Api { status, message } => {
            tr_with("ai.err.api", &[("status", &status.to_string()), ("message", message)])
        }
        LlmError::Refusal => tr("ai.err.refusal"),
        LlmError::Truncated => tr("ai.err.truncated"),
        LlmError::Malformed(what) => tr_with("ai.err.malformed", &[("detail", what)]),
    }
}

fn settings_error_message(e: &SettingsError) -> String {
    match e {
        SettingsError::BaseUrl => tr("admin.err.base_url"),
        SettingsError::Effort => tr("admin.err.effort"),
        SettingsError::MaxTokens => tr("admin.err.max_tokens"),
        SettingsError::DailyLimit => tr("admin.err.daily_limit"),
        SettingsError::Language => tr("admin.err.language"),
        SettingsError::Storage(err) => {
            tracing::error!("saving LLM settings: {err:#}");
            tr("err.internal")
        }
        SettingsError::Db(err) => {
            tracing::error!("saving LLM settings: {err}");
            tr("err.internal")
        }
    }
}

fn provider_label(p: Provider) -> String {
    tr(match p {
        Provider::Disabled => "admin.provider.disabled",
        Provider::Anthropic => "admin.provider.anthropic",
        Provider::OpenAiCompatible => "admin.provider.openai",
    })
}

async fn page_with(state: &AppState, admin: RequireAdmin, notice: Option<(String, bool)>) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let usage = llm_log::daily_usage(&state.db, 14)
        .await?
        .into_iter()
        .map(|u| UsageView { day: u.day, calls: u.calls, input_tokens: u.input_tokens, output_tokens: u.output_tokens })
        .collect();
    let status = match s.check_ready() {
        Ok(()) => tr_with("admin.status_ready", &[("provider", &provider_label(s.provider)), ("model", s.model())]),
        Err(why) => not_ready_message(why),
    };
    let key_status = match s.key_hint() {
        Some(hint) => tr_with("admin.key_saved", &[("hint", &hint)]),
        None if s.key_unreadable => tr("admin.key_unreadable"),
        None if s.key_other_scope => tr("admin.key_other_scope"),
        None => tr("admin.key_none"),
    };
    let user = MaybeUser(Some(admin.0));
    render(&AdminPage {
        chrome: Chrome::new(state, &user, "/admin"),
        providers: Provider::ALL
            .iter()
            .map(|p| SelectOpt { value: p.as_str().into(), label: provider_label(*p), selected: *p == s.provider })
            .collect(),
        efforts: EFFORTS
            .iter()
            .map(|e| SelectOpt {
                value: (*e).into(),
                label: if e.is_empty() { tr("admin.effort_omit") } else { (*e).into() },
                selected: *e == s.effort,
            })
            .collect(),
        base_url: s.base_url.clone(),
        model: s.model.clone(),
        default_model: ANTHROPIC_DEFAULT_MODEL.into(),
        fallbacks: s.fallbacks,
        max_tokens: s.max_tokens,
        daily_limit: s.daily_limit,
        language: s.language.clone(),
        key_status,
        ready: s.is_ready(),
        status,
        notice_is_error: notice.as_ref().is_some_and(|(_, err)| *err),
        notice: notice.map(|(m, _)| m),
        usage,
    })
}

#[derive(Deserialize)]
pub struct PageQuery {
    saved: Option<String>,
}

pub async fn page(State(state): State<AppState>, admin: RequireAdmin, Query(q): Query<PageQuery>) -> AppResult<Html<String>> {
    let notice = q.saved.map(|_| (tr("admin.saved"), false));
    page_with(&state, admin, notice).await
}

#[derive(Deserialize)]
pub struct LlmForm {
    provider: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    api_key: String,
    clear_api_key: Option<String>,
    #[serde(default)]
    effort: String,
    fallbacks: Option<String>,
    max_tokens: String,
    daily_limit: String,
    language: String,
}

pub async fn save(State(state): State<AppState>, admin: RequireAdmin, Form(f): Form<LlmForm>) -> AppResult<Response> {
    let (Ok(max_tokens), Ok(daily_limit)) = (f.max_tokens.trim().parse::<u32>(), f.daily_limit.trim().parse::<i64>()) else {
        let notice = Some((tr("admin.err.numbers"), true));
        return Ok(page_with(&state, admin, notice).await?.into_response());
    };
    let update = SettingsUpdate {
        provider: Provider::parse(&f.provider),
        base_url: f.base_url,
        model: f.model,
        effort: f.effort,
        fallbacks: f.fallbacks.is_some(),
        max_tokens,
        daily_limit,
        language: f.language,
        new_api_key: Some(f.api_key).filter(|k| !k.trim().is_empty()),
        clear_api_key: f.clear_api_key.is_some(),
    };
    match settings::save(&state.db, &state.secret, &update).await {
        Ok(()) => {
            tracing::info!("admin {} updated LLM settings (provider {})", admin.0.user.username, f.provider);
            Ok(Redirect::to("/admin?saved=1").into_response())
        }
        Err(e) => Ok(page_with(&state, admin, Some((settings_error_message(&e), true))).await?.into_response()),
    }
}

/// Send a tiny prompt with the saved settings and show what came back.
pub async fn test(State(state): State<AppState>, admin: RequireAdmin) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let messages = [ChatMessage::user(tr("admin.test_prompt"))];
    let notice = match astra_llm::complete(&state.http, &s, "You are being tested by an administrator.", &messages).await {
        Ok(c) => {
            let tokens = |t: Option<i64>| t.map(|t| t.to_string()).unwrap_or_else(|| "?".into());
            (
                tr_with(
                    "admin.test_ok",
                    &[
                        ("model", &c.model),
                        ("input", &tokens(c.input_tokens)),
                        ("output", &tokens(c.output_tokens)),
                        ("text", &c.text),
                    ],
                ),
                false,
            )
        }
        Err(e) => (tr_with("admin.test_failed", &[("error", &llm_error_message(&e))]), true),
    };
    page_with(&state, admin, Some(notice)).await
}
