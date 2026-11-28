//! Askama page structs. Every page embeds a [`Chrome`] for the header.
//! Editorial HTML fields (`*_html`) are trusted repository content and are
//! rendered with `|safe`; everything else is auto-escaped.

use askama::Template;
use axum::response::Html;

use crate::error::AppResult;
use crate::session::MaybeUser;
use crate::state::AppState;

pub fn render<T: Template>(page: &T) -> AppResult<Html<String>> {
    Ok(Html(page.render()?))
}

pub struct UserView {
    pub id: i64,
    pub username: String,
    pub avatar_url: Option<String>,
    pub is_admin: bool,
}

pub struct Chrome {
    pub user: Option<UserView>,
    pub discord_login: bool,
    pub dev_login: bool,
}

impl Chrome {
    pub fn new(state: &AppState, user: &MaybeUser) -> Self {
        Self {
            user: user.0.as_ref().map(|u| UserView {
                id: u.user.id,
                username: u.user.username.clone(),
                avatar_url: u.user.avatar_url.clone(),
                is_admin: u.is_admin,
            }),
            discord_login: state.config.discord_oauth.is_some(),
            dev_login: state.config.dev_login,
        }
    }
}

// ---------------------------------------------------------------- index

pub struct UnitRow {
    pub id: String,
    pub title: String,
    pub kind_label: String,
    pub scored: usize,
    pub uncertainty: String,
    pub my_score: String,
}

pub struct LevelView {
    pub level: String,
    pub units: Vec<UnitRow>,
}

#[derive(Template)]
#[template(path = "index.html")]
pub struct IndexPage {
    pub chrome: Chrome,
    pub levels: Vec<LevelView>,
    pub total_units: usize,
    pub total_questions: usize,
}

// ---------------------------------------------------------------- unit

pub struct OptView {
    pub n: usize,
    pub html: String,
}

pub struct ItemView {
    pub id: String,
    pub is_question: bool,
    pub scored: bool,
    pub kind: String,
    pub html: String,
    pub options: Vec<OptView>,
}

pub struct SectionView {
    pub heading_html: String,
    pub part_label: String,
    pub items: Vec<ItemView>,
}

#[derive(Template)]
#[template(path = "unit.html")]
pub struct UnitPage {
    pub chrome: Chrome,
    pub unit_id: String,
    pub title: String,
    pub level: String,
    pub kind_label: String,
    pub scored: usize,
    pub reader_path: String,
    pub logged_in: bool,
    pub ai_ready: bool,
    /// The user's ranked (first) result on this unit, if any.
    pub my_ranked: Option<String>,
    pub sections: Vec<SectionView>,
}

// ---------------------------------------------------------------- leaderboard

pub struct LevelTab {
    pub label: String,
    pub href: String,
    pub active: bool,
}

pub struct BoardRow {
    pub rank: usize,
    pub medal: &'static str,
    pub user_id: i64,
    pub username: String,
    pub avatar_url: Option<String>,
    pub main: String,
    pub detail: String,
    pub is_me: bool,
}

#[derive(Template)]
#[template(path = "leaderboard.html")]
pub struct LeaderboardPage {
    pub chrome: Chrome,
    pub heading: String,
    pub subtitle: String,
    pub tabs: Vec<LevelTab>,
    pub unit_link: Option<String>,
    pub rows: Vec<BoardRow>,
}

pub fn medal(rank: usize) -> &'static str {
    match rank {
        1 => "🥇",
        2 => "🥈",
        3 => "🥉",
        _ => "",
    }
}

// ---------------------------------------------------------------- profile

pub struct PartView {
    pub label: String,
    pub pct: String,
    pub detail: String,
    pub width: u32,
}

pub struct RecentView {
    pub unit_id: String,
    pub title: String,
    pub score: String,
    pub duration: String,
    pub ranked: bool,
}

#[derive(Template)]
#[template(path = "profile.html")]
pub struct ProfilePage {
    pub chrome: Chrome,
    pub username: String,
    pub avatar_url: Option<String>,
    pub rank: String,
    pub points: i64,
    pub units: i64,
    pub accuracy: String,
    pub parts: Vec<PartView>,
    pub recent: Vec<RecentView>,
}

// ---------------------------------------------------------------- admin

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
    pub providers: Vec<SelectOpt>,
    pub efforts: Vec<SelectOpt>,
    pub base_url: String,
    pub model: String,
    pub default_model: String,
    pub fallbacks: bool,
    pub max_tokens: u32,
    pub daily_limit: i64,
    pub language: String,
    pub key_status: String,
    pub key_unreadable: bool,
    pub status: String,
    pub ready: bool,
    pub notice: Option<String>,
    pub notice_is_error: bool,
    pub usage: Vec<UsageView>,
}

// ---------------------------------------------------------------- misc

#[derive(Template)]
#[template(path = "dev_login.html")]
pub struct DevLoginPage {
    pub chrome: Chrome,
    pub admin_hint: String,
}

#[derive(Template)]
#[template(path = "message.html")]
pub struct MessagePage {
    pub chrome: Chrome,
    pub title: String,
    pub message: String,
}
