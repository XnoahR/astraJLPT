use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::response::Html;
use serde::Deserialize;

use astra_core::content::{part_label, Item, LEVELS};
use astra_core::fmt_duration;
use astra_db::{attempts, stats, users};
use astra_llm::LlmSettings;

use crate::error::{AppError, AppResult};
use crate::session::MaybeUser;
use crate::state::AppState;
use crate::views::*;

pub async fn index(State(state): State<AppState>, user: MaybeUser) -> AppResult<Html<String>> {
    let mine = match &user.0 {
        Some(u) => attempts::ranked_scores(&state.db, u.user.id).await?,
        None => HashMap::new(),
    };
    let levels = LEVELS
        .iter()
        .map(|&level| LevelView {
            level: level.to_owned(),
            units: state
                .catalog
                .units()
                .iter()
                .filter(|u| u.level == level)
                .map(|u| UnitRow {
                    id: u.id.clone(),
                    title: u.title.clone(),
                    kind_label: u.kind_label().to_owned(),
                    scored: u.scored,
                    uncertainty: u.uncertainty.map(|x| x.to_string()).unwrap_or_else(|| "–".into()),
                    my_score: mine.get(&u.id).map(|(s, t)| format!("{s}/{t}")).unwrap_or_default(),
                })
                .collect(),
        })
        .filter(|l| !l.units.is_empty())
        .collect();

    render(&IndexPage {
        chrome: Chrome::new(&state, &user),
        levels,
        total_units: state.catalog.units().len(),
        total_questions: state.catalog.question_count(),
    })
}

pub async fn unit(
    State(state): State<AppState>,
    user: MaybeUser,
    Path(unit_id): Path<String>,
) -> AppResult<Html<String>> {
    let unit = state.catalog.get(&unit_id).ok_or(AppError::NotFound)?;

    let sections = unit
        .sections
        .iter()
        .map(|s| SectionView {
            heading_html: s.heading_html.clone(),
            part_label: s.part_label().to_owned(),
            items: s
                .items
                .iter()
                .map(|it| match it {
                    Item::Question(q) => ItemView {
                        id: q.id.clone(),
                        is_question: true,
                        scored: q.key.is_some(),
                        kind: String::new(),
                        html: q.stem_html.clone(),
                        options: q
                            .options_html
                            .iter()
                            .enumerate()
                            .map(|(i, html)| OptView { n: i + 1, html: html.clone() })
                            .collect(),
                    },
                    Item::Block(b) => ItemView {
                        id: b.id.clone(),
                        is_question: false,
                        scored: false,
                        kind: b.kind.clone(),
                        html: b.content_html.clone(),
                        options: Vec::new(),
                    },
                })
                .collect(),
        })
        .collect();

    let (ai_ready, my_ranked) = match &user.0 {
        Some(u) => {
            let settings = LlmSettings::load(&state.db, &state.secret).await?;
            let ranked = attempts::ranked_scores(&state.db, u.user.id).await?;
            (settings.is_ready(), ranked.get(&unit.id).map(|(s, t)| format!("{s}/{t}")))
        }
        None => (false, None),
    };

    render(&UnitPage {
        chrome: Chrome::new(&state, &user),
        unit_id: unit.id.clone(),
        title: unit.title.clone(),
        level: unit.level.clone(),
        kind_label: unit.kind_label().to_owned(),
        scored: unit.scored,
        reader_path: unit.reader_path(),
        logged_in: user.0.is_some(),
        ai_ready,
        my_ranked,
        sections,
    })
}

#[derive(Deserialize)]
pub struct BoardQuery {
    level: Option<String>,
}

