//! `/latihan`: practice. Papers are the reader's catalog; Kotoba and Bunpou are
//! study cards from the Philia Space Anki decks (`astra-import philia`):
//! choose a level and lesson, study its cards, then take a quiz on them.

use axum::extract::{Path, Request, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::json;
use tower::ServiceExt;

use astra_core::deck::{self, Card, QuizCard};
use astra_db::activity::Event;
use astra_db::deck as db;

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, tr_with};
use crate::session::{MaybeUser, RequireUser};
use crate::site::ASSET_VERSION;
use crate::state::AppState;
use crate::views::{
    render, Chrome, ClipView, DeckPage, ExampleView, LessonGroup, LessonTile, LevelTab, MenuCard, MenuPage, QuizPage, RelatedView,
    StudyCard, StudyPage,
};

/// Questions per quiz.
const QUIZ_SIZE: usize = 20;

// ---------------------------------------------------------------- hub

/// (link, word on the card, i18n key); no link: coming later.
const MENU: [(Option<&str>, &str, &str); 4] = [
    (Some("/index.html"), "問題", "paper"),
    (Some("/latihan/kotoba"), "言葉", "kotoba"),
    (Some("/latihan/bunpou"), "文法", "bunpou"),
    (None, "漢字", "kanji"),
];

pub async fn hub(State(state): State<AppState>, user: MaybeUser) -> AppResult<Html<String>> {
    let page = MenuPage {
        chrome: Chrome::paper(&state, &user, "/latihan"),
        title: tr("latihan.title"),
        subtitle: tr("latihan.subtitle"),
        foot: tr("latihan.foot"),
        back: Some(("/".into(), tr("home.menu"))),
        cards: MENU
            .iter()
            .map(|&(href, kanji, key)| MenuCard {
                href: href.map(str::to_owned),
                kanji,
                label: tr(&format!("latihan.{key}")),
                description: tr(&format!("latihan.{key}_desc")),
            })
            .collect(),
    };
    render(&page)
}

