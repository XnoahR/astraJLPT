//! `/`: the home menu. The reader's level catalog stays at `/index.html`.

use axum::extract::State;
use axum::response::Html;

use crate::error::AppResult;
use crate::i18n::tr;
use crate::session::MaybeUser;
use crate::state::AppState;
use crate::views::{render, Chrome, MenuCard, MenuPage};

/// (link, word on the card, i18n key); no link: coming later.
const MENU: [(Option<&str>, &str, &str); 5] = [
    (Some("/latihan"), "練習", "practice"),
    (Some("/jlpt"), "試験", "exam"),
    (Some("/leaderboard"), "順位", "leaderboard"),
    (None, "単語", "flashcard"),
    (None, "復習", "review"),
];

pub async fn page(State(state): State<AppState>, user: MaybeUser) -> AppResult<Html<String>> {
    // translated like the reader: the page carries its settings panel
    let chrome = Chrome::paper(&state, &user, "/");
    let cards = MENU
        .iter()
        .map(|&(href, kanji, key)| MenuCard {
            href: href.map(str::to_owned),
            kanji,
            label: tr(&format!("home.{key}")),
            description: tr(&format!("home.{key}_desc")),
        })
        .collect();
    render(&MenuPage { chrome, title: tr("home.title"), subtitle: tr("home.subtitle"), foot: tr("home.foot"), back: None, cards })
}
