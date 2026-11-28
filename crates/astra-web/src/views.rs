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
        Self { tr: Tr(lang), head: site::snippet(state, user, lang, next, false) }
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
