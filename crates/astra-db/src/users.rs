use crate::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct User {
    pub id: i64,
    pub discord_id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub created_at: i64,
    pub last_login_at: i64,
    /// Preferred UI language (`"id"`/`"en"`), if the user picked one.
    pub lang: Option<String>,
}

const COLUMNS: &str = "id, discord_id, username, avatar_url, created_at, last_login_at, lang";

/// Create the user on first login, or refresh their name and avatar.
pub async fn upsert(db: &Db, discord_id: &str, username: &str, avatar_url: Option<&str>) -> sqlx::Result<User> {
    let now = astra_core::now();
    sqlx::query_as::<_, User>(&format!(
        "INSERT INTO users (discord_id, username, avatar_url, created_at, last_login_at)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT (discord_id) DO UPDATE SET
             username = excluded.username,
             avatar_url = excluded.avatar_url,
             last_login_at = excluded.last_login_at
         RETURNING {COLUMNS}"
    ))
    .bind(discord_id)
    .bind(username)
    .bind(avatar_url)
    .bind(now)
    .fetch_one(db)
    .await
}

pub async fn get(db: &Db, id: i64) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(&format!("SELECT {COLUMNS} FROM users WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn by_discord_id(db: &Db, discord_id: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(&format!("SELECT {COLUMNS} FROM users WHERE discord_id = ?"))
        .bind(discord_id)
        .fetch_optional(db)
        .await
}

pub async fn set_lang(db: &Db, id: i64, lang: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET lang = ? WHERE id = ?").bind(lang).bind(id).execute(db).await?;
    Ok(())
}
