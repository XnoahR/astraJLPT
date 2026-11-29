//! JLPT mode (docs/PRD/005-mode-jlpt.md), MVC style:
//! model = `astra_db::{bank, exam}` + `astra_core::exam`, view = `templates/jlpt_*.html`,
//! controller = the handlers below.
//!
//! | route                         | what |
//! |-------------------------------|------|
//! | `GET  /jlpt`                  | choose level, exam type and time; active exam; past results |
//! | `POST /jlpt/start`            | build a new exam |
//! | `GET  /jlpt/s/{id}`           | take the exam (no answer keys in the page) |
//! | `POST /api/jlpt/{id}/answer`  | save one answer (from `assets/exam.js`) |
//! | `POST /api/jlpt/{id}/view`    | switch layout: whole paper / one question per screen |
//! | `POST /jlpt/s/{id}/submit`    | finish and score (also accepts the form's answers without JS) |
//! | `POST /jlpt/s/{id}/abandon`   | drop an unfinished exam |
//! | `GET  /jlpt/r/{id}`           | score and review |
//! | `GET  /jlpt/media/{*path}`    | audio, images and transcripts from `data/bank/` |

use std::collections::{BTreeMap, HashMap};

use axum::extract::{Path, Request, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::{Form, Json};
use serde::Deserialize;
use serde_json::json;
use tower::ServiceExt;

use astra_core::exam::{self as core_exam, Template};
use astra_core::{fmt_duration, reader::LEVEL_ORDER};
use astra_db::activity::Event;
use astra_db::bank::{self, BankOption, BankPassage, BankQuestion};
use astra_db::exam::{self, ExamSession, SectionScore};
use astra_db::progress::now_ms;

use crate::error::{AppError, AppResult};
use crate::i18n::{tr, tr_with};
use crate::labels;
use crate::session::{CurrentUser, MaybeUser, RequireUser};
use crate::state::AppState;
use crate::views::*;


pub fn section_label(section: &str) -> String {
    tr(match section {
        "grammar" => "jlpt.section.grammar",
        "reading" => "jlpt.section.reading",
        _ => "jlpt.section.listening",
    })
}

fn template_label(t: Template) -> String {
    tr(match t {
        Template::Jlpt => "jlpt.template.jlpt",
        Template::Quick => "jlpt.template.quick",
    })
}

/// Japanese section headings and もんだい instructions, as on a paper.
fn section_heading(section: &str) -> &'static str {
    match section {
        "grammar" => "言語知識（文字・語彙・文法）",
        "reading" => "読解",
        _ => "聴解",
    }
}

fn instruction(kind: &str) -> &'static str {
    match kind {
        "vocab" => "＿＿＿のことばの読み方や書き方として最もよいものを、１・２・３・４から一つえらびなさい。",
        "paraphrase" => "＿＿＿の意味に最も近いものを、１・２・３・４から一つえらびなさい。",
        "usage" => "つぎのことばの使い方として最もよいものを、１・２・３・４から一つえらびなさい。",
        "blank" => "つぎの文の（　　）に入れるのに最もよいものを、１・２・３・４から一つえらびなさい。",
        "star" => "つぎの文の　★　に入る最もよいものを、１・２・３・４から一つえらびなさい。",
        "cloze" => "つぎの文章を読んで、文章全体の内容を考えて、番号のついた□に入る最もよいものを、１・２・３・４から一つえらびなさい。",
        "reading" => "つぎの文章を読んで、質問に答えなさい。答えは、１・２・３・４から最もよいものを一つえらびなさい。",
        _ => "音声を聞いて、選択肢の中から最もよいものを一つえらびなさい。",
    }
}

