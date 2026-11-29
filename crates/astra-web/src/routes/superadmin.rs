//! Superadmin console (PRD 010), MVC style: model = `astra_db::users`,
//! view = `templates/superadmin_*.html`, guard = `crate::superadmin`.
//!
//! | route                          | what |
//! |--------------------------------|------|
//! | `GET  /admin/raychi`           | password form, or the user list (`?q=`, `?filter=`, `?page=`) |
//! | `POST /admin/raychi/login`     | check the password, start a console session |
//! | `POST /admin/raychi/logout`    | end it |
//! | `GET  /admin/raychi/u/{id}`    | one user: activity, role, block |
//! | `POST /admin/raychi/u/{id}`    | `action=role&role=user|admin`, `action=block`, `action=unblock` |
//! | `GET  /admin/raychi/u/{id}/paper/{unit}` | the user's answer to every question of a paper |
//! | `GET  /admin/raychi/u/{id}/exam/{exam}`  | the review page of one of the user's JLPT mode exams |
//! | `GET  /admin/raychi/u/{id}/kartu`        | every practice card the user answered (`?deck=`) |
//!
//! Every route answers 404 while `ASTRA_SUPERADMIN_PASSWORD_HASH` is unset.

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use serde::Deserialize;

use astra_db::users::{self, Filter, UserRow, ROLES};
use astra_db::{activity, deck, exam, progress};
use serde_json::Value;

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, tr_with};
use crate::labels;
use crate::session::{read_cookie, MaybeUser};
use crate::state::AppState;
use crate::superadmin::{self, BASE};
use crate::views::*;

const PAGE_SIZE: i64 = 50;

fn enabled(state: &AppState) -> AppResult<&str> {
    state.config.superadmin_password_hash.as_deref().ok_or(AppError::NotFound)
}

fn signed_in(state: &AppState, headers: &HeaderMap) -> bool {
    read_cookie(headers, superadmin::COOKIE).is_some_and(|t| state.superadmin.check(&t, astra_core::now()))
}

/// The console must not be cached or indexed.
fn private(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    h.insert("referrer-policy", HeaderValue::from_static("same-origin"));
    res
}

fn login_page(state: &AppState, user: &MaybeUser, error: Option<String>, status: StatusCode) -> AppResult<Response> {
    let page = SuperLoginPage { chrome: Chrome::new(state, user, BASE), base: BASE, error };
    Ok(private((status, render(&page)?).into_response()))
}

fn seconds_date(s: i64) -> String {
    labels::date(s * 1000)
}

fn row_view(state: &AppState, r: &UserRow) -> SuperUserView {
    let env_admin = state.config.is_admin(&r.discord_id);
    let admin = env_admin || r.role == "admin";
    SuperUserView {
        href: format!("{BASE}/u/{}", r.id),
        name: r.username.clone(),
        initial: r.username.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()),
        discord_id: r.discord_id.clone(),
        avatar: r.avatar_url.clone(),
        role_label: tr(if admin { "super.role.admin" } else { "super.role.user" }),
        admin,
        env_admin,
        blocked: r.blocked_at.is_some(),
        blocked_since: r.blocked_at.map(seconds_date).unwrap_or_default(),
        joined: seconds_date(r.created_at),
        last_login: seconds_date(r.last_login_at),
        papers: r.papers,
        exams: r.exams,
        cards: r.cards,
        sessions: r.sessions,
    }
}

#[derive(Deserialize, Default)]
pub struct ListQuery {
    q: Option<String>,
    filter: Option<String>,
    page: Option<i64>,
}

