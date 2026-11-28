//! JLPT mode exam sessions. Question choice and scoring live in
//! `astra_core::exam`; this module only stores sessions.

use std::collections::BTreeMap;

use crate::progress::now_ms;
use crate::Db;

/// Answers may still arrive this long after the deadline (network latency).
pub const GRACE_MS: i64 = 15_000;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ExamSession {
    pub id: i64,
    pub user_id: i64,
    pub level: String,
    pub template: String,
    pub question_ids: String,
    pub answers: String,
    pub started_at: i64,
    pub duration_s: Option<i64>,
    pub status: String,
    pub finished_at: Option<i64>,
    pub correct: Option<i64>,
    pub total: Option<i64>,
    pub sections: Option<String>,
    /// `paper` or `focus` (see [`VIEWS`]).
    pub view: String,
}

impl ExamSession {
    pub fn question_ids(&self) -> Vec<String> {
        serde_json::from_str(&self.question_ids).unwrap_or_default()
    }

    pub fn answers(&self) -> BTreeMap<String, i64> {
        serde_json::from_str(&self.answers).unwrap_or_default()
    }

    /// Unix ms after which answers are no longer accepted (`None`: no limit).
    pub fn deadline(&self) -> Option<i64> {
        self.duration_s.map(|d| self.started_at + d * 1000)
    }

    pub fn is_active(&self) -> bool {
        self.status == "active"
    }

    pub fn time_is_up(&self, now: i64) -> bool {
        self.deadline().is_some_and(|d| now > d + GRACE_MS)
    }
}

const COLUMNS: &str =
    "id, user_id, level, template, question_ids, answers, started_at, duration_s, status, finished_at, correct, total, sections, view";

/// Exam layouts: the whole paper, or one question per screen.
pub const VIEWS: [&str; 2] = ["paper", "focus"];

pub async fn create(
    db: &Db,
    user_id: i64,
    level: &str,
    template: &str,
    question_ids: &[String],
    duration_s: Option<i64>,
    view: &str,
) -> sqlx::Result<ExamSession> {
    sqlx::query_as::<_, ExamSession>(&format!(
        "INSERT INTO exam_sessions (user_id, level, template, question_ids, started_at, duration_s, view)
         VALUES (?, ?, ?, ?, ?, ?, ?) RETURNING {COLUMNS}"
    ))
    .bind(user_id)
    .bind(level)
    .bind(template)
    .bind(serde_json::to_string(question_ids).expect("strings serialize"))
    .bind(now_ms())
    .bind(duration_s)
    .bind(view)
    .fetch_one(db)
    .await
}

