//! Public read-only API (PRD 012): the leaderboards as JSON, for other apps
//! of the community. No key and open CORS: the boards are public on
//! `/leaderboard` already, and hidden or blocked users are left out the same
//! way. Discord IDs and internal user ids are never sent. Reference for app
//! developers: `docs/API.md`.
//!
//! | route                          | what |
//! |--------------------------------|------|
//! | `GET /api/public/leaderboard`  | `?board=jlpt|week|cards&level=N4&limit=50&lang=id|en` |

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};

use astra_db::leaderboard::Entry;

use crate::i18n::{self, tr, Lang};
use crate::routes::leaderboard::{self, BOARDS, LEVELS};
use crate::state::AppState;

const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 100;

#[derive(Deserialize, Default)]
pub struct PublicQuery {
    board: Option<String>,
    level: Option<String>,
    limit: Option<String>,
    lang: Option<String>,
}

/// Headers every answer carries, errors included, so browsers can read them.
fn cors(res: &mut Response) {
    let h = res.headers_mut();
    h.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, HeaderValue::from_static("*"));
    h.insert(header::ACCESS_CONTROL_ALLOW_METHODS, HeaderValue::from_static("GET, OPTIONS"));
    h.insert(header::ACCESS_CONTROL_MAX_AGE, HeaderValue::from_static("86400"));
}

fn error(status: StatusCode, message: &str) -> Response {
    let mut res = (status, Json(json!({ "error": message }))).into_response();
    cors(&mut res);
    res
}

pub async fn preflight() -> Response {
    let mut res = StatusCode::NO_CONTENT.into_response();
    cors(&mut res);
    res
}

/// The checked query: board, level (JLPT board only), limit, language.
fn parse(q: &PublicQuery) -> Result<(&'static str, Option<String>, usize, Lang), String> {
    let board = match q.board.as_deref() {
        None | Some("") => "jlpt",
        Some(b) => BOARDS.iter().copied().find(|x| *x == b).ok_or_else(|| format!("board must be one of: {}", BOARDS.join(", ")))?,
    };
    let level = match q.level.as_deref().map(str::to_uppercase) {
        None => None,
        Some(l) if l.is_empty() => None,
        Some(l) if LEVELS.contains(&l.as_str()) => Some(l),
        Some(_) => return Err(format!("level must be one of: {}", LEVELS.join(", "))),
    }
    .filter(|_| board == "jlpt"); // the other boards have no level
    let limit = match q.limit.as_deref() {
        None | Some("") => DEFAULT_LIMIT,
        Some(n) => match n.parse::<usize>() {
            Ok(n) if (1..=MAX_LIMIT).contains(&n) => n,
            _ => return Err(format!("limit must be a number from 1 to {MAX_LIMIT}")),
        },
    };
    let lang = match q.lang.as_deref() {
        None | Some("") => Lang::Id,
        Some(l) => Lang::parse(l).ok_or("lang must be id or en")?,
    };
    Ok((board, level, limit, lang))
}

/// The numbers behind one row, named for its board.
fn score(board: &str, e: &Entry) -> Value {
    match board {
        "week" => json!({ "answers": e.value, "paper": e.extra1, "exam": e.extra2, "practice": e.extra3 }),
        "cards" => json!({ "known": e.value, "kotoba": e.extra1, "bunpou": e.extra2 }),
        _ => json!({
            "correct": e.value,
            "total": e.extra1,
            "percent": (e.value * 1000 / e.extra1.max(1)) as f64 / 10.0,
            "time_ms": e.extra2,
            "finished_at": e.extra3,
        }),
    }
}

