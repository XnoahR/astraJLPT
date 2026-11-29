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
    /// `user` or `admin` (see [`ROLES`]).
    pub role: String,
    /// Unix seconds when the account was blocked; `None` = active.
    pub blocked_at: Option<i64>,
    /// The user chose to stay off the leaderboard.
    pub leaderboard_hidden: bool,
}

pub const ROLES: [&str; 2] = ["user", "admin"];

pub const COLUMNS: &str = "id, discord_id, username, avatar_url, created_at, last_login_at, lang, role, blocked_at, leaderboard_hidden";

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

pub async fn set_role(db: &Db, id: i64, role: &str) -> sqlx::Result<bool> {
    if !ROLES.contains(&role) {
        return Ok(false);
    }
    let done = sqlx::query("UPDATE users SET role = ? WHERE id = ?").bind(role).bind(id).execute(db).await?;
    Ok(done.rows_affected() == 1)
}

pub async fn set_leaderboard_hidden(db: &Db, id: i64, hidden: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET leaderboard_hidden = ? WHERE id = ?").bind(hidden).bind(id).execute(db).await?;
    Ok(())
}

/// Block or unblock. Blocking also ends every session of the account.
pub async fn set_blocked(db: &Db, id: i64, blocked: bool) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let done = if blocked {
        sqlx::query("UPDATE users SET blocked_at = COALESCE(blocked_at, ?) WHERE id = ?").bind(astra_core::now()).bind(id).execute(&mut *tx).await?
    } else {
        sqlx::query("UPDATE users SET blocked_at = NULL WHERE id = ?").bind(id).execute(&mut *tx).await?
    };
    if blocked {
        sqlx::query("DELETE FROM sessions WHERE user_id = ?").bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(done.rows_affected() == 1)
}

/// Which accounts a listing shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Admins,
    Blocked,
}

/// One row of the superadmin's user list, with activity counts.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserRow {
    pub id: i64,
    pub discord_id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub created_at: i64,
    pub last_login_at: i64,
    pub role: String,
    pub blocked_at: Option<i64>,
    /// Reader papers with at least one answer.
    pub papers: i64,
    /// Finished JLPT mode exams.
    pub exams: i64,
    /// Practice cards answered at least once.
    pub cards: i64,
    /// Sessions that have not expired.
    pub sessions: i64,
}

