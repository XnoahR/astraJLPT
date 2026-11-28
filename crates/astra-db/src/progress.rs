//! Reader progress per user and unit. The server keeps one current version and
//! archives every version that loses a conflict (see `docs/PRD/002-progres.md`).

use crate::Db;

/// Unix time in milliseconds.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Progress {
    pub unit: String,
    pub paper_json: Option<String>,
    pub timer_json: Option<String>,
    pub updated_at: i64,
    pub total: i64,
    pub answered: i64,
    pub correct: i64,
    pub first_total: i64,
    pub first_correct: i64,
    pub elapsed_ms: Option<i64>,
}

/// Summary numbers stored next to the record, for listing without re-parsing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Counts {
    pub total: i64,
    pub answered: i64,
    pub correct: i64,
    pub first_total: i64,
    pub first_correct: i64,
    pub elapsed_ms: Option<i64>,
}

/// The `answers` of a reader paper record: what a conflict is about. Scroll
/// position and timer fields change constantly and are ignored.
fn answers(paper_json: Option<&str>) -> serde_json::Map<String, serde_json::Value> {
    paper_json
        .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
        .and_then(|v| v.get("answers").and_then(|a| a.as_object()).cloned())
        .unwrap_or_default()
}

/// Every answer in `old` is also in `new` with the same choice, so replacing
/// `old` with `new` loses nothing worth keeping in history.
fn contained(old: Option<&str>, new: Option<&str>) -> bool {
    let (old, new) = (answers(old), answers(new));
    old.iter().all(|(id, a)| new.get(id).is_some_and(|b| b.get("selected") == a.get("selected")))
}

/// `new` no longer answers a question `old` answered (a changed choice is not a drop).
fn drops_answers(old: Option<&str>, new: Option<&str>) -> bool {
    let (old, new) = (answers(old), answers(new));
    old.iter().any(|(id, _)| new.get(id).is_none())
}

pub struct Snapshot<'a> {
    pub paper_json: Option<&'a str>,
    pub timer_json: Option<&'a str>,
}

const COLUMNS: &str =
    "unit, paper_json, timer_json, updated_at, total, answered, correct, first_total, first_correct, elapsed_ms";

pub async fn get(db: &Db, user_id: i64, unit: &str) -> sqlx::Result<Option<Progress>> {
    sqlx::query_as::<_, Progress>(&format!("SELECT {COLUMNS} FROM progress WHERE user_id = ? AND unit = ?"))
        .bind(user_id)
        .bind(unit)
        .fetch_optional(db)
        .await
}

