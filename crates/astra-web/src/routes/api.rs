//! JSON endpoints used by `assets/astra.js`.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use astra_db::activity::Event;
use astra_db::{progress, users};

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, Lang, LANG_COOKIE};
use crate::session::{set_cookie, MaybeUser, RequireUser};
use crate::state::AppState;

pub const LANG_COOKIE_MAX_AGE: i64 = 365 * 24 * 3600;

#[derive(Deserialize)]
pub struct LangRequest {
    lang: String,
}

/// Switch the UI language: cookie for everyone, plus the account when logged in.
pub async fn set_lang(
    State(state): State<AppState>,
    user: MaybeUser,
    Json(req): Json<LangRequest>,
) -> AppResult<Response> {
    let lang = Lang::parse(&req.lang).ok_or_else(|| AppError::BadRequest(tr("err.bad_lang")))?;
    if let Some(u) = &user.0 {
        users::set_lang(&state.db, u.user.id, lang.code()).await?;
    }
    let cookie = set_cookie(LANG_COOKIE, lang.code(), LANG_COOKIE_MAX_AGE, state.config.secure_cookies());
    Ok(([(header::SET_COOKIE, cookie)], StatusCode::NO_CONTENT).into_response())
}

#[derive(Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProgressKind {
    /// The visitor's latest version of this paper.
    #[default]
    Current,
    /// A version the browser dropped in a conflict; keep it in history.
    Archive,
}

#[derive(Deserialize)]
pub struct ProgressRequest {
    #[serde(default)]
    kind: ProgressKind,
    paper: Option<Value>,
    timer: Option<Value>,
    /// `updatedAt` of the server version the browser last saw.
    base: Option<i64>,
    /// Whether the answers differ from that version.
    #[serde(default = "yes", rename = "answersChanged")]
    answers_changed: bool,
    /// When the browser last changed an answer (unix ms).
    #[serde(rename = "changedAt")]
    changed_at: Option<i64>,
    reason: Option<String>,
}

fn yes() -> bool {
    true
}

/// Save reader progress for one paper (sent by assets/progress.js).
/// Answers 409 with the server copy when another device's version wins.
pub async fn save_progress(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(unit): Path<String>,
    Json(req): Json<ProgressRequest>,
) -> AppResult<Response> {
    let reader_unit = state.reader.get(&unit).ok_or(AppError::NotFound)?;
    let paper_ok = match &req.paper {
        None | Some(Value::Null) => true,
        Some(Value::Object(m)) => m.get("answers").is_none_or(Value::is_object),
        Some(_) => false,
    };
    let timer_ok = matches!(&req.timer, None | Some(Value::Null) | Some(Value::Object(_)));
    if !paper_ok || !timer_ok {
        return Err(AppError::BadRequest(tr("err.bad_progress")));
    }
    let to_json = |v: &Option<Value>| v.as_ref().filter(|v| !v.is_null()).map(Value::to_string);
    let (paper_json, timer_json) = (to_json(&req.paper), to_json(&req.timer));
    let snapshot = progress::Snapshot { paper_json: paper_json.as_deref(), timer_json: timer_json.as_deref() };

    if req.kind == ProgressKind::Archive {
        let reason = match req.reason.as_deref() {
            Some("import") => "import",
            _ => "conflict",
        };
        progress::archive(&state.db, user.user.id, &reader_unit.unit, &snapshot, reason).await?;
        return Ok(Json(json!({ "archived": true })).into_response());
    }

    let summary = reader_unit.summarize(req.paper.as_ref().unwrap_or(&Value::Null));
    let counts = progress::Counts {
        total: summary.all.total.into(),
        answered: summary.all.answered.into(),
        correct: summary.all.correct.into(),
        first_total: summary.first_total.into(),
        first_correct: summary.first_correct.into(),
        elapsed_ms: req.timer.as_ref().and_then(|t| t.get("elapsed")).and_then(Value::as_f64).map(|e| e as i64),
    };
    let before = progress::get(&state.db, user.user.id, &reader_unit.unit).await?;
    // Opening a paper makes the reader write an empty record; don't create rows for that.
    if counts.answered == 0 && before.is_none() {
        return Ok(Json(json!({ "updatedAt": 0 })).into_response());
    }
    let change = progress::Change { base: req.base, answers_changed: req.answers_changed, changed_at: req.changed_at };
    match progress::save(&state.db, user.user.id, &reader_unit.unit, &snapshot, counts, change).await? {
        progress::SaveOutcome::Saved { updated_at } => {
            // Questions answered now that were not answered before (weekly leaderboard).
            let old = before.as_ref().and_then(|p| p.paper_json.as_deref()).and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null);
            let had: std::collections::HashSet<String> =
                reader_unit.answers(&old).into_iter().filter(|a| a.selected.is_some()).map(|a| a.id).collect();
            let new = reader_unit
                .answers(req.paper.as_ref().unwrap_or(&Value::Null))
                .into_iter()
                .filter(|a| a.selected.is_some() && a.key.is_some() && !had.contains(&a.id))
                .count() as i64;
            if new > 0 || before.as_ref().is_some_and(|p| p.answered != counts.answered) {
                let label = crate::labels::unit_title(reader_unit);
                let detail = json!({ "answered": counts.answered, "total": counts.total, "correct": counts.correct });
                crate::track::event(&state, user.user.id, Event { kind: "paper", reference: &reader_unit.unit, label: Some(&label), detail: Some(detail), ..Event::default() }).await;
                crate::track::answers(&state, user.user.id, "paper", new).await;
            }
            Ok(Json(json!({ "updatedAt": updated_at })).into_response())
        }
        progress::SaveOutcome::ServerNewer(p) => {
            let parse = |s: &Option<String>| s.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null);
            let body = json!({ "server": { "paper": parse(&p.paper_json), "timer": parse(&p.timer_json), "updatedAt": p.updated_at } });
            Ok((StatusCode::CONFLICT, Json(body)).into_response())
        }
    }
}