/// Options per row wanted (`data-native-cols`), from the longest option text.
fn option_columns(options: &[BankOption]) -> u8 {
    let longest = options
        .iter()
        .map(|o| {
            // width in full-width characters: ASCII counts as half
            let mut in_tag = false;
            let halves: usize = o
                .label_html
                .chars()
                .filter(|c| match c {
                    '<' => { in_tag = true; false }
                    '>' => { in_tag = false; false }
                    _ => !in_tag,
                })
                .map(|c| if c.is_ascii() { 1 } else { 2 })
                .sum();
            halves.div_ceil(2)
        })
        .max()
        .unwrap_or(0);
    // The layout the text asks for; the reader's app.js measures the options
    // and lowers it (4 → 2 → 1) until nothing wraps at the current width.
    match longest {
        0..=8 => 4,
        9..=20 => 2,
        _ => 1,
    }
}

/// Load an exam's questions in order, with options and passages.
async fn load_exam(state: &AppState, ids: &[String]) -> AppResult<(Vec<BankQuestion>, HashMap<String, Vec<BankOption>>, HashMap<String, BankPassage>)> {
    let mut by_id: HashMap<String, BankQuestion> = bank::questions(&state.db, ids).await?.into_iter().map(|q| (q.id.clone(), q)).collect();
    let questions: Vec<BankQuestion> = ids.iter().filter_map(|id| by_id.remove(id)).collect();
    let mut options: HashMap<String, Vec<BankOption>> = HashMap::new();
    for o in bank::options(&state.db, ids).await? {
        options.entry(o.question_id.clone()).or_default().push(o);
    }
    let passage_ids: Vec<String> = questions.iter().filter_map(|q| q.passage_id.clone()).collect();
    let passages = bank::passages(&state.db, &passage_ids).await?.into_iter().map(|p| (p.id.clone(), p)).collect();
    Ok((questions, options, passages))
}

/// Bank media: the bucket, or `/jlpt/media/` without one.
fn media(path: &str) -> String {
    crate::site::media_url("bank", path)
}

/// Build the paper: sections, もんだい groups, passages and questions.
/// With `reveal`, answer keys, notes and transcripts are included (results page).
fn build_paper(
    questions: &[BankQuestion],
    options: &HashMap<String, Vec<BankOption>>,
    passages: &HashMap<String, BankPassage>,
    answers: &BTreeMap<String, i64>,
    reveal: bool,
) -> Vec<ExamSectionView> {
    let mut sections: Vec<ExamSectionView> = Vec::new();
    let mut mondai = 0;
    let mut last_group = String::new();
    let mut last_passage: Option<String> = None;
    let mut last_audio: Option<String> = None;
    for (n, q) in questions.iter().enumerate() {
        if sections.last().is_none_or(|s| s.section != q.section) {
            sections.push(ExamSectionView {
                section: q.section.clone(),
                anchor: format!("section-{}", q.section),
                heading: section_heading(&q.section).to_owned(),
                short: section_label(&q.section),
                groups: Vec::new(),
            });
        }
        let section = sections.last_mut().expect("just pushed");
        let group_key = if q.section == "grammar" { q.kind.clone() } else { q.section.clone() };
        if section.groups.is_empty() || group_key != last_group {
            mondai += 1;
            last_group = group_key;
            section.groups.push(GroupView { number: mondai, instruction: instruction(&q.kind).to_owned(), items: Vec::new() });
        }
        let group = section.groups.last_mut().expect("just pushed");

        if q.passage_id != last_passage {
            last_passage = q.passage_id.clone();
            if let Some(p) = q.passage_id.as_ref().and_then(|id| passages.get(id)) {
                group.items.push(ItemView {
                    passage: Some(PassageView {
                        anchor: passage_anchor(&p.id),
                        title: p.title.clone(),
                        content_html: p.content_html.clone(),
                        images: p.images().iter().map(|i| media(i)).collect(),
                    }),
                    question: None,
                });
            }
        }
        let passage = q.passage_id.as_ref().filter(|id| passages.contains_key(*id)).map(|id| passage_anchor(id));

        let opts = options.get(&q.id).map(Vec::as_slice).unwrap_or_default();
        let chosen = answers.get(&q.id).copied();
        let audio_repeat = q.audio.is_some() && q.audio == last_audio;
        let audio = q.audio.as_ref().map(|a| media(a));
        last_audio = q.audio.clone();
        group.items.push(ItemView {
            passage: None,
            question: Some(QuestionView {
                id: q.id.clone(),
                number: n + 1,
                prompt_html: q.prompt_html.clone(),
                context_html: q.context_html.clone(),
                audio,
                audio_repeat,
                passage,
                images: q.images().iter().map(|i| media(i)).collect(),
                columns: option_columns(opts),
                answered: chosen.is_some(),
                reveal,
                correct: reveal && chosen == Some(q.answer),
                key: q.answer,
                note: if reveal { q.note.clone() } else { None },
                transcript: if reveal { q.transcript.as_ref().map(|t| media(t)) } else { None },
                options: opts
                    .iter()
                    .map(|o| OptionView {
                        value: o.value,
                        html: o.label_html.clone(),
                        checked: chosen == Some(o.value),
                        is_key: reveal && o.value == q.answer,
                        show_key: reveal && o.value == q.answer && chosen != Some(q.answer),
                    })
                    .collect(),
            }),
        });
    }
    sections
}

