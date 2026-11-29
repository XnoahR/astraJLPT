//! Endpoints for the community's Discord bot (PRD 012). They answer only with
//! `Authorization: Bearer <ASTRA_BOT_TOKEN>`; without a configured token they
//! do not exist (404).
//!
//! | route                              | what |
//! |------------------------------------|------|
//! | `GET /api/bot/leaderboard.png`     | top of a board as an image (`?board=jlpt|week|cards&level=N4&top=10`) |
//! | `GET /api/bot/leaderboard`         | the same rows as JSON |

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::card::{self, Card, CardRow};
use crate::error::{AppError, AppResult};
use crate::i18n::tr;
use crate::routes::leaderboard::{self, Board, LEVELS};
use crate::state::AppState;

const DEFAULT_TOP: usize = 10;
const MAX_TOP: usize = 15;

fn authorized(state: &AppState, headers: &HeaderMap) -> AppResult<()> {
    let Some(token) = state.config.bot_token.as_deref() else { return Err(AppError::NotFound) };
    let sent = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    // Compare digests: equal length, no early exit on the secret itself.
    if Sha256::digest(sent.as_bytes()) == Sha256::digest(token.as_bytes()) {
        Ok(())
    } else {
        Err(AppError::Unauthorized)
    }
}

#[derive(Deserialize, Default)]
pub struct BotQuery {
    board: Option<String>,
    level: Option<String>,
    top: Option<usize>,
}

async fn board(state: &AppState, q: &BotQuery) -> AppResult<(Board, usize)> {
    let level = match q.level.as_deref().map(str::to_uppercase).filter(|l| LEVELS.contains(&l.as_str())) {
        Some(l) => l,
        None => leaderboard::busiest_level(state).await?,
    };
    let b = leaderboard::load(state, q.board.as_deref().unwrap_or("jlpt"), &level).await?;
    Ok((b, q.top.unwrap_or(DEFAULT_TOP).clamp(1, MAX_TOP)))
}

fn title(b: &Board) -> String {
    let name = tr(&format!("lb.board.{}", b.board));
    if b.board == "jlpt" { format!("{name} · {}", b.level) } else { name }
}

/// Discord avatar, if it loads quickly. Only Discord's CDN is fetched.
async fn avatar(http: reqwest::Client, url: String) -> Option<image::RgbaImage> {
    if !url.starts_with("https://cdn.discordapp.com/") {
        return None;
    }
    let res = http.get(&url).timeout(std::time::Duration::from_secs(3)).send().await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let bytes = res.bytes().await.ok()?;
    if bytes.len() > 2_000_000 {
        return None;
    }
    image::load_from_memory(&bytes).ok().map(|i| i.to_rgba8())
}

pub async fn leaderboard_png(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<BotQuery>) -> AppResult<Response> {
    authorized(&state, &headers)?;
    let (b, top) = board(&state, &q).await?;
    let entries: Vec<_> = b.entries.iter().zip(&b.ranks).take(top).collect();

    let mut fetches = tokio::task::JoinSet::new();
    for (i, (e, _)) in entries.iter().enumerate() {
        if let Some(url) = e.avatar_url.clone() {
            let http = state.http.clone();
            fetches.spawn(async move { (i, avatar(http, url).await) });
        }
    }
    let mut avatars: Vec<Option<image::RgbaImage>> = vec![None; entries.len()];
    while let Some(Ok((i, img))) = fetches.join_next().await {
        avatars[i] = img;
    }

    let rows = entries
        .iter()
        .zip(avatars)
        .map(|((e, rank), avatar)| {
            let (value, sub) = leaderboard::texts(b.board, e);
            CardRow { rank: **rank, name: e.username.clone(), initial: leaderboard::initial(&e.username), sub, value, avatar }
        })
        .collect();
    let host = state.config.public_url.split("://").nth(1).unwrap_or(&state.config.public_url).trim_end_matches('/');
    let card = Card {
        kicker: format!("astraJLPT · 順位 · {}", tr("lb.title")),
        title: title(&b),
        note: b.note.clone(),
        rows,
        empty: tr(match b.board {
            "week" => "lb.empty.week",
            "cards" => "lb.empty.cards",
            _ => "lb.card_empty",
        }),
        footer: format!("{host}{} · {} WIB", leaderboard::href(b.board, (b.board == "jlpt").then_some(b.level.as_str())), astra_core::time::wib_datetime(astra_core::now())),
    };
    let png = tokio::task::spawn_blocking(move || card::render(&card)).await.map_err(anyhow::Error::from)??;
    let mut res = png.into_response();
    res.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(res)
}

pub async fn leaderboard_json(State(state): State<AppState>, headers: HeaderMap, Query(q): Query<BotQuery>) -> AppResult<Response> {
    authorized(&state, &headers)?;
    let (b, top) = board(&state, &q).await?;
    let rows: Vec<_> = b
        .entries
        .iter()
        .zip(&b.ranks)
        .take(top)
        .map(|(e, rank)| {
            let (value, sub) = leaderboard::texts(b.board, e);
            json!({ "rank": rank, "name": e.username, "avatar": e.avatar_url, "value": value, "detail": sub })
        })
        .collect();
    let url = format!("{}{}", state.config.public_url.trim_end_matches('/'), leaderboard::href(b.board, (b.board == "jlpt").then_some(b.level.as_str())));
    Ok(Json(json!({ "board": b.board, "level": b.level, "title": title(&b), "note": b.note, "url": url, "rows": rows })).into_response())
}
