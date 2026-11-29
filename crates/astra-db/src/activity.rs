//! Activity log and daily answer counts (PRD 011, PRD 012).
//!
//! `log` merges a repeat of the same kind and ref within [`MERGE_SECONDS`]
//! into the previous row, so the log reads "studied Kotoba N5 · 第3課 (4×)"
//! instead of four lines. Rows older than [`KEEP_DAYS`] are dropped now and then.

use crate::Db;

pub const MERGE_SECONDS: i64 = 30 * 60;
pub const KEEP_DAYS: i64 = 180;

/// One thing to record.
#[derive(Debug, Clone, Default)]
pub struct Event<'a> {
    pub kind: &'a str,
    pub reference: &'a str,
    pub label: Option<&'a str>,
    /// Replaces the stored detail when given (latest state wins).
    pub detail: Option<serde_json::Value>,
    pub right: i64,
    pub wrong: i64,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Activity {
    pub kind: String,
    #[sqlx(rename = "ref")]
    pub reference: String,
    pub label: Option<String>,
    pub detail: Option<String>,
    pub times: i64,
    pub right: i64,
    pub wrong: i64,
    pub started_at: i64,
    pub at: i64,
}

pub async fn log(db: &Db, user_id: i64, e: &Event<'_>, now: i64) -> sqlx::Result<()> {
    let detail = e.detail.as_ref().map(serde_json::Value::to_string);
    let merged = sqlx::query(
        "UPDATE activity SET at = ?1, times = times + 1, right = right + ?2, wrong = wrong + ?3,
                label = COALESCE(?4, label), detail = COALESCE(?5, detail)
         WHERE id = (SELECT id FROM activity WHERE user_id = ?6 AND kind = ?7 AND ref = ?8 AND at > ?9 ORDER BY at DESC LIMIT 1)",
    )
    .bind(now)
    .bind(e.right)
    .bind(e.wrong)
    .bind(e.label)
    .bind(&detail)
    .bind(user_id)
    .bind(e.kind)
    .bind(e.reference)
    .bind(now - MERGE_SECONDS)
    .execute(db)
    .await?;
    if merged.rows_affected() == 0 {
        sqlx::query(
            "INSERT INTO activity (user_id, kind, ref, label, detail, right, wrong, started_at, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(e.kind)
        .bind(e.reference)
        .bind(e.label)
        .bind(&detail)
        .bind(e.right)
        .bind(e.wrong)
        .bind(now)
        .bind(now)
        .execute(db)
        .await?;
        if rand::random::<u8>() == 0 {
            sqlx::query("DELETE FROM activity WHERE at < ?").bind(now - KEEP_DAYS * 86_400).execute(db).await?;
        }
    }
    Ok(())
}

/// The user's latest activity, newest first.
pub async fn recent(db: &Db, user_id: i64, limit: i64) -> sqlx::Result<Vec<Activity>> {
    sqlx::query_as::<_, Activity>(
        "SELECT kind, ref, label, detail, times, right, wrong, started_at, at FROM activity WHERE user_id = ? ORDER BY at DESC, id DESC LIMIT ?",
    )
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Add `n` answered questions from `source` (`paper`, `exam`, `latihan`) to today (WIB).
pub async fn count_answers(db: &Db, user_id: i64, source: &str, n: i64, now: i64) -> sqlx::Result<()> {
    if n <= 0 {
        return Ok(());
    }
    sqlx::query(
        "INSERT INTO answer_counts (user_id, day, source, n) VALUES (?, ?, ?, ?)
         ON CONFLICT (user_id, day, source) DO UPDATE SET n = n + excluded.n",
    )
    .bind(user_id)
    .bind(astra_core::time::wib_day(now))
    .bind(source)
    .bind(n)
    .execute(db)
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn merges_repeats_and_counts_days() {
        let db = crate::connect_memory().await.unwrap();
        let u = crate::users::upsert(&db, "1", "a", None).await.unwrap();
        let quiz = |right, wrong| Event { kind: "quiz", reference: "kotoba/N5/ka1", label: Some("第1課"), right, wrong, ..Event::default() };
        log(&db, u.id, &quiz(1, 0), 1000).await.unwrap();
        log(&db, u.id, &quiz(0, 1), 1000 + 60).await.unwrap();
        log(&db, u.id, &Event { kind: "study", reference: "kotoba/N5/ka1", ..Event::default() }, 1100).await.unwrap();
        // Past the merge window: a new row.
        log(&db, u.id, &quiz(1, 0), 1060 + MERGE_SECONDS + 1).await.unwrap();
        let rows = recent(&db, u.id, 10).await.unwrap();
        assert_eq!(rows.len(), 3);
        let first_quiz = rows.iter().find(|r| r.kind == "quiz" && r.started_at == 1000).unwrap();
        assert_eq!((first_quiz.times, first_quiz.right, first_quiz.wrong, first_quiz.at), (2, 1, 1, 1060));
        assert_eq!(rows[0].kind, "quiz", "newest first");

        // 2026-11-29 09:59 WIB (Sunday) and 2026-11-30 00:30 WIB (Monday).
        count_answers(&db, u.id, "paper", 3, 1_795_921_169).await.unwrap();
        count_answers(&db, u.id, "paper", 2, 1_795_921_169).await.unwrap();
        count_answers(&db, u.id, "exam", 0, 1_795_921_169).await.unwrap();
        count_answers(&db, u.id, "latihan", 4, 1_795_973_400).await.unwrap();
        let days: Vec<(String, String, i64)> = sqlx::query_as("SELECT day, source, n FROM answer_counts ORDER BY day").fetch_all(&db).await.unwrap();
        assert_eq!(days, [("2026-11-29".into(), "paper".into(), 5), ("2026-11-30".into(), "latihan".into(), 4)]);
    }
}