/// HTML id of a passage block (bank ids are safe ASCII, but keep it tidy).
fn passage_anchor(id: &str) -> String {
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    format!("passage-{safe}")
}

fn view_or_default(view: Option<&str>) -> &'static str {
    exam::VIEWS.iter().copied().find(|v| Some(*v) == view).unwrap_or(exam::VIEWS[0])
}

fn require_owner(user: &CurrentUser, s: &ExamSession) -> AppResult<()> {
    if s.user_id == user.user.id {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// Score a session and close it. Safe to call twice.
async fn finish(state: &AppState, s: &ExamSession) -> AppResult<()> {
    let ids = s.question_ids();
    let questions = bank::questions(&state.db, &ids).await?;
    let rows: Vec<(String, String, i64)> = questions.iter().map(|q| (q.id.clone(), q.section.clone(), q.answer)).collect();
    let sections: Vec<SectionScore> = core_exam::score(&rows, &s.answers())
        .into_iter()
        .map(|t| SectionScore { section: t.section, correct: t.correct, total: t.total })
        .collect();
    if exam::finish(&state.db, s.id, &sections).await? {
        let (correct, total) = sections.iter().fold((0, 0), |(c, t), x| (c + x.correct, t + x.total));
        let reference = s.id.to_string();
        let label = exam_title(s);
        let detail = serde_json::json!({ "correct": correct, "total": total });
        crate::track::event(state, s.user_id, Event { kind: "exam_finish", reference: &reference, label: Some(&label), detail: Some(detail), ..Event::default() }).await;
    }
    Ok(())
}

fn exam_title(s: &ExamSession) -> String {
    format!("{} · {}", s.level, Template::parse(&s.template).map(template_label).unwrap_or_default())
}

// ---------------------------------------------------------------- pages

pub async fn home(State(state): State<AppState>, user: MaybeUser) -> AppResult<Response> {
    let Some(account) = user.0.clone() else {
        let page = MessagePage { chrome: Chrome::new(&state, &user, "/jlpt"), title: tr("jlpt.title"), message: tr("jlpt.login_needed") };
        return Ok(render(&page)?.into_response());
    };
    let mut active = exam::active_for(&state.db, account.user.id).await?;
    if let Some(s) = &active {
        if s.time_is_up(now_ms()) {
            finish(&state, s).await?;
            active = None;
        }
    }
    let recent = exam::recent_finished(&state.db, account.user.id, 10).await?;
    let last_view = view_or_default(exam::last_view(&state.db, account.user.id).await?.as_deref());
    let mut levels = Vec::new();
    for level in LEVEL_ORDER.iter().filter(|l| l.starts_with('N')) {
        let usable = bank::candidates(&state.db, level).await?.len();
        levels.push(SelectOpt { value: (*level).to_owned(), label: tr_with("jlpt.level_option", &[("level", level), ("n", &usable.to_string())]), selected: *level == "N4" });
    }
    let page = JlptHomePage {
        chrome: Chrome::new(&state, &user, "/jlpt"),
        levels,
        templates: Template::ALL
            .iter()
            .map(|t| TemplateOpt {
                value: t.as_str().to_owned(),
                label: template_label(*t),
                detail: {
                    let [(_, g), (_, r), (_, l)] = t.counts();
                    tr_with("jlpt.template_detail", &[("n", &t.question_count().to_string()), ("g", &g.to_string()), ("r", &r.to_string()), ("l", &l.to_string())])
                },
                minutes: t.default_minutes(),
                checked: *t == Template::Jlpt,
            })
            .collect(),
        views: exam::VIEWS
            .iter()
            .map(|v| ViewOpt {
                value: v,
                label: tr(&format!("jlpt.view.{v}")),
                detail: tr(&format!("jlpt.view.{v}_detail")),
                checked: *v == last_view,
            })
            .collect(),
        active: active.map(|s| ActiveExamView {
            id: s.id,
            title: format!("{} · {}", s.level, Template::parse(&s.template).map(template_label).unwrap_or_default()),
            answered: tr_with("jlpt.answered_of", &[("a", &s.answers().len().to_string()), ("n", &s.question_ids().len().to_string())]),
        }),
        results: recent.iter().map(result_row).collect(),
    };
    Ok(render(&page)?.into_response())
}

pub fn result_row(s: &ExamSession) -> ExamResultRow {
    let (c, t) = (s.correct.unwrap_or(0), s.total.unwrap_or(0));
    ExamResultRow {
        href: format!("/jlpt/r/{}", s.id),
        title: format!("{} · {}", s.level, Template::parse(&s.template).map(template_label).unwrap_or_default()),
        score: format!("{c}/{t}"),
        pct: if t > 0 { format!("{}%", (c * 100 + t / 2) / t) } else { "–".into() },
        time: fmt_duration((s.finished_at.unwrap_or(s.started_at) - s.started_at) / 1000),
        date: labels::date(s.finished_at.unwrap_or(s.started_at)),
    }
}

#[derive(Deserialize)]
pub struct StartForm {
    level: String,
    template: String,
    minutes: Option<String>,
    no_limit: Option<String>,
    view: Option<String>,
}

pub async fn start(State(state): State<AppState>, RequireUser(user): RequireUser, Form(f): Form<StartForm>) -> AppResult<Response> {
    if let Some(active) = exam::active_for(&state.db, user.user.id).await? {
        return Ok(Redirect::to(&format!("/jlpt/s/{}", active.id)).into_response());
    }
    if !LEVEL_ORDER.contains(&f.level.as_str()) || !f.level.starts_with('N') {
        return Err(AppError::BadRequest(tr("jlpt.err.level")));
    }
    let template = Template::parse(&f.template).ok_or_else(|| AppError::BadRequest(tr("jlpt.err.template")))?;
    let duration_s = if f.no_limit.is_some() {
        None
    } else {
        let minutes: i64 = f.minutes.as_deref().unwrap_or_default().trim().parse().map_err(|_| AppError::BadRequest(tr("jlpt.err.minutes")))?;
        if !(1..=600).contains(&minutes) {
            return Err(AppError::BadRequest(tr("jlpt.err.minutes")));
        }
        Some(minutes * 60)
    };
    let candidates: Vec<core_exam::Candidate> = bank::candidates(&state.db, &f.level)
        .await?
        .into_iter()
        .map(|c| core_exam::Candidate { id: c.id, section: c.section, kind: c.kind, passage_id: c.passage_id, group_key: c.group_key })
        .collect();
    let ids = core_exam::select(&candidates, template, &mut rand::thread_rng());
    if ids.is_empty() {
        return Err(AppError::BadRequest(tr("jlpt.err.empty_bank")));
    }
    let view = view_or_default(f.view.as_deref());
    let s = exam::create(&state.db, user.user.id, &f.level, template.as_str(), &ids, duration_s, view).await?;
    let reference = s.id.to_string();
    let label = exam_title(&s);
    crate::track::event(&state, user.user.id, Event { kind: "exam_start", reference: &reference, label: Some(&label), ..Event::default() }).await;
    Ok(Redirect::to(&format!("/jlpt/s/{}", s.id)).into_response())
}

pub async fn take(State(state): State<AppState>, user: MaybeUser, Path(id): Path<i64>) -> AppResult<Response> {
    let Some(account) = user.0.clone() else { return Err(AppError::Unauthorized) };
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&account, &s)?;
    if s.status == "completed" {
        return Ok(Redirect::to(&format!("/jlpt/r/{id}")).into_response());
    }
    if !s.is_active() {
        return Ok(Redirect::to("/jlpt").into_response());
    }
    if s.time_is_up(now_ms()) {
        finish(&state, &s).await?;
        return Ok(Redirect::to(&format!("/jlpt/r/{id}")).into_response());
    }
    let ids = s.question_ids();
    let (questions, options, passages) = load_exam(&state, &ids).await?;
    let sections = build_paper(&questions, &options, &passages, &s.answers(), false);
    let page = ExamPage {
        chrome: Chrome::paper(&state, &user, &format!("/jlpt/s/{id}")),
        id,
        title: format!("{} · {}", s.level, Template::parse(&s.template).map(template_label).unwrap_or_default()),
        total: questions.len(),
        deadline: s.deadline().map(|d| d.to_string()).unwrap_or_default(),
        now: now_ms(),
        asset_version: crate::site::ASSET_VERSION.as_str(),
        sections,
        view: view_or_default(Some(&s.view)).to_owned(),
    };
    Ok(render(&page)?.into_response())
}

#[derive(Deserialize)]
pub struct ViewRequest {
    view: String,
}

/// Remember the layout chosen while taking the exam (`assets/exam.js`).
pub async fn set_view(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<i64>,
    Json(req): Json<ViewRequest>,
) -> AppResult<Response> {
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&user, &s)?;
    if !exam::VIEWS.contains(&req.view.as_str()) {
        return Err(AppError::BadRequest(tr("jlpt.err.view")));
    }
    if !exam::set_view(&state.db, id, &req.view).await? {
        return Ok((StatusCode::CONFLICT, Json(json!({ "closed": true }))).into_response());
    }
    Ok(Json(json!({ "saved": true })).into_response())
}

