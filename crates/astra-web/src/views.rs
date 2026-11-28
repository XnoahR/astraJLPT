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
}

impl Chrome {
    pub fn new(state: &AppState, user: &MaybeUser, next: &str) -> Self {
        let lang = i18n::current();
        Self { tr: Tr(lang), head: site::snippet(state, user, lang, next, false, None) }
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
    pub status: String,
    pub ready: bool,
    pub notice: Option<String>,
    pub notice_is_error: bool,
    pub usage: Vec<UsageView>,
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
    pub stats: Vec<StatView>,
    pub domains: Vec<DomainView>,
    pub levels: Vec<LevelProgress>,
}

#[derive(Template)]
#[template(path = "dev_login.html")]
pub struct DevLoginPage {
    pub chrome: Chrome,
    pub next: String,
    pub admin_hint: String,
}

#[derive(Template)]
#[template(path = "message.html")]
pub struct MessagePage {
    pub chrome: Chrome,
    pub title: String,
    pub message: String,
}
