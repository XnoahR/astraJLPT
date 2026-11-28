//! Leaderboard and profile queries, shared by the web pages and the bot.
//!
//! Only `ranked` attempts (each user's first finished try on a unit) count.

use crate::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UnitRow {
    pub user_id: i64,
    pub username: String,
    pub avatar_url: Option<String>,
    pub score: i64,
    pub total: i64,
    pub duration_s: i64,
    pub finished_at: i64,
}

/// Best first tries on one unit: higher score first, then faster.
pub async fn unit_leaderboard(db: &Db, unit: &str, limit: i64) -> sqlx::Result<Vec<UnitRow>> {
    sqlx::query_as::<_, UnitRow>(
        "SELECT u.id AS user_id, u.username, u.avatar_url, a.score, a.total, a.duration_s, a.finished_at
         FROM attempts a JOIN users u ON u.id = a.user_id
         WHERE a.unit = ? AND a.ranked = 1
         ORDER BY a.score DESC, a.duration_s ASC, a.finished_at ASC
         LIMIT ?",
    )
    .bind(unit)
    .bind(limit)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct GlobalRow {
    pub user_id: i64,
    pub username: String,
    pub avatar_url: Option<String>,
    /// Sum of correct answers over ranked attempts.
    pub points: i64,
    pub questions: i64,
    pub units: i64,
}

impl GlobalRow {
    pub fn accuracy_pct(&self) -> f64 {
        if self.questions == 0 { 0.0 } else { self.points as f64 * 100.0 / self.questions as f64 }
    }
}

/// Points = correct answers across all ranked attempts, optionally for one level.
pub async fn global_leaderboard(db: &Db, level: Option<&str>, limit: i64) -> sqlx::Result<Vec<GlobalRow>> {
    sqlx::query_as::<_, GlobalRow>(
        "SELECT u.id AS user_id, u.username, u.avatar_url,
                SUM(a.score) AS points, SUM(a.total) AS questions, COUNT(*) AS units
         FROM attempts a JOIN users u ON u.id = a.user_id
         WHERE a.ranked = 1 AND (?1 IS NULL OR a.level = ?1)
         GROUP BY u.id
         ORDER BY points DESC, questions ASC, MIN(a.finished_at) ASC
         LIMIT ?2",
    )
    .bind(level)
    .bind(limit)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PartAccuracy {
    pub part: String,
    pub correct: i64,
    pub total: i64,
}

#[derive(Debug, Clone)]
pub struct Profile {
    pub points: i64,
    pub questions: i64,
    pub units: i64,
    /// 1-based position on the global board, if the user has ranked attempts.
    pub rank: Option<i64>,
    pub parts: Vec<PartAccuracy>,
}

pub async fn profile(db: &Db, user_id: i64) -> sqlx::Result<Profile> {
    let (points, questions, units): (i64, i64, i64) = sqlx::query_as(
        "SELECT COALESCE(SUM(score), 0), COALESCE(SUM(total), 0), COUNT(*)
         FROM attempts WHERE user_id = ? AND ranked = 1",
    )
    .bind(user_id)
    .fetch_one(db)
    .await?;

    let rank = if units > 0 {
        let ahead: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM (
                 SELECT user_id FROM attempts WHERE ranked = 1
                 GROUP BY user_id HAVING SUM(score) > ?
             )",
        )
        .bind(points)
        .fetch_one(db)
        .await?;
        Some(ahead + 1)
    } else {
        None
    };

    // Accuracy uses every finished attempt, not only ranked ones: it measures
    // learning progress rather than competition.
    let parts = sqlx::query_as::<_, PartAccuracy>(
        "SELECT ans.part, SUM(ans.correct) AS correct, COUNT(*) AS total
         FROM answers ans JOIN attempts a ON a.id = ans.attempt_id
         WHERE a.user_id = ?
         GROUP BY ans.part ORDER BY ans.part",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;

    Ok(Profile { points, questions, units, rank, parts })
}