#[derive(Deserialize)]
pub struct AnswerRequest {
    question_id: String,
    choice: Option<i64>,
}

pub async fn answer(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<i64>,
    Json(req): Json<AnswerRequest>,
) -> AppResult<Response> {
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&user, &s)?;
    if !s.question_ids().contains(&req.question_id) || req.choice.is_some_and(|c| !(1..=4).contains(&c)) {
        return Err(AppError::BadRequest(tr("jlpt.err.answer")));
    }
    let first_answer = req.choice.is_some() && !s.answers().contains_key(&req.question_id);
    if !exam::save_answer(&state.db, &s, &req.question_id, req.choice).await? {
        return Ok((StatusCode::CONFLICT, Json(json!({ "closed": true }))).into_response());
    }
    if first_answer {
        crate::track::answers(&state, user.user.id, "exam", 1).await;
    }
    Ok(Json(json!({ "saved": true })).into_response())
}

/// Finish the exam. Without JavaScript the form carries the answers
/// (`<question id>=<choice>`); they are saved first.
pub async fn submit(
    State(state): State<AppState>,
    RequireUser(user): RequireUser,
    Path(id): Path<i64>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&user, &s)?;
    if s.is_active() {
        let ids = s.question_ids();
        for (qid, value) in &form {
            if let (true, Ok(choice)) = (ids.contains(qid), value.parse::<i64>()) {
                if (1..=4).contains(&choice) {
                    exam::save_answer(&state.db, &s, qid, Some(choice)).await?;
                }
            }
        }
        let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
        finish(&state, &s).await?;
    }
    Ok(Redirect::to(&format!("/jlpt/r/{id}")).into_response())
}

