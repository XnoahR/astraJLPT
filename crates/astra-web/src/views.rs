//! Askama pages for AstraRust's own screens (admin, dev login, messages).
//! They reuse the reader's stylesheets and topbar so they look like the rest of
//! the site; all text goes through `chrome.tr.t("key")`.

use askama::Template;
use axum::response::Html;

use crate::error::AppResult;
use crate::i18n::{self, Tr};
use crate::session::MaybeUser;
use crate::site;
use crate::state::AppState;

pub fn render<T: Template>(page: &T) -> AppResult<Html<String>> {
    Ok(Html(page.render()?))
}

pub struct Chrome {
    pub tr: Tr,
    /// `<head>` additions: config for the account widget, styles, scripts.
    pub head: String,
    /// The reader's stylesheets, settings panel and scripts (paper-shaped pages).
    pub reader: std::sync::Arc<crate::reader_chrome::ReaderChrome>,
}

impl Chrome {
    pub fn new(state: &AppState, user: &MaybeUser, next: &str) -> Self {
        let lang = i18n::current();
        Self { tr: Tr(lang), head: site::snippet(state, user, lang, next, false, None), reader: state.reader_chrome.clone() }
    }

    /// For pages shaped like a reader paper: the reader's settings panel is
    /// translated like on the reader itself.
    pub fn paper(state: &AppState, user: &MaybeUser, next: &str) -> Self {
        let lang = i18n::current();
        Self { tr: Tr(lang), head: site::snippet(state, user, lang, next, true, None), reader: state.reader_chrome.clone() }
    }
}

