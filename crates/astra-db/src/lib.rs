//! SQLite storage shared by the web server and the Discord bot.

use std::str::FromStr;

use anyhow::Context;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};

pub mod activity;
pub mod attempts;
pub mod bank;
pub mod deck;
pub mod exam;
pub mod leaderboard;
pub mod llm_log;
pub mod progress;
pub mod sessions;
pub mod settings;
pub mod stats;
pub mod users;

pub type Db = sqlx::SqlitePool;

/// Open (creating if needed) the database and apply pending migrations.
pub async fn connect(database_url: &str) -> anyhow::Result<Db> {
    let options = SqliteConnectOptions::from_str(database_url)
        .with_context(|| format!("invalid DATABASE_URL {database_url}"))?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .foreign_keys(true);
    let db = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await
        .with_context(|| format!("opening {database_url}"))?;
    sqlx::migrate!("./migrations").run(&db).await.context("running migrations")?;
    Ok(db)
}

/// In-memory database for tests.
pub async fn connect_memory() -> anyhow::Result<Db> {
    let options = SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    Ok(db)
}