pub async fn global_leaderboard(
    State(state): State<AppState>,
    user: MaybeUser,
    Query(q): Query<BoardQuery>,
) -> AppResult<Html<String>> {
    let level = q.level.filter(|l| LEVELS.contains(&l.as_str()));
    let me = user.0.as_ref().map(|u| u.user.id);
    let rows = stats::global_leaderboard(&state.db, level.as_deref(), 100)
        .await?
        .into_iter()
        .enumerate()
        .map(|(i, r)| BoardRow {
            rank: i + 1,
            medal: medal(i + 1),
            is_me: Some(r.user_id) == me,
            user_id: r.user_id,
            main: format!("{} poin", r.points),
            detail: format!("{} paper · akurasi {:.0}%", r.units, r.accuracy_pct()),
            username: r.username,
            avatar_url: r.avatar_url,
        })
        .collect();

    let mut tabs = vec![LevelTab { label: "Semua".into(), href: "/leaderboard".into(), active: level.is_none() }];
    tabs.extend(LEVELS.iter().map(|&l| LevelTab {
        label: l.to_owned(),
        href: format!("/leaderboard?level={l}"),
        active: level.as_deref() == Some(l),
    }));

    render(&LeaderboardPage {
        chrome: Chrome::new(&state, &user),
        heading: match &level {
            Some(l) => format!("Leaderboard {l}"),
            None => "Leaderboard".into(),
        },
        subtitle: "Poin = jumlah jawaban benar pada percobaan pertama tiap paper.".into(),
        tabs,
        unit_link: None,
        rows,
    })
}

pub async fn unit_leaderboard(
    State(state): State<AppState>,
    user: MaybeUser,
    Path(unit_id): Path<String>,
) -> AppResult<Html<String>> {
    let unit = state.catalog.get(&unit_id).ok_or(AppError::NotFound)?;
    let me = user.0.as_ref().map(|u| u.user.id);
    let rows = stats::unit_leaderboard(&state.db, &unit.id, 100)
        .await?
        .into_iter()
        .enumerate()
        .map(|(i, r)| BoardRow {
            rank: i + 1,
            medal: medal(i + 1),
            is_me: Some(r.user_id) == me,
            user_id: r.user_id,
            main: format!("{}/{}", r.score, r.total),
            detail: fmt_duration(r.duration_s),
            username: r.username,
            avatar_url: r.avatar_url,
        })
        .collect();

    render(&LeaderboardPage {
        chrome: Chrome::new(&state, &user),
        heading: format!("{} · {}", unit.level, unit.title),
        subtitle: "Percobaan pertama tiap user. Skor tertinggi di atas; kalau sama, yang lebih cepat menang.".into(),
        tabs: Vec::new(),
        unit_link: Some(format!("/units/{}", unit.id)),
        rows,
    })
}

pub async fn profile(
    State(state): State<AppState>,
    user: MaybeUser,
    Path(id): Path<i64>,
) -> AppResult<Html<String>> {
    let target = users::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    let p = stats::profile(&state.db, target.id).await?;
    let recent = attempts::recent_finished(&state.db, target.id, 15).await?;

    let parts = p
        .parts
        .iter()
        .map(|part| {
            let pct = if part.total == 0 { 0.0 } else { part.correct as f64 * 100.0 / part.total as f64 };
            PartView {
                label: part_label(&part.part).to_owned(),
                pct: format!("{pct:.0}%"),
                detail: format!("{}/{} benar", part.correct, part.total),
                width: pct.round() as u32,
            }
        })
        .collect();

    let recent = recent
        .into_iter()
        .map(|a| RecentView {
            title: state
                .catalog
                .get(&a.unit)
                .map(|u| format!("{} · {}", u.level, u.title))
                .unwrap_or_else(|| a.unit.clone()),
            unit_id: a.unit,
            score: format!("{}/{}", a.score.unwrap_or(0), a.total.unwrap_or(0)),
            duration: fmt_duration(a.duration_s.unwrap_or(0)),
            ranked: a.ranked,
        })
        .collect();

    render(&ProfilePage {
        chrome: Chrome::new(&state, &user),
        username: target.username,
        avatar_url: target.avatar_url,
        rank: p.rank.map(|r| format!("#{r}")).unwrap_or_else(|| "–".into()),
        points: p.points,
        units: p.units,
        accuracy: if p.questions == 0 {
            "–".into()
        } else {
            format!("{:.0}%", p.points as f64 * 100.0 / p.questions as f64)
        },
        parts,
        recent,
    })
}
