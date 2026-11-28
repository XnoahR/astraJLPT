use std::collections::HashMap;

use astra_core::grading::GradeResult;

use crate::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Attempt {
    pub id: i64,
    pub user_id: i64,
    pub unit: String,
    pub level: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
    pub duration_s: Option<i64>,
    pub score: Option<i64>,
    pub total: Option<i64>,
    pub ranked: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Finished {
    pub duration_s: i64,
    pub ranked: bool,
}

const COLUMNS: &str = "id, user_id, unit, level, started_at, finished_at, duration_s, score, total, ranked";

pub async fn start(db: &Db, user_id: i64, unit: &str, level: &str) -> sqlx::Result<Attempt> {
    sqlx::query_as::<_, Attempt>(&format!(
        "INSERT INTO attempts (user_id, unit, level, started_at) VALUES (?, ?, ?, ?) RETURNING {COLUMNS}"
    ))
    .bind(user_id)
    .bind(unit)
    .bind(level)
    .bind(astra_core::now())
    .fetch_one(db)
    .await
}

pub async fn get(db: &Db, id: i64) -> sqlx::Result<Option<Attempt>> {
    sqlx::query_as::<_, Attempt>(&format!("SELECT {COLUMNS} FROM attempts WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// Store the graded result. Returns `None` if the attempt was already finished.
///
/// The attempt becomes `ranked` only if the user has no earlier ranked attempt
/// on the same unit, so the leaderboard always reflects a first try.
pub async fn finish(db: &Db, attempt: &Attempt, grade: &GradeResult) -> sqlx::Result<Option<Finished>> {
    let now = astra_core::now();
    let duration_s = (now - attempt.started_at).max(0);
    let mut tx = db.begin().await?;

    let updated = sqlx::query(
        "UPDATE attempts SET
             finished_at = ?1, duration_s = ?2, score = ?3, total = ?4,
             ranked = NOT EXISTS (
                 SELECT 1 FROM attempts WHERE user_id = ?5 AND unit = ?6 AND ranked = 1
             )
         WHERE id = ?7 AND finished_at IS NULL",
    )
    .bind(now)
    .bind(duration_s)
    .bind(grade.score as i64)
    .bind(grade.total as i64)
    .bind(attempt.user_id)
    .bind(&attempt.unit)
    .bind(attempt.id)
    .execute(&mut *tx)
    .await?;
    if updated.rows_affected() == 0 {
        return Ok(None);
    }

    for item in &grade.items {
        sqlx::query(
            "INSERT INTO answers (attempt_id, question_id, part, choice, correct) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(attempt.id)
        .bind(&item.question_id)
        .bind(&item.part)
        .bind(item.choice.map(i64::from))
        .bind(item.correct)
        .execute(&mut *tx)
        .await?;
    }

    let ranked: bool = sqlx::query_scalar("SELECT ranked FROM attempts WHERE id = ?")
        .bind(attempt.id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Some(Finished { duration_s, ranked }))
}

/// The choice recorded for one question of a finished attempt.
/// Outer `None`: no such answer row. Inner `None`: left unanswered.
pub async fn answer_choice(db: &Db, attempt_id: i64, question_id: &str) -> sqlx::Result<Option<Option<u8>>> {
    let row: Option<Option<i64>> =
        sqlx::query_scalar("SELECT choice FROM answers WHERE attempt_id = ? AND question_id = ?")
            .bind(attempt_id)
            .bind(question_id)
            .fetch_optional(db)
            .await?;
    Ok(row.map(|c| c.and_then(|c| u8::try_from(c).ok())))
}

/// unit -> (score, total) for the user's ranked attempts.
pub async fn ranked_scores(db: &Db, user_id: i64) -> sqlx::Result<HashMap<String, (i64, i64)>> {
    let rows: Vec<(String, i64, i64)> =
        sqlx::query_as("SELECT unit, score, total FROM attempts WHERE user_id = ? AND ranked = 1")
            .bind(user_id)
            .fetch_all(db)
            .await?;
    Ok(rows.into_iter().map(|(u, s, t)| (u, (s, t))).collect())
}

pub async fn recent_finished(db: &Db, user_id: i64, limit: i64) -> sqlx::Result<Vec<Attempt>> {
    sqlx::query_as::<_, Attempt>(&format!(
        "SELECT {COLUMNS} FROM attempts
         WHERE user_id = ? AND finished_at IS NOT NULL
         ORDER BY finished_at DESC LIMIT ?"
    ))
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}
