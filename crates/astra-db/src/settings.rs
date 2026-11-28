//! Plain key/value settings. Sensitive values are encrypted by the caller
//! (see `astra-llm`) before they reach this table.

use std::collections::HashMap;

use crate::Db;

pub async fn get_prefix(db: &Db, prefix: &str) -> sqlx::Result<HashMap<String, String>> {
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT key, value FROM settings WHERE key LIKE ? || '%'")
        .bind(prefix)
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().collect())
}

pub async fn set(db: &Db, key: &str, value: &str) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value")
        .bind(key)
        .bind(value)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete(db: &Db, key: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM settings WHERE key = ?").bind(key).execute(db).await?;
    Ok(())
}
