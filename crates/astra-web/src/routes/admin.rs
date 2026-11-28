//! Admin page: LLM provider profiles (presets or custom, tried in order with
//! fallback), global limits and usage.

use axum::extract::{Path, Query, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::{Form, Json};
use serde::Deserialize;
use serde_json::json;

use astra_db::llm_log;
use astra_llm::presets::{self, PRESETS};
use astra_llm::settings::{self, GlobalUpdate, ProfileUpdate, EFFORTS, MAX_PROFILES};
use astra_llm::{ChatMessage, Format, LlmError, LlmSettings, NotReady, Profile, ProfileWithKey, SettingsError};

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, tr_with};
use crate::session::{MaybeUser, RequireAdmin};
use crate::state::AppState;
use crate::views::{render, AdminPage, Chrome, ProfilePage, ProfileRow, SelectOpt, UsageView};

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
        LlmError::Api { status, message } => tr_with("ai.err.api", &[("status", &status.to_string()), ("message", message)]),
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
        SettingsError::Name => tr("admin.err.name"),
        SettingsError::Header => tr("admin.err.header"),
        SettingsError::TooMany => tr_with("admin.err.too_many", &[("n", &MAX_PROFILES.to_string())]),
        SettingsError::NotFound => tr("admin.err.not_found"),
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

fn format_label(f: Format) -> String {
    tr(match f {
        Format::Anthropic => "admin.format.anthropic",
        Format::OpenaiChat => "admin.format.openai_chat",
        Format::OpenaiResponses => "admin.format.openai_responses",
    })
}

fn preset_label(id: &str) -> String {
    match presets::get(id) {
        Some(p) if p.id == "custom" => tr("admin.preset.custom"),
        Some(p) => p.label.to_owned(),
        None => tr("admin.preset.custom"),
    }
}

fn key_status(p: &ProfileWithKey) -> String {
    match p.key_hint() {
        Some(hint) => tr_with("admin.key_saved", &[("hint", &hint)]),
        None if p.key_unreadable => tr("admin.key_unreadable"),
        None if p.key_other_scope => tr("admin.key_other_scope"),
        None if p.profile.key_optional() => tr("admin.key_optional"),
        None => tr("admin.key_none"),
    }
}

fn completion_notice(r: Result<astra_llm::Completion, LlmError>) -> (String, bool) {
    match r {
        Ok(c) => {
            let tokens = |t: Option<i64>| t.map(|t| t.to_string()).unwrap_or_else(|| "?".into());
            let mut msg = tr_with(
                "admin.test_ok",
                &[("profile", &c.profile), ("model", &c.model), ("input", &tokens(c.input_tokens)), ("output", &tokens(c.output_tokens)), ("text", &c.text)],
            );
            for (name, why) in &c.skipped {
                msg.push_str(&format!(" {}", tr_with("admin.test_skipped", &[("profile", name), ("error", why)])));
            }
            (msg, false)
        }
        Err(e) => (tr_with("admin.test_failed", &[("error", &llm_error_message(&e))]), true),
    }
}

// ---------------------------------------------------------------- overview

