//! Admin page: choose the LLM provider, model and API key.

use axum::extract::{Query, State};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;

use astra_db::llm_log;
use astra_llm::settings::{self, ANTHROPIC_DEFAULT_MODEL, EFFORTS};
use astra_llm::{ChatMessage, LlmSettings, Provider, SettingsUpdate};

use crate::error::AppResult;
use crate::session::{MaybeUser, RequireAdmin};
use crate::state::AppState;
use crate::views::{render, AdminPage, Chrome, SelectOpt, UsageView};

async fn page_with(
    state: &AppState,
    admin: RequireAdmin,
    notice: Option<(String, bool)>,
) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let usage = llm_log::daily_usage(&state.db, 14)
        .await?
        .into_iter()
        .map(|u| UsageView { day: u.day, calls: u.calls, input_tokens: u.input_tokens, output_tokens: u.output_tokens })
        .collect();
    let status = match s.check_ready() {
        Ok(()) => format!("Aktif: {} · model {}", s.provider.label(), s.model()),
        Err(why) => why,
    };
    let key_status = match s.key_hint() {
        Some(hint) => format!("Tersimpan ({hint})"),
        None if s.key_unreadable => "Tersimpan, tapi tidak bisa dibuka".into(),
        None if s.key_other_scope => {
            "Key tersimpan untuk provider/base URL lain dan tidak dipakai. Masukkan key untuk pengaturan ini".into()
        }
        None => "Belum ada".into(),
    };
    let user = MaybeUser(Some(admin.0));
    render(&AdminPage {
        chrome: Chrome::new(state, &user),
        providers: Provider::ALL
            .iter()
            .map(|p| SelectOpt { value: p.as_str().into(), label: p.label().into(), selected: *p == s.provider })
            .collect(),
        efforts: EFFORTS
            .iter()
            .map(|e| SelectOpt {
                value: (*e).into(),
                label: if e.is_empty() { "(jangan dikirim)".into() } else { (*e).into() },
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
        key_unreadable: s.key_unreadable,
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

pub async fn page(
    State(state): State<AppState>,
    admin: RequireAdmin,
    Query(q): Query<PageQuery>,
) -> AppResult<Html<String>> {
    let notice = q.saved.map(|_| ("Pengaturan tersimpan.".to_owned(), false));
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
    let parsed = (f.max_tokens.trim().parse::<u32>(), f.daily_limit.trim().parse::<i64>());
    let (Ok(max_tokens), Ok(daily_limit)) = parsed else {
        let notice = Some(("max_tokens dan batas harian harus berupa angka.".to_owned(), true));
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
        Err(e) => Ok(page_with(&state, admin, Some((format!("{e:#}"), true))).await?.into_response()),
    }
}

/// Send a tiny prompt with the saved settings and show what came back.
pub async fn test(State(state): State<AppState>, admin: RequireAdmin) -> AppResult<Html<String>> {
    let s = LlmSettings::load(&state.db, &state.secret).await?;
    let messages = [ChatMessage::user("Balas dengan satu kalimat pendek: 「テスト成功」 dan artinya.")];
    let notice = match astra_llm::complete(&state.http, &s, "Kamu sedang dites oleh admin.", &messages).await {
        Ok(c) => (
            format!(
                "Berhasil ({}; token masuk {} / keluar {}): {}",
                c.model,
                c.input_tokens.map(|t| t.to_string()).unwrap_or_else(|| "?".into()),
                c.output_tokens.map(|t| t.to_string()).unwrap_or_else(|| "?".into()),
                c.text
            ),
            false,
        ),
        Err(e) => (format!("Gagal: {e}"), true),
    };
    page_with(&state, admin, Some(notice)).await
}