pub async fn abandon(State(state): State<AppState>, RequireUser(user): RequireUser, Path(id): Path<i64>) -> AppResult<Response> {
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&user, &s)?;
    exam::abandon(&state.db, id).await?;
    Ok(Redirect::to("/jlpt").into_response())
}

pub async fn result(State(state): State<AppState>, user: MaybeUser, Path(id): Path<i64>) -> AppResult<Html<String>> {
    let Some(account) = user.0.clone() else { return Err(AppError::Unauthorized) };
    let s = exam::get(&state.db, id).await?.ok_or(AppError::NotFound)?;
    require_owner(&account, &s)?;
    if s.status != "completed" {
        return Err(AppError::NotFound);
    }
    let reference = s.id.to_string();
    let label = exam_title(&s);
    crate::track::event(&state, account.user.id, Event { kind: "exam_review", reference: &reference, label: Some(&label), ..Event::default() }).await;
    let row = result_row(&s);
    result_page(&state, &user, &s, row.title.clone(), &format!("/jlpt/r/{id}")).await
}

/// Score and review of a finished exam, with every answer and key. Also used
/// by the superadmin console (`title` names the user there).
pub async fn result_page(state: &AppState, user: &MaybeUser, s: &ExamSession, title: String, here: &str) -> AppResult<Html<String>> {
    let ids = s.question_ids();
    let (questions, options, passages) = load_exam(state, &ids).await?;
    let sections = build_paper(&questions, &options, &passages, &s.answers(), true);
    let scores: Vec<SectionScore> = s.sections.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default();
    let row = result_row(s);
    render(&ResultPage {
        chrome: Chrome::paper(state, user, here),
        title,
        score: row.score,
        pct: row.pct,
        time: row.time,
        scores: scores
            .iter()
            .map(|sc| ScoreView {
                label: section_label(&sc.section),
                score: format!("{}/{}", sc.correct, sc.total),
                width: if sc.total > 0 { (sc.correct * 100 / sc.total) as u32 } else { 0 },
            })
            .collect(),
        sections,
    })
}