async fn page_with(state: &AppState, admin: RequireAdmin, notice: Option<(String, bool)>) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let usage = llm_log::daily_usage(&state.db, 14)
        .await?
        .into_iter()
        .map(|u| UsageView { day: u.day, calls: u.calls, input_tokens: u.input_tokens, output_tokens: u.output_tokens })
        .collect();
    let status = match (s.check_ready(), s.chain().next()) {
        (Ok(()), Some(first)) => tr_with(
            "admin.status_ready",
            &[("profile", &first.profile.name), ("model", first.profile.model()), ("n", &s.chain().count().to_string())],
        ),
        (Err(why), _) => not_ready_message(why),
        (Ok(()), None) => not_ready_message(NotReady::Disabled),
    };
    let count = s.profiles.len();
    let profiles = s
        .profiles
        .iter()
        .enumerate()
        .map(|(i, p)| ProfileRow {
            id: p.profile.id.clone(),
            position: i + 1,
            name: p.profile.name.clone(),
            preset: preset_label(&p.profile.preset),
            format: format_label(p.profile.format),
            model: p.profile.model().to_owned(),
            base_url: p.profile.base_url(),
            enabled: p.profile.enabled,
            ready: p.is_ready(),
            status: match p.check_ready() {
                Ok(()) => tr("admin.profile_ready"),
                Err(NotReady::Disabled) => tr("admin.profile_off"),
                Err(why) => not_ready_message(why),
            },
            key_status: key_status(p),
            first: i == 0,
            last: i + 1 == count,
        })
        .collect();
    let user = MaybeUser(Some(admin.0));
    render(&AdminPage {
        chrome: Chrome::new(state, &user, "/admin"),
        status,
        ready: s.is_ready(),
        can_add: count < MAX_PROFILES,
        profiles,
        max_tokens: s.max_tokens,
        daily_limit: s.daily_limit,
        language: s.language.clone(),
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
pub struct GlobalForm {
    max_tokens: String,
    daily_limit: String,
    language: String,
}

pub async fn save_global(State(state): State<AppState>, admin: RequireAdmin, Form(f): Form<GlobalForm>) -> AppResult<Response> {
    let (Ok(max_tokens), Ok(daily_limit)) = (f.max_tokens.trim().parse::<u32>(), f.daily_limit.trim().parse::<i64>()) else {
        return Ok(page_with(&state, admin, Some((tr("admin.err.numbers"), true))).await?.into_response());
    };
    match settings::save_global(&state.db, &GlobalUpdate { max_tokens, daily_limit, language: f.language }).await {
        Ok(()) => Ok(Redirect::to("/admin?saved=1").into_response()),
        Err(e) => Ok(page_with(&state, admin, Some((settings_error_message(&e), true))).await?.into_response()),
    }
}

/// Send a tiny prompt through the whole chain, with fallback.
pub async fn test_chain(State(state): State<AppState>, admin: RequireAdmin) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let messages = [ChatMessage::user(tr("admin.test_prompt"))];
    let notice = completion_notice(astra_llm::complete(&state.http, &s, "You are being tested by an administrator.", &messages).await);
    page_with(&state, admin, Some(notice)).await
}

// ---------------------------------------------------------------- profile form

fn presets_json() -> String {
    let list: Vec<_> = PRESETS
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "format": p.format.as_str(),
                "urls": {
                    "anthropic": p.anthropic_url,
                    "openai_chat": p.chat_url,
                    "openai_responses": p.responses_url,
                },
                "formats": p.formats().iter().map(|f| f.as_str()).collect::<Vec<_>>(),
                "needsKey": p.needs_key,
                "keyUrl": p.key_url,
                "label": if p.id == "custom" { tr("admin.preset.custom") } else { p.label.to_owned() },
            })
        })
        .collect();
    serde_json::to_string(&list).expect("json").replace("</", "<\\/")
}

struct FormValues {
    id: String,
    name: String,
    preset: String,
    format: Format,
    base_url: String,
    model: String,
    headers_text: String,
    effort: String,
    server_fallbacks: bool,
    enabled: bool,
}

impl FormValues {
    fn from_profile(p: &Profile) -> Self {
        Self {
            id: p.id.clone(),
            name: p.name.clone(),
            preset: p.preset.clone(),
            format: p.format,
            base_url: p.base_url.clone(),
            model: p.model.clone(),
            headers_text: p.headers.iter().map(|(n, v)| format!("{n}: {v}")).collect::<Vec<_>>().join("\n"),
            effort: p.effort.clone(),
            server_fallbacks: p.server_fallbacks,
            enabled: p.enabled,
        }
    }

