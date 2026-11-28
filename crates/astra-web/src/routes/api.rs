//! JSON endpoints used by `static/play.js` (and the leaderboard for anything else).

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use astra_core::content::{Unit, LEVELS};
use astra_core::grading::{grade, GradeResult};
use astra_core::{fmt_duration, now};
use astra_db::attempts::{self, Attempt};
use astra_db::{llm_log, stats};
use astra_llm::explain::{self, MAX_FOLLOWUP_CHARS, MAX_THREAD};
use astra_llm::{LlmError, LlmSettings};

use crate::error::{AppError, AppResult};
use crate::session::{CurrentUser, RequireUser};
use crate::state::AppState;

// ---------------------------------------------------------------- attempts

#[derive(Deserialize)]
pub struct StartRequest {
    unit: String,
}

#[derive(Serialize)]
pub struct StartResponse {
    attempt_id: i64,
    started_at: i64,
}

pub async fn start_attempt(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Json(req): Json<StartRequest>,
) -> AppResult<Json<StartResponse>> {
    let unit = state.catalog.get(&req.unit).ok_or(AppError::NotFound)?;
    let attempt = attempts::start(&state.db, user.user.id, &unit.id, &unit.level).await?;
    Ok(Json(StartResponse { attempt_id: attempt.id, started_at: attempt.started_at }))
}

#[derive(Deserialize)]
pub struct SubmitRequest {
    /// question id -> 1-based choice
    answers: HashMap<String, u8>,
}

#[derive(Serialize)]
pub struct ItemResult {
    question_id: String,
    choice: Option<u8>,
    key: u8,
    correct: bool,
    /// Trusted editorial HTML.
    explanation_html: Option<String>,
}

#[derive(Serialize)]
pub struct GradeResponse {
    score: u32,
    total: u32,
    attempt_id: Option<i64>,
    duration_s: Option<i64>,
    /// `Some(true)` when this result went on the leaderboard.
    ranked: Option<bool>,
    items: Vec<ItemResult>,
}

fn item_results(unit: &Unit, result: &GradeResult) -> Vec<ItemResult> {
    result
        .items
        .iter()
        .map(|it| ItemResult {
            question_id: it.question_id.clone(),
            choice: it.choice,
            key: it.key,
            correct: it.correct,
            explanation_html: unit.question(&it.question_id).and_then(|(_, q)| q.explanation_html.clone()),
        })
        .collect()
}

async fn owned_attempt(state: &AppState, user: &CurrentUser, id: i64) -> AppResult<Attempt> {
    let attempt = attempts::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    if attempt.user_id != user.user.id {
        return Err(AppError::Forbidden);
    }
    Ok(attempt)
}

pub async fn submit_attempt(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<i64>,
    Json(req): Json<SubmitRequest>,
) -> AppResult<Json<GradeResponse>> {
    let attempt = owned_attempt(&state, &user, id).await?;
    let unit = state.catalog.get(&attempt.unit).ok_or(AppError::NotFound)?;
    let result = grade(unit, &req.answers);
    let finished = attempts::finish(&state.db, &attempt, &result)
        .await?
        .ok_or_else(|| AppError::Conflict("Percobaan ini sudah dikumpulkan.".into()))?;

    if finished.ranked {
        announce(&state, &user.user.username, unit, result.score, result.total, finished.duration_s);
    }
    Ok(Json(GradeResponse {
        score: result.score,
        total: result.total,
        attempt_id: Some(attempt.id),
        duration_s: Some(finished.duration_s),
        ranked: Some(finished.ranked),
        items: item_results(unit, &result),
    }))
}

#[derive(Deserialize)]
pub struct GuestGradeRequest {
    unit: String,
    answers: HashMap<String, u8>,
}

/// Grading without login. Nothing is stored and nothing reaches the leaderboard.
pub async fn grade_guest(
    State(state): State<AppState>,
    Json(req): Json<GuestGradeRequest>,
) -> AppResult<Json<GradeResponse>> {
    let unit = state.catalog.get(&req.unit).ok_or(AppError::NotFound)?;
    let result = grade(unit, &req.answers);
    Ok(Json(GradeResponse {
        score: result.score,
        total: result.total,
        attempt_id: None,
        duration_s: None,
        ranked: None,
        items: item_results(unit, &result),
    }))
}

/// Post a ranked result to the configured Discord channel webhook.
fn announce(state: &AppState, username: &str, unit: &Unit, score: u32, total: u32, duration_s: i64) {
    let Some(url) = state.config.discord_webhook_url.clone() else { return };
    let name: String = username
        .chars()
        .flat_map(|c| match c {
            '*' | '_' | '~' | '|' | '`' | '>' => vec!['\\', c],
            c => vec![c],
        })
        .collect();
    let content = format!(
        "**{name}** menyelesaikan **{} · {}**: {score}/{total} dalam {}\n<{}/leaderboard/{}>",
        unit.level,
        unit.title,
        fmt_duration(duration_s),
        state.config.public_url,
        unit.id
    );
    let http = state.http.clone();
    tokio::spawn(async move {
        let body = json!({ "content": content, "allowed_mentions": { "parse": [] } });
        if let Err(e) = http.post(url).json(&body).send().await.and_then(|r| r.error_for_status()) {
            tracing::warn!("discord webhook: {e}");
        }
    });
}

// ---------------------------------------------------------------- AI explanations

#[derive(Deserialize)]
pub struct ExplainRequest {
    question_id: String,
    /// The explanation being followed up on.
    parent_id: Option<i64>,
    followup: Option<String>,
}