/// Bank media for logged-in users (licensing is still open, see PRD 005).
pub async fn media_file(State(state): State<AppState>, RequireUser(_): RequireUser, Path(path): Path<String>, req: Request) -> Response {
    if path.split('/').any(|p| p == ".." || p.is_empty()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    if crate::site::media_base().is_some() {
        return axum::response::Redirect::temporary(&media(&path)).into_response();
    }
    let mut inner = Request::new(axum::body::Body::empty());
    *inner.uri_mut() = Uri::try_from(format!("/{path}")).unwrap_or_default();
    for name in [header::RANGE, header::IF_NONE_MATCH, header::IF_MODIFIED_SINCE] {
        if let Some(v) = req.headers().get(&name) {
            inner.headers_mut().insert(name, v.clone());
        }
    }
    match state.bank_media.clone().oneshot(inner).await {
        Ok(r) => r.map(axum::body::Body::new).into_response(),
        Err(never) => match never {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opt(label: &str) -> BankOption {
        BankOption { question_id: "q".into(), value: 1, label_html: label.into() }
    }

    #[test]
    fn columns_follow_option_length() {
        assert_eq!(option_columns(&[opt("山"), opt("<u>川</u>")]), 4);
        assert_eq!(option_columns(&[opt("にわたって"), opt("abcdefghijklmnop")]), 4);
        assert_eq!(option_columns(&[opt("聞いてもらうことで")]), 2);
        assert_eq!(option_columns(&[opt("今では携帯電話にはいろいろな用事があるそうです。")]), 1);
    }
}