    fn new_from_preset(id: &str) -> Self {
        let preset = presets::get(id).unwrap_or(&PRESETS[PRESETS.len() - 1]);
        Self {
            id: String::new(),
            name: if preset.id == "custom" { String::new() } else { preset.label.to_owned() },
            preset: preset.id.to_owned(),
            format: preset.format,
            base_url: preset.url(preset.format).unwrap_or_default().to_owned(),
            model: String::new(),
            headers_text: String::new(),
            effort: if preset.format == Format::Anthropic { "medium".into() } else { String::new() },
            server_fallbacks: preset.id == "anthropic",
            enabled: true,
        }
    }
}

fn profile_page(state: &AppState, admin: RequireAdmin, v: FormValues, key_status: String, notice: Option<(String, bool)>) -> AppResult<Html<String>> {
    let user = MaybeUser(Some(admin.0));
    render(&ProfilePage {
        chrome: Chrome::new(state, &user, "/admin"),
        is_new: v.id.is_empty(),
        presets: PRESETS.iter().map(|p| SelectOpt { value: p.id.into(), label: preset_label(p.id), selected: p.id == v.preset }).collect(),
        formats: Format::ALL.iter().map(|f| SelectOpt { value: f.as_str().into(), label: format_label(*f), selected: *f == v.format }).collect(),
        efforts: EFFORTS
            .iter()
            .map(|e| SelectOpt { value: (*e).into(), label: if e.is_empty() { tr("admin.effort_omit") } else { (*e).into() }, selected: *e == v.effort })
            .collect(),
        id: v.id,
        name: v.name,
        base_url: v.base_url,
        model: v.model,
        headers_text: v.headers_text,
        server_fallbacks: v.server_fallbacks,
        enabled: v.enabled,
        key_status,
        presets_json: presets_json(),
        notice_is_error: notice.as_ref().is_some_and(|(_, err)| *err),
        notice: notice.map(|(m, _)| m),
    })
}

#[derive(Deserialize)]
pub struct NewQuery {
    preset: Option<String>,
}

pub async fn new_profile(State(state): State<AppState>, admin: RequireAdmin, Query(q): Query<NewQuery>) -> AppResult<Html<String>> {
    let v = FormValues::new_from_preset(q.preset.as_deref().unwrap_or("commandcode"));
    profile_page(&state, admin, v, tr("admin.key_none"), None)
}

pub async fn edit_profile(State(state): State<AppState>, admin: RequireAdmin, Path(id): Path<String>) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let p = s.get(&id).ok_or(AppError::NotFound)?;
    profile_page(&state, admin, FormValues::from_profile(&p.profile), key_status(p), None)
}

#[derive(Deserialize)]
pub struct ProfileForm {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    preset: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    headers: String,
    #[serde(default)]
    api_key: String,
    clear_api_key: Option<String>,
    #[serde(default)]
    effort: String,
    server_fallbacks: Option<String>,
    enabled: Option<String>,
}

impl ProfileForm {
    fn values(&self) -> FormValues {
        FormValues {
            id: self.id.clone(),
            name: self.name.clone(),
            preset: self.preset.clone(),
            format: Format::parse(&self.format).unwrap_or(Format::OpenaiChat),
            base_url: self.base_url.clone(),
            model: self.model.clone(),
            headers_text: self.headers.clone(),
            effort: self.effort.clone(),
            server_fallbacks: self.server_fallbacks.is_some(),
            enabled: self.enabled.is_some(),
        }
    }
}