pub async fn index(State(state): State<AppState>, user: MaybeUser, headers: HeaderMap, Query(q): Query<ListQuery>) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return login_page(&state, &user, None, StatusCode::OK);
    }
    let search = q.q.unwrap_or_default();
    let filter_key = q.filter.unwrap_or_default();
    let filter = match filter_key.as_str() {
        "admin" => Filter::Admins,
        "blocked" => Filter::Blocked,
        _ => Filter::All,
    };
    let page = q.page.unwrap_or(1).max(1);
    let (rows, total) = users::list(&state.db, search.trim(), filter, &state.config.admin_discord_ids, PAGE_SIZE, (page - 1) * PAGE_SIZE).await?;
    let pages = ((total + PAGE_SIZE - 1) / PAGE_SIZE).max(1);
    let link = |p: i64| {
        let mut s = format!("{BASE}?page={p}");
        if !search.trim().is_empty() {
            s.push_str(&format!("&q={}", urlencode(search.trim())));
        }
        if filter != Filter::All {
            s.push_str(&format!("&filter={filter_key}"));
        }
        s
    };
    let filters = [("all", "super.filter.all"), ("admin", "super.filter.admin"), ("blocked", "super.filter.blocked")]
        .iter()
        .map(|(v, k)| SelectOpt { value: (*v).to_owned(), label: tr(k), selected: (*v == "all" && filter == Filter::All) || *v == filter_key })
        .collect();
    let page_view = SuperUsersPage {
        chrome: Chrome::new(&state, &user, BASE),
        base: BASE,
        rows: rows.iter().map(|r| row_view(&state, r)).collect(),
        summary: tr_with("super.count", &[("n", &total.to_string())]),
        search: search.trim().to_owned(),
        filters,
        page_label: tr_with("super.page", &[("page", &page.min(pages).to_string()), ("pages", &pages.to_string())]),
        prev: (page > 1).then(|| link(page - 1)),
        next: (page < pages).then(|| link(page + 1)),
    };
    Ok(private(render(&page_view)?.into_response()))
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[derive(Deserialize)]
pub struct LoginForm {
    password: String,
}

pub async fn login(State(state): State<AppState>, user: MaybeUser, headers: HeaderMap, Form(f): Form<LoginForm>) -> AppResult<Response> {
    let hash = enabled(&state)?.to_owned();
    let client = superadmin::client(&headers);
    let now = astra_core::now();
    if let Some(wait) = state.superadmin.locked_for(&client, now) {
        let minutes = (wait + 59) / 60;
        return login_page(&state, &user, Some(tr_with("super.locked", &[("minutes", &minutes.to_string())])), StatusCode::TOO_MANY_REQUESTS);
    }
    let password = f.password;
    let ok = tokio::task::spawn_blocking(move || astra_core::password::verify(&password, &hash)).await.unwrap_or(false);
    if !ok {
        state.superadmin.record_failure(&client, now);
        tracing::warn!("superadmin: failed login from {client}");
        return login_page(&state, &user, Some(tr("super.wrong_password")), StatusCode::UNAUTHORIZED);
    }
    state.superadmin.clear_failures(&client);
    tracing::info!("superadmin: login from {client}");
    let token = state.superadmin.start(now);
    let cookie = superadmin::cookie(&token, superadmin::SESSION_SECONDS, state.config.secure_cookies());
    Ok(private(([(header::SET_COOKIE, cookie)], Redirect::to(BASE)).into_response()))
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    enabled(&state)?;
    if let Some(t) = read_cookie(&headers, superadmin::COOKIE) {
        state.superadmin.end(&t);
    }
    let cookie = superadmin::cookie("", 0, state.config.secure_cookies());
    Ok(private(([(header::SET_COOKIE, cookie)], Redirect::to(BASE)).into_response()))
}

#[derive(Deserialize, Default)]
pub struct UserQuery {
    done: Option<String>,
}

pub async fn user_page(
    State(state): State<AppState>,
    user: MaybeUser,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<UserQuery>,
) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return Ok(private(Redirect::to(BASE).into_response()));
    }
    let row = users::row(&state.db, id).await?.ok_or(AppError::NotFound)?;
    let papers = progress::list(&state.db, id)
        .await?
        .into_iter()
        .filter(|p| p.answered > 0)
        .map(|p| SuperPaperRow {
            href: format!("{BASE}/u/{id}/paper/{}", urlencode(&p.unit)),
            title: state.reader.get(&p.unit).map(|u| labels::unit_title(u)).unwrap_or_else(|| p.unit.clone()),
            answered: format!("{}/{}", p.answered, p.total),
            accuracy: if p.answered > 0 { format!("{}%", (p.correct * 100 + p.answered / 2) / p.answered) } else { "–".into() },
            updated: labels::date(p.updated_at),
        })
        .collect();
    let exams = exam::recent_finished(&state.db, id, 20)
        .await?
        .iter()
        .map(|s| ExamResultRow { href: format!("{BASE}/u/{id}/exam/{}", s.id), ..super::jlpt::result_row(s) })
        .collect();
    let activity = activity::recent(&state.db, id, 100).await?.iter().map(|a| activity_row(id, a)).collect();
    let decks = deck::summary(&state.db, id)
        .await?
        .into_iter()
        .map(|d| SuperDeckRow { title: super::latihan::deck_title(&d.deck), known: d.known, weak: d.weak, notes: d.notes })
        .collect();
    let u = row_view(&state, &row);
    let notice = match q.done.as_deref() {
        Some("role") => Some(tr("super.done.role")),
        Some("block") => Some(tr("super.done.block")),
        Some("unblock") => Some(tr("super.done.unblock")),
        _ => None,
    };
    let page = SuperUserPage {
        chrome: Chrome::new(&state, &user, BASE),
        base: BASE,
        roles: ROLES.iter().map(|r| SelectOpt { value: (*r).to_owned(), label: tr(&format!("super.role.{r}")), selected: row.role == *r }).collect(),
        u,
        papers,
        exams,
        decks,
        activity,
        cards_href: format!("{BASE}/u/{id}/kartu"),
        notice,
    };
    Ok(private(render(&page)?.into_response()))
}

