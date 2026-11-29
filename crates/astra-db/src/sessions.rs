use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

use crate::users::User;
use crate::Db;

pub const SESSION_TTL_SECONDS: i64 = 30 * 24 * 3600;

fn hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

/// Start a session and return the token to put in the cookie.
pub async fn create(db: &Db, user_id: i64) -> sqlx::Result<String> {
    let token = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let now = astra_core::now();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, created_at, expires_at) VALUES (?, ?, ?, ?)")
        .bind(hash(&token))
        .bind(user_id)
        .bind(now)
        .bind(now + SESSION_TTL_SECONDS)
        .execute(db)
        .await?;
    // Opportunistic cleanup keeps the table small without a background job.
    sqlx::query("DELETE FROM sessions WHERE expires_at < ?").bind(now).execute(db).await?;
    Ok(token)
}

pub async fn user_for_token(db: &Db, token: &str) -> sqlx::Result<Option<User>> {
    sqlx::query_as::<_, User>(
        "SELECT u.id, u.discord_id, u.username, u.avatar_url, u.created_at, u.last_login_at, u.lang, u.role, u.blocked_at, u.leaderboard_hidden
         FROM sessions s JOIN users u ON u.id = s.user_id
         WHERE s.token_hash = ? AND s.expires_at > ? AND u.blocked_at IS NULL",
    )
    .bind(hash(token))
    .bind(astra_core::now())
    .fetch_optional(db)
    .await
}

pub async fn delete(db: &Db, token: &str) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE token_hash = ?")
        .bind(hash(token))
        .execute(db)
        .await?;
    Ok(())
}
