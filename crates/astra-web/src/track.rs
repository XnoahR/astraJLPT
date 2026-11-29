//! Recording what users do (PRD 011) and their answer counts (PRD 012).
//! Never fails a request: a recording error is only logged.

use astra_db::activity::{self, Event};

use crate::state::AppState;

pub async fn event(state: &AppState, user_id: i64, e: Event<'_>) {
    if let Err(err) = activity::log(&state.db, user_id, &e, astra_core::now()).await {
        tracing::warn!("activity {}: {err}", e.kind);
    }
}

/// `n` newly answered questions from `source` (`paper`, `exam`, `latihan`).
pub async fn answers(state: &AppState, user_id: i64, source: &str, n: i64) {
    if let Err(err) = activity::count_answers(&state.db, user_id, source, n, astra_core::now()).await {
        tracing::warn!("answer count {source}: {err}");
    }
}