#[derive(Serialize)]
pub struct ExplainResponse {
    id: i64,
    text: String,
    cached: bool,
    /// Explanations left today; `None` for admins.
    remaining: Option<i64>,
}

pub async fn explain(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(attempt_id): Path<i64>,
    Json(req): Json<ExplainRequest>,
) -> AppResult<Json<ExplainResponse>> {
    let attempt = owned_attempt(&state, &user, attempt_id).await?;
    if attempt.finished_at.is_none() {
        return Err(AppError::BadRequest("Kumpulkan jawaban dulu sebelum minta penjelasan.".into()));
    }
    let unit = state.catalog.get(&attempt.unit).ok_or(AppError::NotFound)?;
    let (section, question) = unit.question(&req.question_id).ok_or(AppError::NotFound)?;
    let choice = attempts::answer_choice(&state.db, attempt.id, &question.id)
        .await?
        .ok_or_else(|| AppError::BadRequest("Soal ini tidak dinilai di percobaan ini.".into()))?;

    let settings = LlmSettings::load(&state.db, &state.secret).await?;
    settings.check_ready().map_err(AppError::Unavailable)?;
    let provider = settings.provider.as_str();
    let model = settings.model().to_owned();

    let followup = req.followup.as_deref().map(str::trim).filter(|f| !f.is_empty());
    if followup.is_some_and(|f| f.chars().count() > MAX_FOLLOWUP_CHARS) {
        return Err(AppError::BadRequest(format!("Pertanyaan maksimal {MAX_FOLLOWUP_CHARS} karakter.")));
    }
    if followup.is_some() != req.parent_id.is_some() {
        return Err(AppError::BadRequest("Pertanyaan lanjutan butuh penjelasan sebelumnya.".into()));
    }

    // A first explanation is shared between users with the same choice.
    if req.parent_id.is_none() {
        if let Some(hit) = llm_log::find_cached(&state.db, &unit.id, &question.id, choice, provider, &model).await? {
            return Ok(Json(ExplainResponse { id: hit.id, text: hit.response, cached: true, remaining: None }));
        }
    }

    let used = if user.is_admin {
        0
    } else {
        let today = now() - now().rem_euclid(86_400);
        let used = llm_log::count_since(&state.db, user.user.id, today).await?;
        if used >= settings.daily_limit {
            return Err(AppError::TooManyRequests(format!(
                "Batas penjelasan AI hari ini sudah habis ({} per hari).",
                settings.daily_limit
            )));
        }
        used
    };

    let thread = match req.parent_id {
        None => Vec::new(),
        Some(parent) => {
            let thread = llm_log::thread(&state.db, parent, MAX_THREAD).await?;
            let belongs = thread.last().is_some_and(|last| last.id == parent)
                && thread.first().is_some_and(|root| root.followup.is_none())
                && thread.iter().all(|r| r.unit == unit.id && r.question_id == question.id)
                && thread.iter().filter(|r| r.followup.is_some()).all(|r| r.user_id == user.user.id);
            if !belongs {
                return Err(AppError::BadRequest("Percakapan tidak cocok dengan soal ini.".into()));
            }
            if thread.len() >= MAX_THREAD {
                return Err(AppError::BadRequest("Percakapan untuk soal ini sudah terlalu panjang.".into()));
            }
            thread
        }
    };

    let prompt = explain::question_prompt(unit, section, question, choice);
    let messages = explain::messages(prompt, &thread, followup);
    let system = explain::system_prompt(&settings.language);
    let completion = astra_llm::complete(&state.http, &settings, &system, &messages).await.map_err(|e| match e {
        LlmError::NotReady(m) => AppError::Unavailable(m),
        other => {
            tracing::warn!("LLM ({provider}/{model}): {other}");
            AppError::BadGateway(other.to_string())
        }
    })?;

    let id = llm_log::insert(
        &state.db,
        llm_log::NewExplanation {
            user_id: user.user.id,
            parent_id: req.parent_id,
            unit: &unit.id,
            question_id: &question.id,
            choice,
            provider,
            model: &model,
            followup,
            response: &completion.text,
            input_tokens: completion.input_tokens,
            output_tokens: completion.output_tokens,
        },
    )
    .await?;

    Ok(Json(ExplainResponse {
        id,
        text: completion.text,
        cached: false,
        remaining: (!user.is_admin).then(|| (settings.daily_limit - used - 1).max(0)),
    }))
}

// ---------------------------------------------------------------- leaderboard

#[derive(Deserialize)]
pub struct LeaderboardQuery {
    unit: Option<String>,
    level: Option<String>,
}

pub async fn leaderboard(
    State(state): State<AppState>,
    Query(q): Query<LeaderboardQuery>,
) -> AppResult<Json<serde_json::Value>> {
    if let Some(unit) = q.unit {
        let unit = state.catalog.get(&unit).ok_or(AppError::NotFound)?;
        let rows = stats::unit_leaderboard(&state.db, &unit.id, 100).await?;
        let rows: Vec<_> = rows
            .iter()
            .map(|r| json!({ "username": r.username, "score": r.score, "total": r.total, "duration_s": r.duration_s }))
            .collect();
        return Ok(Json(json!({ "unit": unit.id, "rows": rows })));
    }
    let level = q.level.filter(|l| LEVELS.contains(&l.as_str()));
    let rows = stats::global_leaderboard(&state.db, level.as_deref(), 100).await?;
    let rows: Vec<_> = rows
        .iter()
        .map(|r| json!({ "username": r.username, "points": r.points, "questions": r.questions, "units": r.units }))
        .collect();
    Ok(Json(json!({ "level": level, "rows": rows })))
}