fn check_deck(deck: &str) -> AppResult<()> {
    if deck::DECKS.contains(&deck) {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

fn deck_kanji(deck: &str) -> &'static str {
    if deck == "kotoba" { "語彙" } else { "文法" }
}

pub(super) fn deck_title(deck: &str) -> String {
    tr(&format!("latihan.{deck}"))
}

fn group_title(order: i64) -> String {
    tr(match order {
        ..100 => "latihan.group.minna",
        100..200 => "latihan.group.soumatome",
        200..900 => "latihan.group.mori",
        _ => "latihan.group.other",
    })
}

// ---------------------------------------------------------------- deck: levels and lessons

#[derive(Deserialize)]
pub struct LevelQuery {
    level: Option<String>,
}

pub async fn deck_page(
    State(state): State<AppState>,
    user: MaybeUser,
    Path(deck): Path<String>,
    axum::extract::Query(q): axum::extract::Query<LevelQuery>,
) -> AppResult<Html<String>> {
    check_deck(&deck)?;
    let uid = user.0.as_ref().map_or(0, |u| u.user.id);
    let lessons = db::lessons(&state.db, &deck, uid).await?;
    let mut levels: Vec<String> = lessons.iter().map(|l| l.level.clone()).collect();
    levels.dedup();
    let level = q.level.filter(|l| levels.contains(l)).or_else(|| levels.first().cloned()).unwrap_or_default();

    let mut groups: Vec<LessonGroup> = Vec::new();
    for l in lessons.iter().filter(|l| l.level == level) {
        let title = group_title(l.lesson_order);
        if groups.last().is_none_or(|g| g.title != title) {
            groups.push(LessonGroup { title, tiles: vec![] });
        }
        let n = |v: i64| v.to_string();
        // Scene subtitles are useful; the book name is already the group title.
        let sub = l.lesson_sub.clone().filter(|s| !["Minna no Nihongo", "Soumatome", "日本語の森"].contains(&s.as_str()));
        groups.last_mut().expect("pushed above").tiles.push(LessonTile {
            href: format!("/latihan/{deck}/{}/{}", l.level, l.lesson_key),
            label: l.lesson_label.clone(),
            sub,
            pct: if l.notes > 0 { l.known * 100 / l.notes } else { 0 },
            cards_text: tr_with("latihan.cards", &[("n", &n(l.notes))]),
            known_text: (l.known > 0).then(|| tr_with("latihan.known", &[("n", &n(l.known))])),
            weak_text: (l.weak > 0).then(|| tr_with("latihan.weak", &[("n", &n(l.weak))])),
        });
    }
    let (total, known, weak) =
        lessons.iter().filter(|l| l.level == level).fold((0, 0, 0), |(t, k, w), l| (t + l.notes, k + l.known, w + l.weak));
    let page = DeckPage {
        chrome: Chrome::paper(&state, &user, &format!("/latihan/{deck}")),
        title: deck_title(&deck),
        kanji: if deck == "kotoba" { "言葉" } else { "文法" },
        stats: user.0.is_some().then_some((total, known, weak)),
        level_pct: if total > 0 { known * 100 / total } else { 0 },
        intro: tr(&format!("latihan.intro.{deck}")),
        levels: levels
            .iter()
            .map(|l| LevelTab { level: l.clone(), href: format!("/latihan/{deck}?level={l}"), active: *l == level })
            .collect(),
        level,
        groups,
        logged_in: user.0.is_some(),
    };
    render(&page)
}

// ---------------------------------------------------------------- study and quiz

/// Media of the deck cards: the bucket, or `/latihan/media/` without one.
fn media_url(name: &str) -> String {
    crate::site::media_url("deck", name)
}

fn related_label(kind: &str) -> String {
    tr(match kind {
        "sin" => "latihan.rel.sin",
        "ant" => "latihan.rel.ant",
        _ => "latihan.rel.rel",
    })
}

fn study_card(deck: &str, number: usize, note: &db::Note) -> AppResult<StudyCard> {
    let c: Card = serde_json::from_str(&note.card).map_err(|e| AppError::Internal(e.into()))?;
    // Words show their reading apart (with the pitch); grammar patterns keep their markup.
    let head = if deck == "kotoba" { deck::plain(&c.head) } else { c.head };
    Ok(StudyCard {
        id: note.id.clone(),
        number,
        head,
        reading: c.reading,
        pitch: c.pitch,
        audio: c.audio.as_deref().map(media_url),
        pos: c.pos,
        meaning: c.meaning,
        notes: c.notes,
        formula: c.formula,
        nuance: c.nuance,
        related: c.related.iter().map(|r| RelatedView { label: related_label(&r.kind), word: r.word.clone(), meaning: r.meaning.clone() }).collect(),
        examples: c.examples.iter().map(|e| ExampleView { jp: e.jp.clone(), tr: e.tr.clone(), audio: e.audio.as_deref().map(media_url) }).collect(),
        clips: c
            .clips
            .iter()
            .map(|k| ClipView {
                jp: k.jp.clone(),
                tr: k.tr.clone(),
                picture: k.picture.as_deref().map(media_url),
                audio: k.audio.as_deref().map(media_url),
                source: k.source.clone(),
            })
            .collect(),
        state: match note.last_ok {
            Some(1) => "known",
            Some(_) => "weak",
            None => "",
        },
    })
}

/// Lesson cards for a logged-in user; anyone else is sent to log in.
async fn lesson(state: &AppState, user: &MaybeUser, deck: &str, level: &str, lesson: &str, next: &str) -> AppResult<Result<Vec<db::Note>, Response>> {
    check_deck(deck)?;
    let Some(account) = user.0.as_ref() else {
        let login = if state.config.discord_oauth.is_some() { "/auth/discord" } else { "/auth/dev" };
        return Ok(Err(Redirect::to(&format!("{login}?next={next}")).into_response()));
    };
    let notes = db::lesson_notes(&state.db, deck, level, lesson, account.user.id).await?;
    if notes.is_empty() {
        return Err(AppError::NotFound);
    }
    Ok(Ok(notes))
}

pub async fn study(State(state): State<AppState>, user: MaybeUser, Path((deck, level, key)): Path<(String, String, String)>) -> AppResult<Response> {
    let here = format!("/latihan/{deck}/{level}/{key}");
    let notes = match lesson(&state, &user, &deck, &level, &key, &here).await? {
        Ok(n) => n,
        Err(login) => return Ok(login),
    };
    let cards = notes.iter().enumerate().map(|(i, n)| study_card(&deck, i + 1, n)).collect::<AppResult<Vec<_>>>()?;
    if let Some(u) = &user.0 {
        let label = format!("{} {level} · {}", deck_title(&deck), notes[0].lesson_label);
        let reference = format!("{deck}/{level}/{key}");
        crate::track::event(&state, u.user.id, Event { kind: "study", reference: &reference, label: Some(&label), ..Event::default() }).await;
    }
    let page = StudyPage {
        chrome: Chrome::paper(&state, &user, &here),
        meta: format!("{} {level} · {}", deck_kanji(&deck), notes[0].lesson_label),
        title: deck_title(&deck),
        level: level.clone(),
        lesson: notes[0].lesson_label.clone(),
        lesson_sub: notes[0].lesson_sub.clone(),
        back_href: format!("/latihan/{deck}?level={level}"),
        quiz_href: format!("{here}/kuis"),
        deck,
        cards,
        asset_version: ASSET_VERSION.to_string(),
    };
    Ok(render(&page)?.into_response())
}

fn quiz_cards(notes: &[db::Note]) -> Vec<QuizCard> {
    notes
        .iter()
        .filter_map(|n| Some(QuizCard { id: n.id.clone(), card: serde_json::from_str(&n.card).ok()? }))
        .collect()
}

pub async fn quiz(State(state): State<AppState>, user: MaybeUser, Path((deck, level, key)): Path<(String, String, String)>) -> AppResult<Response> {
    let here = format!("/latihan/{deck}/{level}/{key}");
    let notes = match lesson(&state, &user, &deck, &level, &key, &format!("{here}/kuis")).await? {
        Ok(n) => n,
        Err(login) => return Ok(login),
    };
    let cards = quiz_cards(&notes);
    let pool = quiz_cards(&db::level_notes(&state.db, &deck, &level).await?);
    // Cards never answered, or answered wrong last time, come first.
    let focus: Vec<String> = notes.iter().filter(|n| n.last_ok != Some(1)).map(|n| n.id.clone()).collect();
    let mut questions = deck::quiz(&deck, &cards, &pool, &focus, QUIZ_SIZE, &mut rand::thread_rng());
    for q in &mut questions {
        q.audio = q.audio.as_deref().map(media_url);
    }
    // What the feedback shows after each answer.
    let answers: serde_json::Map<String, serde_json::Value> = cards
        .iter()
        .filter(|c| questions.iter().any(|q| q.note == c.id))
        .map(|c| {
            let example = c.card.examples.first();
            (
                c.id.clone(),
                json!({
                    "head": c.card.head,
                    "reading": c.card.reading,
                    "meaning": c.card.meaning,
                    "audio": c.card.audio.as_deref().map(media_url),
                    "example": example.map(|e| json!({ "jp": e.jp, "tr": e.tr, "audio": e.audio.as_deref().map(media_url) })),
                }),
            )
        })
        .collect();
    let t = crate::i18n::group(crate::i18n::current(), "quiz.");
    let data = json!({
        "deck": deck,
        "questions": questions,
        "cards": answers,
        "t": t,
        "studyHref": here,
        "listHref": format!("/latihan/{deck}?level={level}"),
    });
    let page = QuizPage {
        chrome: Chrome::paper(&state, &user, &format!("{here}/kuis")),
        title: deck_title(&deck),
        lesson: notes[0].lesson_label.clone(),
        back_href: format!("/latihan/{deck}?level={level}"),
        study_href: here,
        level,
        data_json: data.to_string().replace("</", "<\\/"),
        asset_version: ASSET_VERSION.to_string(),
    };
    Ok(render(&page)?.into_response())
}

#[derive(Deserialize)]
pub struct Answer {
    note: String,
    ok: bool,
}

/// `POST /api/latihan/answer`: the first answer to a card in a quiz.
pub async fn answer(State(state): State<AppState>, RequireUser(account): RequireUser, Json(a): Json<Answer>) -> AppResult<StatusCode> {
    let place = db::place(&state.db, &a.note).await?.ok_or(AppError::NotFound)?;
    db::record(&state.db, account.user.id, &a.note, a.ok, astra_db::progress::now_ms()).await?;
    let label = format!("{} {} · {}", deck_title(&place.deck), place.level, place.lesson_label);
    let reference = format!("{}/{}/{}", place.deck, place.level, place.lesson_key);
    let (right, wrong) = if a.ok { (1, 0) } else { (0, 1) };
    crate::track::event(&state, account.user.id, Event { kind: "quiz", reference: &reference, label: Some(&label), right, wrong, ..Event::default() }).await;
    crate::track::answers(&state, account.user.id, "latihan", 1).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Deck media (word and sentence audio, anime stills and clips), for logged-in users.
pub async fn media_file(State(state): State<AppState>, RequireUser(_): RequireUser, Path(path): Path<String>, req: Request) -> Response {
    if path.contains('/') || path.starts_with('.') || path.is_empty() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if crate::site::media_base().is_some() {
        return Redirect::temporary(&media_url(&path)).into_response();
    }
    let mut inner = Request::new(axum::body::Body::empty());
    *inner.uri_mut() = Uri::try_from(format!("/{}", crate::site::media_url_with(None, "deck", &path).trim_start_matches("/latihan/media/"))).unwrap_or_default();
    for name in [header::RANGE, header::IF_NONE_MATCH, header::IF_MODIFIED_SINCE] {
        if let Some(v) = req.headers().get(&name) {
            inner.headers_mut().insert(name, v.clone());
        }
    }
    match state.deck_media.clone().oneshot(inner).await {
        Ok(r) => r.map(axum::body::Body::new).into_response(),
        Err(never) => match never {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_urls_are_escaped() {
        assert_eq!(crate::site::media_url_with(None, "deck", "a b.mp3"), "/latihan/media/a%20b.mp3");
    }
}
