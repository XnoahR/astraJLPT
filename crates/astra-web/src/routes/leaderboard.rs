//! Leaderboard (PRD 012), MVC style: model = `astra_db::leaderboard`,
//! view = `templates/leaderboard.html`.
//!
//! | route                            | what |
//! |----------------------------------|------|
//! | `GET  /leaderboard`              | `?board=jlpt&level=N4` (best JLPT-type exam), `?board=week`, `?board=cards` |
//! | `POST /leaderboard/visibility`   | `hidden=1|0`: the user leaves or rejoins the boards |

use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;

use astra_core::fmt_duration;
use astra_db::leaderboard::{self, Entry};

use crate::error::AppResult;
use crate::i18n::{tr, tr_with};
use crate::session::{MaybeUser, RequireUser};
use crate::state::AppState;
use crate::views::*;

/// Rows shown before the viewer's own place.
const TOP: usize = 50;
const LEVELS: [&str; 5] = ["N5", "N4", "N3", "N2", "N1"];
const BOARDS: [&str; 3] = ["jlpt", "week", "cards"];

#[derive(Deserialize, Default)]
pub struct BoardQuery {
    board: Option<String>,
    level: Option<String>,
}

fn href(board: &str, level: Option<&str>) -> String {
    match level {
        Some(l) => format!("/leaderboard?board={board}&level={l}"),
        None => format!("/leaderboard?board={board}"),
    }
}

/// Competition ranking: equal results share a place (1, 1, 3).
fn ranks(entries: &[Entry], same: impl Fn(&Entry, &Entry) -> bool) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(entries.len());
    for (i, e) in entries.iter().enumerate() {
        let r = if i > 0 && same(&entries[i - 1], e) { out[i - 1] } else { i + 1 };
        out.push(r);
    }
    out
}

pub async fn page(State(state): State<AppState>, user: MaybeUser, Query(q): Query<BoardQuery>) -> AppResult<Response> {
    let Some(me) = user.0.clone() else {
        let page = MessagePage { chrome: Chrome::new(&state, &user, "/leaderboard"), title: tr("lb.title"), message: tr("lb.login_needed") };
        return Ok(render(&page)?.into_response());
    };
    let board = q.board.as_deref().filter(|b| BOARDS.contains(b)).unwrap_or("jlpt");
    let level = match q.level.as_deref().filter(|l| LEVELS.contains(l)) {
        Some(l) => l.to_owned(),
        None => astra_db::exam::recent_finished(&state.db, me.user.id, 1)
            .await?
            .first()
            .map(|s| s.level.clone())
            .filter(|l| LEVELS.contains(&l.as_str()))
            .unwrap_or_else(|| "N4".into()),
    };

    let (entries, note, empty, empty_href, empty_action) = match board {
        "week" => {
            let monday = astra_core::time::wib_week_start(astra_core::now());
            let e = leaderboard::week(&state.db, &monday).await?;
            (e, tr_with("lb.week_note", &[("date", &monday)]), tr("lb.empty.week"), "/latihan", tr("lb.go.practice"))
        }
        "cards" => (leaderboard::known_cards(&state.db).await?, tr("lb.cards_note"), tr("lb.empty.cards"), "/latihan", tr("lb.go.practice")),
        _ => (
            leaderboard::exams(&state.db, &level).await?,
            tr_with("lb.jlpt_note", &[("level", &level)]),
            tr_with("lb.empty.jlpt", &[("level", &level)]),
            "/jlpt",
            tr("lb.go.exam"),
        ),
    };
    let ranked = match board {
        "jlpt" => ranks(&entries, |a, b| a.value * b.extra1 == b.value * a.extra1),
        _ => ranks(&entries, |a, b| a.value == b.value),
    };
    let row = |e: &Entry, rank: usize| {
        let (value, sub) = match board {
            "week" => (
                e.value.to_string(),
                tr_with("lb.week_sub", &[("paper", &e.extra1.to_string()), ("exam", &e.extra2.to_string()), ("latihan", &e.extra3.to_string())]),
            ),
            "cards" => (e.value.to_string(), tr_with("lb.cards_sub", &[("kotoba", &e.extra1.to_string()), ("bunpou", &e.extra2.to_string())])),
            _ => (
                format!("{}%", (e.value * 100 + e.extra1 / 2) / e.extra1.max(1)),
                tr_with(
                    "lb.jlpt_sub",
                    &[("correct", &e.value.to_string()), ("total", &e.extra1.to_string()), ("time", &fmt_duration(e.extra2 / 1000)), ("date", &crate::labels::date(e.extra3))],
                ),
            ),
        };
        LeaderRow {
            rank,
            name: e.username.clone(),
            initial: e.username.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()),
            avatar: e.avatar_url.clone(),
            value,
            sub,
            me: e.user_id == me.user.id,
        }
    };
    let rows: Vec<LeaderRow> = entries.iter().zip(&ranked).take(TOP).map(|(e, r)| row(e, *r)).collect();
    let own = entries
        .iter()
        .zip(&ranked)
        .enumerate()
        .find(|(i, (e, _))| *i >= TOP && e.user_id == me.user.id)
        .map(|(_, (e, r))| row(e, *r));
    let on_board = entries.iter().any(|e| e.user_id == me.user.id);

    let page = LeaderboardPage {
        chrome: Chrome::new(&state, &user, &href(board, (board == "jlpt").then_some(level.as_str()))),
        tabs: BOARDS
            .iter()
            .map(|b| LeaderTab { href: href(b, (*b == "jlpt").then_some(level.as_str())), label: tr(&format!("lb.board.{b}")), current: *b == board })
            .collect(),
        levels: if board == "jlpt" {
            LEVELS.iter().map(|l| LeaderTab { href: href("jlpt", Some(l)), label: (*l).to_owned(), current: *l == level }).collect()
        } else {
            Vec::new()
        },
        note,
        rows,
        own,
        empty,
        empty_href,
        empty_action,
        hidden: me.user.leaderboard_hidden,
        self_note: if me.user.leaderboard_hidden {
            tr("lb.self.hidden")
        } else if on_board {
            tr("lb.self.shown")
        } else {
            tr("lb.self.not_yet")
        },
        back: href(board, (board == "jlpt").then_some(level.as_str())),
    };
    Ok(render(&page)?.into_response())
}

#[derive(Deserialize)]
pub struct VisibilityForm {
    hidden: String,
    back: Option<String>,
}

pub async fn visibility(State(state): State<AppState>, RequireUser(me): RequireUser, Form(f): Form<VisibilityForm>) -> AppResult<Response> {
    astra_db::users::set_leaderboard_hidden(&state.db, me.user.id, f.hidden == "1").await?;
    let back = f.back.filter(|b| b.starts_with("/leaderboard") && !b.contains("//")).unwrap_or_else(|| "/leaderboard".into());
    Ok(Redirect::to(&back).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(value: i64, extra1: i64) -> Entry {
        Entry { user_id: 0, username: String::new(), avatar_url: None, value, extra1, extra2: 0, extra3: 0 }
    }

    #[test]
    fn equal_results_share_a_place() {
        let list = [e(9, 0), e(9, 0), e(7, 0), e(5, 0), e(5, 0)];
        assert_eq!(ranks(&list, |a, b| a.value == b.value), [1, 1, 3, 4, 4]);
        // Exams compare percentages: 60/75 = 48/60.
        let exams = [e(60, 75), e(48, 60), e(30, 75)];
        assert_eq!(ranks(&exams, |a, b| a.value * b.extra1 == b.value * a.extra1), [1, 1, 3]);
    }
}