/// One line of the activity log, in words.
fn activity_row(user_id: i64, a: &activity::Activity) -> SuperActivityRow {
    let detail: Value = a.detail.as_deref().and_then(|d| serde_json::from_str(d).ok()).unwrap_or(Value::Null);
    let num = |k: &str| detail.get(k).and_then(Value::as_i64).unwrap_or(0).to_string();
    let times = if a.times > 1 { tr_with("super.act.times", &[("n", &a.times.to_string())]) } else { String::new() };
    let exam_href = a.reference.parse::<i64>().ok().map(|e| format!("{BASE}/u/{user_id}/exam/{e}"));
    let (kind, detail, href) = match a.kind.as_str() {
        "study" => ("study", times, None),
        "quiz" => ("quiz", tr_with("super.act.quiz_detail", &[("right", &a.right.to_string()), ("wrong", &a.wrong.to_string())]), None),
        "paper" => (
            "paper",
            tr_with("super.act.paper_detail", &[("answered", &num("answered")), ("total", &num("total")), ("correct", &num("correct"))]),
            Some(format!("{BASE}/u/{user_id}/paper/{}", urlencode(&a.reference))),
        ),
        "exam_start" => ("exam_start", String::new(), None),
        "exam_finish" => ("exam_finish", tr_with("super.act.exam_detail", &[("correct", &num("correct")), ("total", &num("total"))]), exam_href),
        "exam_review" => ("exam_review", times, exam_href),
        _ => ("other", String::new(), None),
    };
    let start = astra_core::time::wib_datetime(a.started_at);
    let when = if a.at - a.started_at >= 60 {
        format!("{start}–{}", &astra_core::time::wib_datetime(a.at)[11..])
    } else {
        start
    };
    SuperActivityRow {
        when,
        kind,
        kind_label: tr(&format!("super.act.{kind}")),
        label: a.label.clone().unwrap_or_else(|| a.reference.clone()),
        detail,
        href,
    }
}

/// The user's name and page, for the pages below a user.
async fn owner(state: &AppState, id: i64) -> AppResult<(String, String)> {
    let u = users::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    Ok((u.username, format!("{BASE}/u/{id}")))
}

pub async fn paper_page(State(state): State<AppState>, user: MaybeUser, headers: HeaderMap, Path((id, unit)): Path<(i64, String)>) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return Ok(private(Redirect::to(BASE).into_response()));
    }
    let (user_name, user_href) = owner(&state, id).await?;
    let reader_unit = state.reader.get(&unit).ok_or(AppError::NotFound)?;
    let record = progress::get(&state.db, id, &reader_unit.unit)
        .await?
        .and_then(|p| p.paper_json)
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .unwrap_or(Value::Null);
    let summary = reader_unit.summarize(&record);
    let choice = |v: Option<u8>| v.map(|v| v.to_string()).unwrap_or_else(|| "–".into());
    let rows = reader_unit
        .answers(&record)
        .into_iter()
        .enumerate()
        .map(|(i, a)| {
            let (verdict, key) = match (a.correct, a.stale, a.selected) {
                (Some(true), _, _) => ("ok", "super.ans.right"),
                (Some(false), _, _) => ("bad", "super.ans.wrong"),
                (None, true, _) => ("", "super.ans.stale"),
                (None, false, Some(_)) => ("", "super.ans.unscored"),
                (None, false, None) => ("", "super.ans.open"),
            };
            SuperAnswerRow {
                number: i + 1,
                domain: labels::domain(&a.domain),
                selected: choice(a.selected),
                key: choice(a.key),
                verdict,
                verdict_label: tr(key),
                first: match a.first_correct {
                    Some(true) => tr("super.ans.first_yes"),
                    Some(false) => tr("super.ans.first_no"),
                    None => "–".into(),
                },
            }
        })
        .collect();
    let page = SuperPaperPage {
        chrome: Chrome::new(&state, &user, BASE),
        user_name,
        user_href,
        title: labels::unit_title(reader_unit),
        summary: tr_with(
            "super.paper_summary",
            &[
                ("answered", &summary.all.answered.to_string()),
                ("total", &summary.all.total.to_string()),
                ("correct", &summary.all.correct.to_string()),
                ("first", &summary.first_correct.to_string()),
                ("first_total", &summary.first_total.to_string()),
            ],
        ),
        paper_href: format!("/papers/{}.html", reader_unit.unit),
        rows,
    };
    Ok(private(render(&page)?.into_response()))
}