/// Users matching `search` (name or Discord id) and `filter`, most recently
/// active first, with the total count for paging. `admin_ids` are the
/// Discord ids that are admins through the environment.
pub async fn list(db: &Db, search: &str, filter: Filter, admin_ids: &[String], limit: i64, offset: i64) -> sqlx::Result<(Vec<UserRow>, i64)> {
    let pattern = format!("%{}%", search.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    // Environment admins are ids, not rows: pass them as a JSON array. Every
    // query references ?1..?4 so the same binds fit both statements.
    let env_admins = serde_json::to_string(admin_ids).unwrap_or_else(|_| "[]".into());
    let filter_sql = match filter {
        Filter::All => "1",
        Filter::Admins => "(u.role = 'admin' OR u.discord_id IN (SELECT value FROM json_each(?4)))",
        Filter::Blocked => "u.blocked_at IS NOT NULL",
    };
    let wher = format!("(u.username LIKE ?1 ESCAPE '\\' OR u.discord_id LIKE ?1 ESCAPE '\\') AND {filter_sql} AND ?4 = ?4");
    let total: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM users u WHERE {wher} AND ?2 = ?2 AND ?3 = ?3"))
        .bind(&pattern)
        .bind(limit)
        .bind(offset)
        .bind(&env_admins)
        .fetch_one(db)
        .await?;
    let rows = sqlx::query_as::<_, UserRow>(&format!(
        "SELECT u.id, u.discord_id, u.username, u.avatar_url, u.created_at, u.last_login_at, u.role, u.blocked_at,
                (SELECT COUNT(*) FROM progress p WHERE p.user_id = u.id AND p.answered > 0) AS papers,
                (SELECT COUNT(*) FROM exam_sessions e WHERE e.user_id = u.id AND e.status = 'completed') AS exams,
                (SELECT COUNT(*) FROM deck_progress d WHERE d.user_id = u.id) AS cards,
                (SELECT COUNT(*) FROM sessions s WHERE s.user_id = u.id AND s.expires_at > strftime('%s','now')) AS sessions
         FROM users u WHERE {wher}
         ORDER BY u.last_login_at DESC, u.id DESC LIMIT ?2 OFFSET ?3"
    ))
    .bind(&pattern)
    .bind(limit)
    .bind(offset)
    .bind(&env_admins)
    .fetch_all(db)
    .await?;
    Ok((rows, total))
}

/// One user's row (same counts as [`list`]).
pub async fn row(db: &Db, id: i64) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(
        "SELECT u.id, u.discord_id, u.username, u.avatar_url, u.created_at, u.last_login_at, u.role, u.blocked_at,
                (SELECT COUNT(*) FROM progress p WHERE p.user_id = u.id AND p.answered > 0) AS papers,
                (SELECT COUNT(*) FROM exam_sessions e WHERE e.user_id = u.id AND e.status = 'completed') AS exams,
                (SELECT COUNT(*) FROM deck_progress d WHERE d.user_id = u.id) AS cards,
                (SELECT COUNT(*) FROM sessions s WHERE s.user_id = u.id AND s.expires_at > strftime('%s','now')) AS sessions
         FROM users u WHERE u.id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

pub async fn set_lang(db: &Db, id: i64, lang: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET lang = ? WHERE id = ?").bind(lang).bind(id).execute(db).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn roles_blocking_and_listing() {
        let db = crate::connect_memory().await.unwrap();
        let a = upsert(&db, "111", "alice", None).await.unwrap();
        let b = upsert(&db, "222", "bob_100%", None).await.unwrap();
        assert_eq!((a.role.as_str(), a.blocked_at), ("user", None));

        assert!(set_role(&db, a.id, "admin").await.unwrap());
        assert!(!set_role(&db, a.id, "owner").await.unwrap(), "unknown roles are refused");
        assert_eq!(get(&db, a.id).await.unwrap().unwrap().role, "admin");

        // Blocking ends the sessions; the token stops working.
        let token = crate::sessions::create(&db, b.id).await.unwrap();
        assert!(crate::sessions::user_for_token(&db, &token).await.unwrap().is_some());
        assert!(set_blocked(&db, b.id, true).await.unwrap());
        assert!(crate::sessions::user_for_token(&db, &token).await.unwrap().is_none());
        let blocked_at = get(&db, b.id).await.unwrap().unwrap().blocked_at;
        assert!(blocked_at.is_some());
        set_blocked(&db, b.id, true).await.unwrap();
        assert_eq!(get(&db, b.id).await.unwrap().unwrap().blocked_at, blocked_at, "blocking twice keeps the first time");
        // A blocked user who logs in again is still blocked (upsert keeps it).
        assert!(upsert(&db, "222", "bob_100%", None).await.unwrap().blocked_at.is_some());

        let (all, n) = list(&db, "", Filter::All, &[], 50, 0).await.unwrap();
        assert_eq!((all.len(), n), (2, 2));
        assert_eq!(list(&db, "", Filter::Blocked, &[], 50, 0).await.unwrap().1, 1);
        assert_eq!(list(&db, "", Filter::Admins, &[], 50, 0).await.unwrap().1, 1);
        assert_eq!(list(&db, "", Filter::Admins, &["222".into()], 50, 0).await.unwrap().1, 2, "environment admins count as admins");
        assert_eq!(list(&db, "100%", Filter::All, &[], 50, 0).await.unwrap().1, 1, "% is matched literally");
        assert_eq!(list(&db, "_", Filter::All, &[], 50, 0).await.unwrap().1, 1, "_ is matched literally");
        let (page, total) = list(&db, "", Filter::All, &[], 1, 1).await.unwrap();
        assert_eq!((page.len(), total), (1, 2));

        assert!(set_blocked(&db, b.id, false).await.unwrap());
        let r = row(&db, b.id).await.unwrap().unwrap();
        assert_eq!((r.blocked_at, r.sessions, r.papers), (None, 0, 0));
    }
}
