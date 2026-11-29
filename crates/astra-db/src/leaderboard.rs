//! Leaderboards (PRD 012). Hidden and blocked users are left out.
//! Every board returns all ranked users (the community is small); the page
//! shows the top and the viewer's own place.

use crate::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Entry {
    pub user_id: i64,
    pub username: String,
    pub avatar_url: Option<String>,
    /// The ranked value: correct answers (exam), answers (week), cards (known).
    pub value: i64,
    /// Exam: questions in the exam; week: paper answers.
    pub extra1: i64,
    /// Exam: time used (ms); week: exam answers.
    pub extra2: i64,
    /// Exam: when it was finished (unix ms); week: practice answers.
    pub extra3: i64,
}

const VISIBLE: &str = "u.blocked_at IS NULL AND u.leaderboard_hidden = 0";

/// Best JLPT-type exam per user at `level`: by score, then shorter time, then earlier.
pub async fn exams(db: &Db, level: &str) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as::<_, Entry>(&format!(
        "WITH ranked AS (
             SELECT e.user_id, e.correct, e.total, e.finished_at - e.started_at AS used, e.finished_at,
                    ROW_NUMBER() OVER (PARTITION BY e.user_id
                        ORDER BY CAST(e.correct AS REAL) / e.total DESC, e.finished_at - e.started_at ASC, e.finished_at ASC) AS n
             FROM exam_sessions e
             WHERE e.status = 'completed' AND e.template = 'jlpt' AND e.level = ? AND e.total > 0 AND e.finished_at IS NOT NULL)
         SELECT r.user_id, u.username, u.avatar_url, r.correct AS value, r.total AS extra1, r.used AS extra2, r.finished_at AS extra3
         FROM ranked r JOIN users u ON u.id = r.user_id
         WHERE r.n = 1 AND {VISIBLE}
         ORDER BY CAST(r.correct AS REAL) / r.total DESC, r.used ASC, r.finished_at ASC"
    ))
    .bind(level)
    .fetch_all(db)
    .await
}

/// Questions answered since `from_day` (WIB `YYYY-MM-DD`), with the split per source.
pub async fn week(db: &Db, from_day: &str) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as::<_, Entry>(&format!(
        "SELECT c.user_id, u.username, u.avatar_url, SUM(c.n) AS value,
                COALESCE(SUM(CASE WHEN c.source = 'paper' THEN c.n END), 0) AS extra1,
                COALESCE(SUM(CASE WHEN c.source = 'exam' THEN c.n END), 0) AS extra2,
                COALESCE(SUM(CASE WHEN c.source = 'latihan' THEN c.n END), 0) AS extra3
         FROM answer_counts c JOIN users u ON u.id = c.user_id
         WHERE c.day >= ? AND {VISIBLE}
         GROUP BY c.user_id
         ORDER BY value DESC, MIN(u.id) ASC"
    ))
    .bind(from_day)
    .fetch_all(db)
    .await
}

/// Practice cards whose last answer was right (cards still in the decks).
pub async fn known_cards(db: &Db) -> sqlx::Result<Vec<Entry>> {
    sqlx::query_as::<_, Entry>(&format!(
        "SELECT p.user_id, u.username, u.avatar_url, SUM(p.last_ok = 1) AS value,
                COALESCE(SUM(n.deck = 'kotoba' AND p.last_ok = 1), 0) AS extra1,
                COALESCE(SUM(n.deck = 'bunpou' AND p.last_ok = 1), 0) AS extra2,
                0 AS extra3
         FROM deck_progress p JOIN deck_notes n ON n.id = p.note_id JOIN users u ON u.id = p.user_id
         WHERE {VISIBLE}
         GROUP BY p.user_id
         HAVING value > 0
         ORDER BY value DESC, MAX(p.updated_at) ASC"
    ))
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn boards_rank_and_hide() {
        let db = crate::connect_memory().await.unwrap();
        let a = crate::users::upsert(&db, "1", "ana", None).await.unwrap();
        let b = crate::users::upsert(&db, "2", "budi", None).await.unwrap();
        let c = crate::users::upsert(&db, "3", "cici", None).await.unwrap();
        let exam = |user: i64, template: &'static str, correct: i64, total: i64, used: i64| {
            let db = db.clone();
            async move {
                sqlx::query("INSERT INTO exam_sessions (user_id, level, template, question_ids, started_at, status, finished_at, correct, total) VALUES (?, 'N4', ?, '[]', 1000, 'completed', ?, ?, ?)")
                    .bind(user).bind(template).bind(1000 + used).bind(correct).bind(total).execute(&db).await.unwrap();
            }
        };
        exam(a.id, "jlpt", 60, 75, 5000).await;
        exam(a.id, "jlpt", 70, 75, 9000).await; // ana's best
        exam(b.id, "jlpt", 70, 75, 4000).await; // same score, faster: first
        exam(c.id, "quick", 30, 30, 100).await; // quick exams do not count
        let board = exams(&db, "N4").await.unwrap();
        assert_eq!(board.iter().map(|e| (e.username.as_str(), e.value)).collect::<Vec<_>>(), [("budi", 70), ("ana", 70)]);
        assert!(exams(&db, "N3").await.unwrap().is_empty());

        crate::activity::count_answers(&db, a.id, "paper", 5, 1_795_921_169).await.unwrap();
        crate::activity::count_answers(&db, a.id, "latihan", 2, 1_795_921_169).await.unwrap();
        crate::activity::count_answers(&db, c.id, "exam", 9, 1_795_921_169).await.unwrap();
        crate::activity::count_answers(&db, b.id, "exam", 50, 1_795_000_000).await.unwrap(); // an older week
        let w = week(&db, "2026-11-23").await.unwrap();
        assert_eq!(w.iter().map(|e| (e.username.as_str(), e.value)).collect::<Vec<_>>(), [("cici", 9), ("ana", 7)]);
        assert_eq!((w[1].extra1, w[1].extra2, w[1].extra3), (5, 0, 2));

        crate::users::set_leaderboard_hidden(&db, b.id, true).await.unwrap();
        assert_eq!(exams(&db, "N4").await.unwrap().len(), 1, "hidden users are left out");
        crate::users::set_blocked(&db, a.id, true).await.unwrap();
        assert!(exams(&db, "N4").await.unwrap().is_empty(), "blocked users too");
        assert!(known_cards(&db).await.unwrap().is_empty());
    }
}