pub async fn exam_page(State(state): State<AppState>, user: MaybeUser, headers: HeaderMap, Path((id, exam_id)): Path<(i64, i64)>) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return Ok(private(Redirect::to(BASE).into_response()));
    }
    let (user_name, _) = owner(&state, id).await?;
    let s = exam::get(&state.db, exam_id).await?.filter(|s| s.user_id == id && s.status == "completed").ok_or(AppError::NotFound)?;
    let title = format!("{user_name} · {}", super::jlpt::result_row(&s).title);
    let here = format!("{BASE}/u/{id}/exam/{exam_id}");
    Ok(private(super::jlpt::result_page(&state, &user, &s, title, &here).await?.into_response()))
}

#[derive(Deserialize, Default)]
pub struct CardsQuery {
    deck: Option<String>,
}

pub async fn cards_page(State(state): State<AppState>, user: MaybeUser, headers: HeaderMap, Path(id): Path<i64>, Query(q): Query<CardsQuery>) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return Ok(private(Redirect::to(BASE).into_response()));
    }
    let (user_name, user_href) = owner(&state, id).await?;
    let deck_filter = q.deck.filter(|d| d == "kotoba" || d == "bunpou");
    let cards = deck::user_cards(&state.db, id, deck_filter.as_deref()).await?;
    let known = cards.iter().filter(|c| c.last_ok == Some(1)).count();
    let rows = cards
        .iter()
        .map(|c| SuperCardRow {
            deck: format!("{} {}", super::latihan::deck_title(&c.deck), c.level),
            lesson: c.lesson_label.clone(),
            head: astra_core::deck::plain(&c.head),
            correct: c.correct,
            wrong: c.wrong,
            last: match c.last_ok {
                Some(1) => "ok",
                Some(_) => "bad",
                None => "",
            },
            last_label: tr(match c.last_ok {
                Some(1) => "super.ans.right",
                Some(_) => "super.ans.wrong",
                None => "super.ans.open",
            }),
            updated: astra_core::time::wib_datetime(c.updated_at / 1000),
        })
        .collect();
    let decks = [("", "super.filter.all_decks"), ("kotoba", "latihan.kotoba"), ("bunpou", "latihan.bunpou")]
        .iter()
        .map(|(v, k)| SelectOpt { value: (*v).to_owned(), label: tr(k), selected: deck_filter.as_deref().unwrap_or("") == *v })
        .collect();
    let page = SuperCardsPage {
        chrome: Chrome::new(&state, &user, BASE),
        here: format!("{BASE}/u/{id}/kartu"),
        user_name,
        user_href,
        decks,
        summary: tr_with("super.cards_summary", &[("n", &cards.len().to_string()), ("known", &known.to_string()), ("weak", &(cards.len() - known).to_string())]),
        rows,
    };
    Ok(private(render(&page)?.into_response()))
}

#[derive(Deserialize)]
pub struct ActionForm {
    action: String,
    role: Option<String>,
}

pub async fn user_action(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<i64>, Form(f): Form<ActionForm>) -> AppResult<Response> {
    enabled(&state)?;
    if !signed_in(&state, &headers) {
        return Ok(private(Redirect::to(BASE).into_response()));
    }
    let target = users::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    let done = match f.action.as_str() {
        "role" => {
            let role = f.role.unwrap_or_default();
            if !users::set_role(&state.db, id, &role).await? {
                return Err(AppError::BadRequest(tr("super.err.role")));
            }
            "role"
        }
        "block" => {
            users::set_blocked(&state.db, id, true).await?;
            "block"
        }
        "unblock" => {
            users::set_blocked(&state.db, id, false).await?;
            "unblock"
        }
        _ => return Err(AppError::BadRequest(tr("super.err.action"))),
    };
    tracing::info!("superadmin: {done} {} ({}) from {}", target.username, target.discord_id, superadmin::client(&headers));
    Ok(private(Redirect::to(&format!("{BASE}/u/{id}?done={done}")).into_response()))
}