pub async fn save_profile(State(state): State<AppState>, admin: RequireAdmin, Form(f): Form<ProfileForm>) -> AppResult<Response> {
    let headers = match settings::parse_headers(&f.headers) {
        Ok(h) => h,
        Err(e) => return Ok(profile_page(&state, admin, f.values(), String::new(), Some((settings_error_message(&e), true)))?.into_response()),
    };
    let v = f.values();
    let update = ProfileUpdate {
        id: v.id.clone(),
        name: v.name.clone(),
        preset: v.preset.clone(),
        format: v.format,
        base_url: v.base_url.clone(),
        model: v.model.clone(),
        headers,
        effort: if v.format == Format::Anthropic { v.effort.clone() } else { String::new() },
        server_fallbacks: v.format == Format::Anthropic && v.server_fallbacks,
        enabled: v.enabled,
        new_api_key: Some(f.api_key.clone()).filter(|k| !k.trim().is_empty()),
        clear_api_key: f.clear_api_key.is_some(),
    };
    match settings::save_profile(&state.db, &state.secret, &update).await {
        Ok(id) => {
            tracing::info!("admin {} saved LLM profile {id} ({})", admin.0.user.username, v.preset);
            Ok(Redirect::to("/admin?saved=1").into_response())
        }
        Err(e) => Ok(profile_page(&state, admin, v, String::new(), Some((settings_error_message(&e), true)))?.into_response()),
    }
}

#[derive(Deserialize)]
pub struct ActionForm {
    action: String,
}

/// Delete, move up/down, enable/disable or test one profile.
pub async fn profile_action(State(state): State<AppState>, admin: RequireAdmin, Path(id): Path<String>, Form(f): Form<ActionForm>) -> AppResult<Response> {
    let result = match f.action.as_str() {
        "delete" => settings::delete_profile(&state.db, &id).await,
        "up" | "down" => settings::move_profile(&state.db, &id, f.action == "up").await,
        "enable" | "disable" => settings::set_enabled(&state.db, &id, f.action == "enable").await,
        "test" => {
            let s = LlmSettings::load(&state.db, &state.secret).await?;
            let p = s.get(&id).ok_or(AppError::NotFound)?;
            let messages = [ChatMessage::user(tr("admin.test_prompt"))];
            let r = astra_llm::complete_with(&state.http, p, s.max_tokens, "You are being tested by an administrator.", &messages).await;
            return Ok(page_with(&state, admin, Some(completion_notice(r))).await?.into_response());
        }
        _ => return Err(AppError::BadRequest(tr("err.bad_request"))),
    };
    match result {
        Ok(()) => Ok(Redirect::to("/admin").into_response()),
        Err(e) => Ok(page_with(&state, admin, Some((settings_error_message(&e), true))).await?.into_response()),
    }
}

#[derive(Deserialize)]
pub struct ModelsRequest {
    #[serde(default)]
    id: String,
    #[serde(default)]
    format: String,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    api_key: String,
    #[serde(default)]
    headers: String,
}

/// `POST /admin/llm/models`: model ids from the provider in the form. A saved
/// key is only used when the form still points where it was entered for.
pub async fn models(State(state): State<AppState>, _admin: RequireAdmin, Json(r): Json<ModelsRequest>) -> AppResult<Response> {
    let format = Format::parse(&r.format).ok_or_else(|| AppError::BadRequest(tr("err.bad_request")))?;
    let headers = match settings::parse_headers(&r.headers) {
        Ok(h) => h,
        Err(e) => return Ok(Json(json!({ "error": settings_error_message(&e) })).into_response()),
    };
    let profile = Profile {
        id: r.id.clone(),
        name: String::new(),
        preset: "custom".into(),
        format,
        base_url: r.base_url.trim().trim_end_matches('/').to_owned(),
        model: String::new(),
        headers,
        effort: String::new(),
        server_fallbacks: false,
        enabled: true,
    };
    let key = match r.api_key.trim() {
        "" => {
            let s = LlmSettings::load(&state.db, &state.secret).await?;
            s.get(&r.id)
                .filter(|saved| saved.profile.format == format && saved.profile.base_url() == profile.base_url())
                .and_then(|saved| saved.api_key().map(str::to_owned))
        }
        k => Some(k.to_owned()),
    };
    let candidate = ProfileWithKey::new(profile, key);
    Ok(match astra_llm::list_models(&state.http, &candidate).await {
        Ok(models) => Json(json!({ "models": models })).into_response(),
        Err(e) => Json(json!({ "error": llm_error_message(&e) })).into_response(),
    })
}