/// One board, up to [`MAX_LIMIT`] rows (the limit is applied per request).
async fn build(state: &AppState, board: &'static str, level: Option<String>) -> anyhow::Result<Value> {
    let level = match (board, level) {
        ("jlpt", Some(l)) => l,
        ("jlpt", None) => leaderboard::busiest_level(state).await.map_err(|e| anyhow::anyhow!("{e:?}"))?,
        _ => "N4".to_owned(), // not used by the other boards
    };
    let b = leaderboard::load(state, board, &level).await.map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let rows: Vec<Value> = b
        .entries
        .iter()
        .zip(&b.ranks)
        .take(MAX_LIMIT)
        .map(|(e, rank)| {
            let (value, detail) = leaderboard::texts(board, e);
            json!({
                "rank": rank,
                "name": e.username,
                "avatar": e.avatar_url,
                "score": score(board, e),
                "display": { "value": value, "detail": detail },
            })
        })
        .collect();
    let jlpt = board == "jlpt";
    let now = astra_core::now();
    let title = tr(&format!("lb.board.{board}"));
    Ok(json!({
        "board": board,
        "level": jlpt.then_some(&b.level),
        "week_start": (board == "week").then(|| astra_core::time::wib_week_start(now)),
        "lang": i18n::current().code(),
        "title": if jlpt { format!("{title} · {}", b.level) } else { title },
        "note": b.note,
        "url": format!("{}{}", state.config.public_url.trim_end_matches('/'), leaderboard::href(board, jlpt.then_some(b.level.as_str()))),
        "generated_at": now * 1000,
        "total": b.entries.len(),
        "rows": rows,
    }))
}

pub async fn leaderboard(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<PublicQuery>) -> Response {
    let now = astra_core::now();
    if let Err(wait) = state.public_api.allow(&crate::superadmin::client(&headers), now) {
        let mut res = error(StatusCode::TOO_MANY_REQUESTS, "too many requests, try again later");
        res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(wait.max(1)));
        return res;
    }
    let (board, level, limit, lang) = match parse(&q) {
        Ok(p) => p,
        Err(message) => return error(StatusCode::BAD_REQUEST, &message),
    };
    let key = format!("{board}|{}|{}", level.as_deref().unwrap_or(""), lang.code());
    let answer = match state.public_api.cached(&key, now) {
        Some(v) => v,
        None => match i18n::with_lang(lang, build(&state, board, level)).await {
            Ok(v) => state.public_api.store(key, v, now),
            Err(e) => {
                tracing::error!("public leaderboard: {e:#}");
                return error(StatusCode::INTERNAL_SERVER_ERROR, "internal error");
            }
        },
    };
    let mut body = (*answer).clone();
    if let Some(rows) = body.get_mut("rows").and_then(Value::as_array_mut) {
        rows.truncate(limit);
    }
    let mut res = Json(body).into_response();
    cors(&mut res);
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=60"));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(board: &str, level: &str, limit: &str, lang: &str) -> PublicQuery {
        let s = |v: &str| (!v.is_empty()).then(|| v.to_owned());
        PublicQuery { board: s(board), level: s(level), limit: s(limit), lang: s(lang) }
    }

    #[test]
    fn checks_the_query() {
        assert_eq!(parse(&q("", "", "", "")).unwrap(), ("jlpt", None, DEFAULT_LIMIT, Lang::Id));
        assert_eq!(parse(&q("jlpt", "n3", "10", "en")).unwrap(), ("jlpt", Some("N3".into()), 10, Lang::En));
        assert_eq!(parse(&q("week", "N3", "", "")).unwrap().1, None, "only the JLPT board has levels");
        assert!(parse(&q("nope", "", "", "")).is_err());
        assert!(parse(&q("", "N6", "", "")).is_err());
        assert!(parse(&q("", "", "0", "")).is_err());
        assert!(parse(&q("", "", "101", "")).is_err());
        assert!(parse(&q("", "", "x", "")).is_err());
        assert!(parse(&q("", "", "", "jp")).is_err());
    }

    #[test]
    fn scores_are_named_per_board() {
        let e = Entry { user_id: 7, username: "a".into(), avatar_url: None, value: 60, extra1: 77, extra2: 3_723_000, extra3: 1 };
        let s = score("jlpt", &e);
        assert_eq!((s["correct"].as_i64(), s["total"].as_i64(), s["percent"].as_f64()), (Some(60), Some(77), Some(77.9)));
        assert_eq!(score("week", &e)["practice"], 1);
        assert_eq!(score("cards", &e)["kotoba"], 77);
        assert!(!score("jlpt", &e).to_string().contains("user_id"));
    }
}
