//! JSON endpoints used by `assets/astra.js`.

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use astra_db::users;

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, Lang, LANG_COOKIE};
use crate::session::{set_cookie, MaybeUser};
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