pub async fn list(db: &Db, user_id: i64) -> sqlx::Result<Vec<Progress>> {
    sqlx::query_as::<_, Progress>(&format!(
        "SELECT {COLUMNS} FROM progress WHERE user_id = ? ORDER BY updated_at DESC"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// What the client says about the version it sends.
#[derive(Debug, Clone, Copy)]
pub struct Change {
    /// `updated_at` of the server version the client last saw (`None`: never synced).
    pub base: Option<i64>,
    /// Whether the client's answers differ from that version.
    pub answers_changed: bool,
    /// When the client last changed an answer (unix ms, client clock).
    pub changed_at: Option<i64>,
}

#[derive(Debug)]
pub enum SaveOutcome {
    Saved { updated_at: i64 },
    /// Another device saved a newer version that wins; nothing was written.
    ServerNewer(Progress),
}

/// Store a new current version, unless the server holds a newer one that wins.
///
/// When another device saved since `base` (the client's view is stale):
/// - if this client did not change answers, or changed them before the server
///   version was saved, the server version wins and is returned instead;
/// - otherwise this version wins and the server version is archived as a
///   conflict (when its answers differ; position/timer-only differences are not
///   worth a history entry).
pub async fn save(
    db: &Db,
    user_id: i64,
    unit: &str,
    snapshot: &Snapshot<'_>,
    counts: Counts,
    change: Change,
) -> sqlx::Result<SaveOutcome> {
    let mut tx = db.begin().await?;
    let existing = sqlx::query_as::<_, Progress>(&format!(
        "SELECT {COLUMNS} FROM progress WHERE user_id = ? AND unit = ?"
    ))
    .bind(user_id)
    .bind(unit)
    .fetch_optional(&mut *tx)
    .await?;

    let previous = existing.as_ref().map(|e| e.updated_at).unwrap_or(0);
    // Strictly increasing, so clients can compare timestamps safely.
    let now = now_ms().max(previous + 1);

    if let Some(e) = existing {
        let stale = change.base.is_none_or(|b| e.updated_at > b);
        if stale {
            let older = change.changed_at.is_none_or(|c| c < e.updated_at);
            if !change.answers_changed || older {
                return Ok(SaveOutcome::ServerNewer(e));
            }
            if !contained(e.paper_json.as_deref(), snapshot.paper_json) {
                archive_tx(&mut tx, user_id, unit, e.paper_json.as_deref(), e.timer_json.as_deref(), Some(e.updated_at), "conflict", now).await?;
            }
        } else if drops_answers(e.paper_json.as_deref(), snapshot.paper_json) {
            // Answers disappear (cleared on purpose, or a wiped browser saving an
            // empty record): keep the replaced version so it can be recovered.
            archive_tx(&mut tx, user_id, unit, e.paper_json.as_deref(), e.timer_json.as_deref(), Some(e.updated_at), "replaced", now).await?;
        }
    }

    sqlx::query(
        "INSERT INTO progress
             (user_id, unit, paper_json, timer_json, updated_at, total, answered, correct, first_total, first_correct, elapsed_ms)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (user_id, unit) DO UPDATE SET
             paper_json = excluded.paper_json, timer_json = excluded.timer_json, updated_at = excluded.updated_at,
             total = excluded.total, answered = excluded.answered, correct = excluded.correct,
             first_total = excluded.first_total, first_correct = excluded.first_correct, elapsed_ms = excluded.elapsed_ms",
    )
    .bind(user_id)
    .bind(unit)
    .bind(snapshot.paper_json)
    .bind(snapshot.timer_json)
    .bind(now)
    .bind(counts.total)
    .bind(counts.answered)
    .bind(counts.correct)
    .bind(counts.first_total)
    .bind(counts.first_correct)
    .bind(counts.elapsed_ms)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(SaveOutcome::Saved { updated_at: now })
}

/// Keep a version that the client decided to drop (it lost to a newer one).
pub async fn archive(db: &Db, user_id: i64, unit: &str, snapshot: &Snapshot<'_>, reason: &str) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    archive_tx(&mut tx, user_id, unit, snapshot.paper_json, snapshot.timer_json, None, reason, now_ms()).await?;
    tx.commit().await
}

#[allow(clippy::too_many_arguments)]
async fn archive_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    user_id: i64,
    unit: &str,
    paper_json: Option<&str>,
    timer_json: Option<&str>,
    updated_at: Option<i64>,
    reason: &str,
    archived_at: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO progress_history (user_id, unit, paper_json, timer_json, updated_at, archived_at, reason)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(unit)
    .bind(paper_json)
    .bind(timer_json)
    .bind(updated_at)
    .bind(archived_at)
    .bind(reason)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn history_count(db: &Db, user_id: i64, unit: &str) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM progress_history WHERE user_id = ? AND unit = ?")
        .bind(user_id)
        .bind(unit)
        .fetch_one(db)
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::users;

    fn snap(s: &str) -> Snapshot<'_> {
        Snapshot { paper_json: Some(s), timer_json: None }
    }

    #[tokio::test]
    async fn save_conflicts_and_history() {
        let db = crate::connect_memory().await.unwrap();
        let u = users::upsert(&db, "dev:a", "a", None).await.unwrap();
        let saved = |o: SaveOutcome| match o {
            SaveOutcome::Saved { updated_at } => updated_at,
            SaveOutcome::ServerNewer(_) => panic!("expected Saved"),
        };
        let change = |base, answers_changed, changed_at| Change { base, answers_changed, changed_at };

        let t1 = saved(save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":1}}}"), Counts::default(), change(None, true, Some(1))).await.unwrap());
        assert_eq!(history_count(&db, u.id, "N5_x").await.unwrap(), 0, "first save has nothing to archive");

        // Same device continues from t1: no conflict.
        let t2 = saved(save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":2}}}"), Counts::default(), change(Some(t1), true, Some(t1))).await.unwrap());
        assert!(t2 > t1);

        // A device still at t1 that only scrolled must not overwrite t2's answers.
        let out = save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":1}},\"position\":9}"), Counts::default(), change(Some(t1), false, Some(t1))).await.unwrap();
        assert!(matches!(out, SaveOutcome::ServerNewer(ref p) if p.updated_at == t2));

        // A device at t1 whose answer change is older than t2 loses too.
        let out = save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":7}}}"), Counts::default(), change(Some(t1), true, Some(t2 - 1))).await.unwrap();
        assert!(matches!(out, SaveOutcome::ServerNewer(_)));
        assert_eq!(history_count(&db, u.id, "N5_x").await.unwrap(), 0);

        // A newer answer change from a stale device wins; t2 is archived.
        saved(save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":3}}}"), Counts::default(), change(Some(t1), true, Some(t2 + 5))).await.unwrap());
        assert_eq!(history_count(&db, u.id, "N5_x").await.unwrap(), 1);
        assert_eq!(get(&db, u.id, "N5_x").await.unwrap().unwrap().paper_json.as_deref(), Some("{\"answers\":{\"q\":{\"selected\":3}}}"));

        // A stale device that only adds answers on top of the server version: nothing to archive.
        let t4 = get(&db, u.id, "N5_x").await.unwrap().unwrap().updated_at;
        saved(save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":1}}}"), Counts::default(), change(Some(t4), true, None)).await.unwrap());
        // (base is current here, so this is a plain save)
        saved(save(&db, u.id, "N5_x", &snap("{\"answers\":{\"q\":{\"selected\":1},\"r\":{\"selected\":2}}}"), Counts::default(), change(Some(t4), true, Some(i64::MAX))).await.unwrap());
        assert_eq!(history_count(&db, u.id, "N5_x").await.unwrap(), 1);

        archive(&db, u.id, "N5_x", &snap("{\"local\":true}"), "import").await.unwrap();
        assert_eq!(history_count(&db, u.id, "N5_x").await.unwrap(), 2);
        assert_eq!(list(&db, u.id).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn dropping_answers_keeps_the_old_version() {
        let db = crate::connect_memory().await.unwrap();
        let u = users::upsert(&db, "dev:b", "b", None).await.unwrap();
        let change = |base| Change { base, answers_changed: true, changed_at: None };
        let at = |o: SaveOutcome| match o {
            SaveOutcome::Saved { updated_at } => updated_at,
            SaveOutcome::ServerNewer(_) => panic!("expected Saved"),
        };
        let t1 = at(save(&db, u.id, "u", &snap("{\"answers\":{\"q\":{\"selected\":1},\"r\":{\"selected\":2}}}"), Counts::default(), change(None)).await.unwrap());
        // Changing a choice is not a drop: no history.
        let t2 = at(save(&db, u.id, "u", &snap("{\"answers\":{\"q\":{\"selected\":3},\"r\":{\"selected\":2}}}"), Counts::default(), change(Some(t1))).await.unwrap());
        assert_eq!(history_count(&db, u.id, "u").await.unwrap(), 0);
        // A wiped browser saving an empty record: the answers are archived first.
        at(save(&db, u.id, "u", &snap("{\"answers\":{},\"position\":120}"), Counts::default(), change(Some(t2))).await.unwrap());
        assert_eq!(history_count(&db, u.id, "u").await.unwrap(), 1);
    }
}
