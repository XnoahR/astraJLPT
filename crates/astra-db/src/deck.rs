//! Study cards (Philia Space decks) and each user's answers to them.

use crate::Db;

#[derive(Debug, Clone)]
pub struct NewNote {
    pub id: String,
    pub deck: String,
    pub level: String,
    pub lesson_key: String,
    pub lesson_label: String,
    pub lesson_sub: Option<String>,
    pub lesson_order: i64,
    pub position: i64,
    pub head: String,
    /// `astra_core::deck::Card` as JSON.
    pub card: String,
}

/// Replace every note of `deck` that came from `source`, in one transaction.
pub async fn replace_source(db: &Db, source: &str, notes: &[NewNote]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM deck_notes WHERE source = ?").bind(source).execute(&mut *tx).await?;
    for n in notes {
        sqlx::query(
            "INSERT OR REPLACE INTO deck_notes
                 (id, deck, level, lesson_key, lesson_label, lesson_sub, lesson_order, position, head, card, source)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&n.id)
        .bind(&n.deck)
        .bind(&n.level)
        .bind(&n.lesson_key)
        .bind(&n.lesson_label)
        .bind(&n.lesson_sub)
        .bind(n.lesson_order)
        .bind(n.position)
        .bind(&n.head)
        .bind(&n.card)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Lesson {
    pub level: String,
    pub lesson_key: String,
    pub lesson_label: String,
    pub lesson_sub: Option<String>,
    pub lesson_order: i64,
    pub notes: i64,
    /// Cards whose last answer (by this user) was right.
    pub known: i64,
    /// Cards answered wrong last time.
    pub weak: i64,
}

/// Lessons of a deck, with the user's progress (`user` 0 = nobody).
pub async fn lessons(db: &Db, deck: &str, user: i64) -> sqlx::Result<Vec<Lesson>> {
    sqlx::query_as::<_, Lesson>(
        "SELECT n.level, n.lesson_key, MIN(n.lesson_label) AS lesson_label, MIN(n.lesson_sub) AS lesson_sub,
                MIN(n.lesson_order) AS lesson_order, COUNT(*) AS notes,
                COALESCE(SUM(p.last_ok = 1), 0) AS known, COALESCE(SUM(p.last_ok = 0), 0) AS weak
         FROM deck_notes n LEFT JOIN deck_progress p ON p.note_id = n.id AND p.user_id = ?2
         WHERE n.deck = ?1
         GROUP BY n.level, n.lesson_key
         ORDER BY n.level DESC, lesson_order",
    )
    .bind(deck)
    .bind(user)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Note {
    pub id: String,
    pub level: String,
    pub lesson_key: String,
    pub lesson_label: String,
    pub lesson_sub: Option<String>,
    pub head: String,
    pub card: String,
    /// The user's last answer: 1 right, 0 wrong, NULL never answered.
    pub last_ok: Option<i64>,
}

const NOTE_COLUMNS: &str = "n.id, n.level, n.lesson_key, n.lesson_label, n.lesson_sub, n.head, n.card, p.last_ok";

/// Cards of one lesson, in study order.
pub async fn lesson_notes(db: &Db, deck: &str, level: &str, lesson: &str, user: i64) -> sqlx::Result<Vec<Note>> {
    sqlx::query_as::<_, Note>(&format!(
        "SELECT {NOTE_COLUMNS} FROM deck_notes n LEFT JOIN deck_progress p ON p.note_id = n.id AND p.user_id = ?4
         WHERE n.deck = ?1 AND n.level = ?2 AND n.lesson_key = ?3 ORDER BY n.position"
    ))
    .bind(deck)
    .bind(level)
    .bind(lesson)
    .bind(user)
    .fetch_all(db)
    .await
}

/// Every card of a level (distractors for the quiz).
pub async fn level_notes(db: &Db, deck: &str, level: &str) -> sqlx::Result<Vec<Note>> {
    sqlx::query_as::<_, Note>(&format!(
        "SELECT {NOTE_COLUMNS} FROM deck_notes n LEFT JOIN deck_progress p ON 0
         WHERE n.deck = ?1 AND n.level = ?2"
    ))
    .bind(deck)
    .bind(level)
    .fetch_all(db)
    .await
}

pub async fn exists(db: &Db, note: &str) -> sqlx::Result<bool> {
    Ok(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM deck_notes WHERE id = ?").bind(note).fetch_one(db).await? > 0)
}

/// Records one quiz answer.
pub async fn record(db: &Db, user: i64, note: &str, ok: bool, now_ms: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO deck_progress (user_id, note_id, correct, wrong, last_ok, updated_at) VALUES (?1, ?2, ?3, ?4, ?3, ?5)
         ON CONFLICT (user_id, note_id) DO UPDATE SET
             correct = correct + excluded.correct, wrong = wrong + excluded.wrong,
             last_ok = excluded.last_ok, updated_at = excluded.updated_at",
    )
    .bind(user)
    .bind(note)
    .bind(i64::from(ok))
    .bind(i64::from(!ok))
    .bind(now_ms)
    .execute(db)
    .await?;
    Ok(())
}

/// Where a card belongs (for the activity log).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Place {
    pub deck: String,
    pub level: String,
    pub lesson_key: String,
    pub lesson_label: String,
}

pub async fn place(db: &Db, note: &str) -> sqlx::Result<Option<Place>> {
    sqlx::query_as::<_, Place>("SELECT deck, level, lesson_key, lesson_label FROM deck_notes WHERE id = ?")
        .bind(note)
        .fetch_optional(db)
        .await
}

/// A card a user has answered, with their tally.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct UserCard {
    pub deck: String,
    pub level: String,
    pub lesson_label: String,
    pub head: String,
    pub correct: i64,
    pub wrong: i64,
    pub last_ok: Option<i64>,
    /// unix ms
    pub updated_at: i64,
}

/// Every card the user answered, most recent first (superadmin console).
pub async fn user_cards(db: &Db, user: i64, deck: Option<&str>) -> sqlx::Result<Vec<UserCard>> {
    sqlx::query_as::<_, UserCard>(
        "SELECT n.deck, n.level, n.lesson_label, n.head, p.correct, p.wrong, p.last_ok, p.updated_at
         FROM deck_progress p JOIN deck_notes n ON n.id = p.note_id
         WHERE p.user_id = ?1 AND (?2 IS NULL OR n.deck = ?2)
         ORDER BY p.updated_at DESC",
    )
    .bind(user)
    .bind(deck)
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DeckSummary {
    pub deck: String,
    pub notes: i64,
    pub known: i64,
    pub weak: i64,
}

/// Per deck: cards, known and weak for a user (progress page and hub).
pub async fn summary(db: &Db, user: i64) -> sqlx::Result<Vec<DeckSummary>> {
    sqlx::query_as::<_, DeckSummary>(
        "SELECT n.deck, COUNT(*) AS notes, COALESCE(SUM(p.last_ok = 1), 0) AS known, COALESCE(SUM(p.last_ok = 0), 0) AS weak
         FROM deck_notes n LEFT JOIN deck_progress p ON p.note_id = n.id AND p.user_id = ?
         GROUP BY n.deck",
    )
    .bind(user)
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, lesson: &str, pos: i64) -> NewNote {
        NewNote {
            id: id.into(),
            deck: "kotoba".into(),
            level: "N5".into(),
            lesson_key: lesson.into(),
            lesson_label: lesson.into(),
            lesson_sub: None,
            lesson_order: if lesson == "ka-1" { 1 } else { 2 },
            position: pos,
            head: id.into(),
            card: "{}".into(),
        }
    }

    #[tokio::test]
    async fn lessons_and_progress() {
        let db = crate::connect_memory().await.unwrap();
        let user = crate::users::upsert(&db, "d1", "t", None).await.unwrap().id;
        let notes = [note("a", "ka-1", 2), note("b", "ka-1", 1), note("c", "ka-2", 1)];
        for _ in 0..2 {
            replace_source(&db, "x.apkg", &notes).await.unwrap();
        }
        record(&db, user, "a", true, 1).await.unwrap();
        record(&db, user, "b", false, 2).await.unwrap();
        record(&db, user, "b", true, 3).await.unwrap();
        record(&db, user, "c", false, 4).await.unwrap();
        let l = lessons(&db, "kotoba", user).await.unwrap();
        assert_eq!(l.iter().map(|l| (l.lesson_key.as_str(), l.notes, l.known, l.weak)).collect::<Vec<_>>(), [("ka-1", 2, 2, 0), ("ka-2", 1, 0, 1)]);
        let n = lesson_notes(&db, "kotoba", "N5", "ka-1", user).await.unwrap();
        assert_eq!(n.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        assert_eq!(level_notes(&db, "kotoba", "N5").await.unwrap().len(), 3);
        let s = summary(&db, user).await.unwrap();
        assert_eq!((s[0].notes, s[0].known, s[0].weak), (3, 2, 1));
    }
}