pub async fn get(db: &Db, id: i64) -> sqlx::Result<Option<ExamSession>> {
    sqlx::query_as::<_, ExamSession>(&format!("SELECT {COLUMNS} FROM exam_sessions WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn active_for(db: &Db, user_id: i64) -> sqlx::Result<Option<ExamSession>> {
    sqlx::query_as::<_, ExamSession>(&format!(
        "SELECT {COLUMNS} FROM exam_sessions WHERE user_id = ? AND status = 'active' ORDER BY started_at DESC LIMIT 1"
    ))
    .bind(user_id)
    .fetch_optional(db)
    .await
}

pub async fn recent_finished(db: &Db, user_id: i64, limit: i64) -> sqlx::Result<Vec<ExamSession>> {
    sqlx::query_as::<_, ExamSession>(&format!(
        "SELECT {COLUMNS} FROM exam_sessions WHERE user_id = ? AND status = 'completed'
         ORDER BY finished_at DESC LIMIT ?"
    ))
    .bind(user_id)
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Record one answer (`None` clears it). Returns false when the session is no
/// longer active or its time is up.
pub async fn save_answer(db: &Db, session: &ExamSession, question_id: &str, choice: Option<i64>) -> sqlx::Result<bool> {
    if !session.is_active() || session.time_is_up(now_ms()) {
        return Ok(false);
    }
    let path = format!("$.\"{}\"", question_id.replace('"', ""));
    let sql = match choice {
        Some(_) => "UPDATE exam_sessions SET answers = json_set(answers, ?, ?) WHERE id = ? AND status = 'active'",
        None => "UPDATE exam_sessions SET answers = json_remove(answers, ?) WHERE id = ? AND status = 'active'",
    };
    let mut q = sqlx::query(sql).bind(path);
    if let Some(c) = choice {
        q = q.bind(c);
    }
    let done = q.bind(session.id).execute(db).await?;
    Ok(done.rows_affected() == 1)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SectionScore {
    pub section: String,
    pub correct: i64,
    pub total: i64,
}

/// Close the session with its score. Returns false if it was already closed.
pub async fn finish(db: &Db, id: i64, sections: &[SectionScore]) -> sqlx::Result<bool> {
    let correct: i64 = sections.iter().map(|s| s.correct).sum();
    let total: i64 = sections.iter().map(|s| s.total).sum();
    let done = sqlx::query(
        "UPDATE exam_sessions SET status = 'completed', finished_at = ?, correct = ?, total = ?, sections = ?
         WHERE id = ? AND status = 'active'",
    )
    .bind(now_ms())
    .bind(correct)
    .bind(total)
    .bind(serde_json::to_string(sections).expect("sections serialize"))
    .bind(id)
    .execute(db)
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Switch the layout of an unfinished exam.
pub async fn set_view(db: &Db, id: i64, view: &str) -> sqlx::Result<bool> {
    let done = sqlx::query("UPDATE exam_sessions SET view = ? WHERE id = ? AND status = 'active'")
        .bind(view)
        .bind(id)
        .execute(db)
        .await?;
    Ok(done.rows_affected() == 1)
}

/// The layout of the user's latest exam, as the default for the next one.
pub async fn last_view(db: &Db, user_id: i64) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT view FROM exam_sessions WHERE user_id = ? ORDER BY started_at DESC, id DESC LIMIT 1")
        .bind(user_id)
        .fetch_optional(db)
        .await
}

pub async fn abandon(db: &Db, id: i64) -> sqlx::Result<()> {
    sqlx::query("UPDATE exam_sessions SET status = 'abandoned', finished_at = ? WHERE id = ? AND status = 'active'")
        .bind(now_ms())
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users;

    #[tokio::test]
    async fn answers_and_finish() {
        let db = crate::connect_memory().await.unwrap();
        let u = users::upsert(&db, "dev:a", "a", None).await.unwrap();
        let s = create(&db, u.id, "N5", "quick", &["q1".into(), "q2".into()], Some(600), "focus").await.unwrap();
        assert_eq!(s.view, "focus");
        assert_eq!(last_view(&db, u.id).await.unwrap().as_deref(), Some("focus"));
        assert!(set_view(&db, s.id, "paper").await.unwrap());
        assert!(save_answer(&db, &s, "q1", Some(3)).await.unwrap());
        assert!(save_answer(&db, &s, "q2", Some(1)).await.unwrap());
        assert!(save_answer(&db, &s, "q2", None).await.unwrap());
        let s = get(&db, s.id).await.unwrap().unwrap();
        assert_eq!(s.answers(), BTreeMap::from([("q1".to_owned(), 3)]));
        assert_eq!(active_for(&db, u.id).await.unwrap().unwrap().id, s.id);

        let sections = vec![SectionScore { section: "grammar".into(), correct: 1, total: 2 }];
        assert!(finish(&db, s.id, &sections).await.unwrap());
        assert!(!finish(&db, s.id, &sections).await.unwrap(), "finishing twice does nothing");
        let s = get(&db, s.id).await.unwrap().unwrap();
        assert_eq!((s.status.as_str(), s.correct, s.total), ("completed", Some(1), Some(2)));
        assert!(!save_answer(&db, &s, "q1", Some(1)).await.unwrap(), "closed sessions take no answers");
        assert!(active_for(&db, u.id).await.unwrap().is_none());
        assert_eq!(recent_finished(&db, u.id, 5).await.unwrap().len(), 1);
    }

    #[test]
    fn deadline() {
        let s = ExamSession {
            id: 1,
            user_id: 1,
            level: "N5".into(),
            template: "quick".into(),
            question_ids: "[]".into(),
            answers: "{}".into(),
            started_at: 1_000,
            duration_s: Some(60),
            status: "active".into(),
            finished_at: None,
            correct: None,
            total: None,
            sections: None,
            view: "paper".into(),
        };
        assert!(!s.time_is_up(61_000 + GRACE_MS));
        assert!(s.time_is_up(61_001 + GRACE_MS));
        assert!(!ExamSession { duration_s: None, ..s }.time_is_up(i64::MAX - GRACE_MS));
    }
}
