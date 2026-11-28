//! Pages about the logged-in user: `/me/progress`.

use std::collections::BTreeMap;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use astra_core::fmt_duration;
use astra_core::reader::{Tally, LEVEL_ORDER};
use astra_db::{exam, progress};

use crate::error::AppResult;
use crate::i18n::{tr, tr_with};
use crate::labels;
use crate::session::MaybeUser;
use crate::state::AppState;
use crate::views::{render, Chrome, DomainView, LevelProgress, MessagePage, ProgressPage, ProgressRow, StatView};

fn pct(part: u32, whole: u32) -> Option<u32> {
    (whole > 0).then(|| ((f64::from(part) * 100.0) / f64::from(whole)).round() as u32)
}

fn pct_text(p: Option<u32>) -> String {
    p.map(|p| format!("{p}%")).unwrap_or_else(|| "–".into())
}

pub async fn progress_page(State(state): State<AppState>, user: MaybeUser) -> AppResult<Response> {
    let Some(account) = user.0.as_ref() else {
        let page = MessagePage {
            chrome: Chrome::new(&state, &user, "/me/progress"),
            title: tr("progress.title"),
            message: tr("progress.login_needed"),
        };
        return Ok(render(&page)?.into_response());
    };

    let rows = progress::list(&state.db, account.user.id).await?;
    let mut by_level: BTreeMap<usize, Vec<ProgressRow>> = BTreeMap::new();
    let mut domains: BTreeMap<String, Tally> = BTreeMap::new();
    let (mut answered, mut correct, mut first_total, mut first_correct, mut finished) = (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut started = 0usize;

    for row in &rows {
        let Some(unit) = state.reader.get(&row.unit) else { continue };
        // Recompute from the record so changed answer keys are reflected.
        let record = row.paper_json.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null);
        let s = unit.summarize(&record);
        if s.all.answered == 0 {
            continue;
        }
        for (d, t) in &s.by_domain {
            let e = domains.entry(d.clone()).or_default();
            e.total += t.total;
            e.answered += t.answered;
            e.correct += t.correct;
        }
        started += 1;
        answered += s.all.answered;
        correct += s.all.correct;
        first_total += s.first_total;
        first_correct += s.first_correct;
        if s.finished() {
            finished += 1;
        }
        let level_pos = LEVEL_ORDER.iter().position(|l| *l == unit.level).unwrap_or(LEVEL_ORDER.len());
        by_level.entry(level_pos).or_default().push(ProgressRow {
            title: labels::unit_title(unit),
            href: format!("/papers/{}.html", unit.unit),
            answered: format!("{}/{}", s.all.answered, s.all.total),
            done_width: pct(s.all.answered, s.all.total).unwrap_or(0),
            finished: s.finished(),
            accuracy: pct_text(pct(s.all.correct, s.all.answered)),
            first_try: pct_text(pct(s.first_correct, s.first_total)),
            time: row.elapsed_ms.filter(|ms| *ms > 0).map(|ms| fmt_duration(ms / 1000)).unwrap_or_else(|| "–".into()),
            updated: labels::date(row.updated_at),
        });
    }

    let levels = by_level
        .into_iter()
        .map(|(pos, rows)| {
            let code = LEVEL_ORDER.get(pos).copied().unwrap_or("?");
            let available = state.reader.units().iter().filter(|u| u.level == code).count();
            LevelProgress {
                label: labels::level(code),
                summary: tr_with(
                    "progress.level_summary",
                    &[
                        ("started", &rows.len().to_string()),
                        ("available", &available.to_string()),
                        ("finished", &rows.iter().filter(|r| r.finished).count().to_string()),
                    ],
                ),
                rows,
            }
        })
        .collect();

    let domains = ["vocab", "grammar", "reading"]
        .iter()
        .filter_map(|d| domains.get(*d).map(|t| (*d, *t)))
        .filter(|(_, t)| t.answered > 0)
        .map(|(d, t)| DomainView {
            label: labels::domain(d),
            pct: pct_text(pct(t.correct, t.answered)),
            width: pct(t.correct, t.answered).unwrap_or(0),
            detail: tr_with("progress.domain_detail", &[("correct", &t.correct.to_string()), ("answered", &t.answered.to_string())]),
        })
        .collect();

    let stats = vec![
        StatView { value: started.to_string(), label: tr("progress.stat_started") },
        StatView { value: finished.to_string(), label: tr("progress.stat_finished") },
        StatView { value: answered.to_string(), label: tr("progress.stat_answered") },
        StatView { value: pct_text(pct(correct, answered)), label: tr("progress.stat_accuracy") },
        StatView { value: pct_text(pct(first_correct, first_total)), label: tr("progress.stat_first_try") },
    ];

    let exams = exam::recent_finished(&state.db, account.user.id, 10)
        .await?
        .iter()
        .map(crate::routes::jlpt::result_row)
        .collect::<Vec<_>>();

    let page = ProgressPage {
        chrome: Chrome::new(&state, &user, "/me/progress"),
        username: account.user.username.clone(),
        empty: started == 0 && exams.is_empty(),
        exams,
        stats,
        domains,
        levels,
    };
    Ok(render(&page)?.into_response())
}