pub struct SelectOpt {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

pub struct UsageView {
    pub day: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

#[derive(Template)]
#[template(path = "admin.html")]
pub struct AdminPage {
    pub chrome: Chrome,
    pub status: String,
    pub ready: bool,
    pub profiles: Vec<ProfileRow>,
    pub can_add: bool,
    pub max_tokens: u32,
    pub daily_limit: i64,
    pub language: String,
    pub notice: Option<String>,
    pub notice_is_error: bool,
    pub usage: Vec<UsageView>,
}

/// One LLM provider profile in the admin list.
pub struct ProfileRow {
    pub id: String,
    pub position: usize,
    pub name: String,
    pub preset: String,
    pub format: String,
    pub model: String,
    pub base_url: String,
    pub enabled: bool,
    pub ready: bool,
    pub status: String,
    pub key_status: String,
    pub first: bool,
    pub last: bool,
}

#[derive(Template)]
#[template(path = "admin_profile.html")]
pub struct ProfilePage {
    pub chrome: Chrome,
    pub is_new: bool,
    pub id: String,
    pub name: String,
    pub presets: Vec<SelectOpt>,
    pub formats: Vec<SelectOpt>,
    pub efforts: Vec<SelectOpt>,
    pub base_url: String,
    pub model: String,
    pub headers_text: String,
    pub server_fallbacks: bool,
    pub enabled: bool,
    pub key_status: String,
    /// Presets for the form script (already safe inside `<script>`).
    pub presets_json: String,
    pub notice: Option<String>,
    pub notice_is_error: bool,
}

pub struct StatView {
    pub value: String,
    pub label: String,
}

pub struct DomainView {
    pub label: String,
    pub pct: String,
    pub width: u32,
    pub detail: String,
}

pub struct ProgressRow {
    pub title: String,
    pub href: String,
    pub answered: String,
    pub done_width: u32,
    pub finished: bool,
    pub accuracy: String,
    pub first_try: String,
    pub time: String,
    pub updated: String,
}

pub struct LevelProgress {
    pub label: String,
    pub summary: String,
    pub rows: Vec<ProgressRow>,
}

#[derive(Template)]
#[template(path = "progress.html")]
pub struct ProgressPage {
    pub chrome: Chrome,
    pub username: String,
    pub empty: bool,
    pub exams: Vec<ExamResultRow>,
    pub stats: Vec<StatView>,
    pub domains: Vec<DomainView>,
    pub levels: Vec<LevelProgress>,
}

// ---------------------------------------------------------------- JLPT mode

pub struct TemplateOpt {
    pub value: String,
    pub label: String,
    pub detail: String,
    pub minutes: u32,
    pub checked: bool,
}

pub struct ActiveExamView {
    pub id: i64,
    pub title: String,
    pub answered: String,
}

pub struct ExamResultRow {
    pub href: String,
    pub title: String,
    pub score: String,
    pub pct: String,
    pub time: String,
    pub date: String,
}

/// An exam layout to choose on the start form.
pub struct ViewOpt {
    pub value: &'static str,
    pub label: String,
    pub detail: String,
    pub checked: bool,
}

#[derive(Template)]
#[template(path = "jlpt_home.html")]
pub struct JlptHomePage {
    pub chrome: Chrome,
    pub levels: Vec<SelectOpt>,
    pub templates: Vec<TemplateOpt>,
    pub views: Vec<ViewOpt>,
    pub active: Option<ActiveExamView>,
    pub results: Vec<ExamResultRow>,
}

pub struct OptionView {
    pub value: i64,
    pub html: String,
    pub checked: bool,
    /// Results page: this option is the key.
    pub is_key: bool,
    /// Results page: reveal the key because the visitor chose something else.
    pub show_key: bool,
}

pub struct QuestionView {
    pub id: String,
    pub number: usize,
    pub prompt_html: String,
    pub context_html: Option<String>,
    pub audio: Option<String>,
    /// The audio is the previous question's: hidden on the paper (played
    /// once for both), shown again in the one-question-per-screen layout.
    pub audio_repeat: bool,
    /// `id` of the passage this question is about.
    pub passage: Option<String>,
    pub images: Vec<String>,
    /// Options per row the text wants; the reader's app.js lowers it to what fits.
    pub columns: u8,
    pub answered: bool,
    pub reveal: bool,
    pub correct: bool,
    pub key: i64,
    pub note: Option<String>,
    pub transcript: Option<String>,
    pub options: Vec<OptionView>,
}

pub struct PassageView {
    pub anchor: String,
    pub title: Option<String>,
    pub content_html: String,
    pub images: Vec<String>,
}

pub struct ItemView {
    pub passage: Option<PassageView>,
    pub question: Option<QuestionView>,
}

pub struct GroupView {
    pub number: usize,
    pub instruction: String,
    pub items: Vec<ItemView>,
}

pub struct ExamSectionView {
    pub section: String,
    pub anchor: String,
    pub heading: String,
    pub short: String,
    pub groups: Vec<GroupView>,
}

#[derive(Template)]
#[template(path = "jlpt_exam.html")]
pub struct ExamPage {
    pub chrome: Chrome,
    pub id: i64,
    pub title: String,
    pub total: usize,
    /// Unix ms, empty without a time limit.
    pub deadline: String,
    pub now: i64,
    pub asset_version: &'static str,
    pub sections: Vec<ExamSectionView>,
    /// `paper` or `focus`.
    pub view: String,
}

pub struct ScoreView {
    pub label: String,
    pub score: String,
    pub width: u32,
}

#[derive(Template)]
#[template(path = "jlpt_result.html")]
pub struct ResultPage {
    pub chrome: Chrome,
    pub title: String,
    pub score: String,
    pub pct: String,
    pub time: String,
    pub scores: Vec<ScoreView>,
    pub sections: Vec<ExamSectionView>,
}

#[derive(Template)]
#[template(path = "dev_login.html")]
pub struct DevLoginPage {
    pub chrome: Chrome,
    pub next: String,
    pub admin_hint: String,
}

// ---------------------------------------------------------------- leaderboard

pub struct LeaderTab {
    pub href: String,
    pub label: String,
    pub current: bool,
}

pub struct LeaderRow {
    pub rank: usize,
    pub name: String,
    pub initial: String,
    pub avatar: Option<String>,
    pub value: String,
    pub sub: String,
    pub me: bool,
}

#[derive(Template)]
#[template(path = "leaderboard.html")]
pub struct LeaderboardPage {
    pub chrome: Chrome,
    pub tabs: Vec<LeaderTab>,
    pub levels: Vec<LeaderTab>,
    pub note: String,
    pub rows: Vec<LeaderRow>,
    /// The viewer's own row when they are below the top rows.
    pub own: Option<LeaderRow>,
    pub empty: String,
    pub empty_href: &'static str,
    pub empty_action: String,
    pub hidden: bool,
    pub self_note: String,
    pub back: String,
}

// ---------------------------------------------------------------- superadmin

#[derive(Template)]
#[template(path = "superadmin_login.html")]
pub struct SuperLoginPage {
    pub chrome: Chrome,
    pub base: &'static str,
    pub error: Option<String>,
}

pub struct SuperUserView {
    pub href: String,
    pub name: String,
    pub initial: String,
    pub discord_id: String,
    pub avatar: Option<String>,
    pub role_label: String,
    /// Admin by role or by `ASTRA_ADMIN_DISCORD_IDS`.
    pub admin: bool,
    pub env_admin: bool,
    pub blocked: bool,
    pub blocked_since: String,
    pub joined: String,
    pub last_login: String,
    pub papers: i64,
    pub exams: i64,
    pub cards: i64,
    pub sessions: i64,
}

#[derive(Template)]
#[template(path = "superadmin_users.html")]
pub struct SuperUsersPage {
    pub chrome: Chrome,
    pub base: &'static str,
    pub rows: Vec<SuperUserView>,
    pub summary: String,
    pub search: String,
    pub filters: Vec<SelectOpt>,
    pub page_label: String,
    pub prev: Option<String>,
    pub next: Option<String>,
}

pub struct SuperPaperRow {
    pub href: String,
    pub title: String,
    pub answered: String,
    pub accuracy: String,
    pub updated: String,
}

pub struct SuperDeckRow {
    pub title: String,
    pub known: i64,
    pub weak: i64,
    pub notes: i64,
}

#[derive(Template)]
#[template(path = "superadmin_user.html")]
pub struct SuperUserPage {
    pub chrome: Chrome,
    pub base: &'static str,
    pub u: SuperUserView,
    pub roles: Vec<SelectOpt>,
    pub papers: Vec<SuperPaperRow>,
    pub exams: Vec<ExamResultRow>,
    pub decks: Vec<SuperDeckRow>,
    pub activity: Vec<SuperActivityRow>,
    pub cards_href: String,
    pub notice: Option<String>,
}

pub struct SuperActivityRow {
    pub when: String,
    pub kind: &'static str,
    pub kind_label: String,
    pub label: String,
    pub detail: String,
    pub href: Option<String>,
}

pub struct SuperAnswerRow {
    pub number: usize,
    pub domain: String,
    pub selected: String,
    pub key: String,
    /// `ok`, `bad`, or empty (not answered / unscored / stale).
    pub verdict: &'static str,
    pub verdict_label: String,
    pub first: String,
}

#[derive(Template)]
#[template(path = "superadmin_paper.html")]
pub struct SuperPaperPage {
    pub chrome: Chrome,
    pub user_name: String,
    pub user_href: String,
    pub title: String,
    pub summary: String,
    pub paper_href: String,
    pub rows: Vec<SuperAnswerRow>,
}

pub struct SuperCardRow {
    pub deck: String,
    pub lesson: String,
    pub head: String,
    pub correct: i64,
    pub wrong: i64,
    /// `ok`, `bad` or empty.
    pub last: &'static str,
    pub last_label: String,
    pub updated: String,
}

#[derive(Template)]
#[template(path = "superadmin_cards.html")]
pub struct SuperCardsPage {
    pub chrome: Chrome,
    pub user_name: String,
    pub user_href: String,
    pub here: String,
    pub decks: Vec<SelectOpt>,
    pub summary: String,
    pub rows: Vec<SuperCardRow>,
}

#[derive(Template)]
#[template(path = "message.html")]
pub struct MessagePage {
    pub chrome: Chrome,
    pub title: String,
    pub message: String,
}

/// One choice on a menu page (home, practice hub): a card with a vertical word.
pub struct MenuCard {
    /// `None`: not available yet.
    pub href: Option<String>,
    /// Large label drawn on the card.
    pub kanji: &'static str,
    pub label: String,
    pub description: String,
}

#[derive(Template)]
#[template(path = "menu.html")]
pub struct MenuPage {
    pub chrome: Chrome,
    pub title: String,
    pub subtitle: String,
    pub foot: String,
    /// Link back up, `(href, label)`.
    pub back: Option<(String, String)>,
    pub cards: Vec<MenuCard>,
}

// ---------------------------------------------------------------- practice (Kotoba, Bunpou)

pub struct LevelTab {
    pub level: String,
    pub href: String,
    pub active: bool,
}

pub struct LessonTile {
    pub href: String,
    pub label: String,
    pub sub: Option<String>,
    /// Known share, 0–100.
    pub pct: i64,
    pub cards_text: String,
    pub known_text: Option<String>,
    pub weak_text: Option<String>,
}

pub struct LessonGroup {
    pub title: String,
    pub tiles: Vec<LessonTile>,
}

#[derive(Template)]
#[template(path = "latihan_deck.html")]
pub struct DeckPage {
    pub chrome: Chrome,
    pub title: String,
    /// 言葉 / 文法
    pub kanji: &'static str,
    /// Cards, known and to review in the chosen level (logged in only).
    pub stats: Option<(i64, i64, i64)>,
    pub level_pct: i64,
    pub intro: String,
    pub levels: Vec<LevelTab>,
    pub level: String,
    pub groups: Vec<LessonGroup>,
    pub logged_in: bool,
}

pub struct ExampleView {
    pub jp: String,
    pub tr: String,
    pub audio: Option<String>,
}

pub struct ClipView {
    pub jp: String,
    pub tr: String,
    pub picture: Option<String>,
    pub audio: Option<String>,
    pub source: String,
}

pub struct RelatedView {
    pub label: String,
    pub word: String,
    pub meaning: String,
}

pub struct StudyCard {
    pub id: String,
    pub number: usize,
    pub head: String,
    pub reading: String,
    pub pitch: String,
    pub audio: Option<String>,
    pub pos: String,
    pub meaning: String,
    pub notes: String,
    pub formula: String,
    pub nuance: String,
    pub related: Vec<RelatedView>,
    pub examples: Vec<ExampleView>,
    pub clips: Vec<ClipView>,
    /// `known`, `weak` or empty.
    pub state: &'static str,
}

#[derive(Template)]
#[template(path = "latihan_study.html")]
pub struct StudyPage {
    pub chrome: Chrome,
    pub deck: String,
    /// `語彙 N5 · 第1課` shown on each card.
    pub meta: String,
    pub title: String,
    pub level: String,
    pub lesson: String,
    pub lesson_sub: Option<String>,
    pub back_href: String,
    pub quiz_href: String,
    pub cards: Vec<StudyCard>,
    pub asset_version: String,
}

#[derive(Template)]
#[template(path = "latihan_quiz.html")]
pub struct QuizPage {
    pub chrome: Chrome,
    pub title: String,
    pub level: String,
    pub lesson: String,
    pub back_href: String,
    pub study_href: String,
    /// Questions and answer cards for practice.js (already safe inside `<script>`).
    pub data_json: String,
    pub asset_version: String,
}
