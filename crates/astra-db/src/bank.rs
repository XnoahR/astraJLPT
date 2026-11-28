//! Question bank for the JLPT mode. Filled by `astra-import`; read by the exam pages.

use crate::Db;

#[derive(Debug, Clone)]
pub struct NewPassage {
    pub id: String,
    pub level: String,
    pub section: String,
    pub number: Option<i64>,
    pub title: Option<String>,
    pub content_html: String,
    pub images: Vec<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct NewQuestion {
    pub id: String,
    pub level: String,
    pub section: String,
    pub kind: String,
    pub prompt_html: String,
    pub context_html: Option<String>,
    pub answer: i64,
    pub note: Option<String>,
    pub passage_id: Option<String>,
    pub group_key: Option<String>,
    pub audio: Option<String>,
    pub images: Vec<String>,
    pub transcript: Option<String>,
    pub issues: Vec<String>,
    /// `(value, label_html)`
    pub options: Vec<(i64, String)>,
}

fn json_list(items: &[String]) -> String {
    serde_json::to_string(items).expect("a list of strings serializes")
}

/// Replace everything imported from `source` in one transaction, so a re-run
/// of the importer never leaves a half-imported bank.
pub async fn replace_source(
    db: &Db,
    source: &str,
    passages: &[NewPassage],
    questions: &[NewQuestion],
) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM bank_options WHERE question_id IN (SELECT id FROM bank_questions WHERE source = ?)")
        .bind(source)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM bank_questions WHERE source = ?").bind(source).execute(&mut *tx).await?;
    sqlx::query("DELETE FROM bank_passages WHERE source = ?").bind(source).execute(&mut *tx).await?;

    for p in passages {
        sqlx::query(
            "INSERT INTO bank_passages (id, level, section, number, title, content_html, images, issues, source)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&p.id)
        .bind(&p.level)
        .bind(&p.section)
        .bind(p.number)
        .bind(&p.title)
        .bind(&p.content_html)
        .bind(json_list(&p.images))
        .bind(json_list(&p.issues))
        .bind(source)
        .execute(&mut *tx)
        .await?;
    }
    for q in questions {
        sqlx::query(
            "INSERT INTO bank_questions
                 (id, level, section, kind, prompt_html, context_html, answer, note, passage_id, group_key,
                  audio, images, transcript, issues, source)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&q.id)
        .bind(&q.level)
        .bind(&q.section)
        .bind(&q.kind)
        .bind(&q.prompt_html)
        .bind(&q.context_html)
        .bind(q.answer)
        .bind(&q.note)
        .bind(&q.passage_id)
        .bind(&q.group_key)
        .bind(&q.audio)
        .bind(json_list(&q.images))
        .bind(&q.transcript)
        .bind(json_list(&q.issues))
        .bind(source)
        .execute(&mut *tx)
        .await?;
        for (value, label) in &q.options {
            sqlx::query("INSERT INTO bank_options (question_id, value, label_html) VALUES (?, ?, ?)")
                .bind(&q.id)
                .bind(value)
                .bind(label)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct CountRow {
    pub level: String,
    pub section: String,
    pub kind: String,
    pub n: i64,
}

pub async fn counts(db: &Db) -> sqlx::Result<Vec<CountRow>> {
    sqlx::query_as::<_, CountRow>(
        "SELECT level, section, kind, COUNT(*) AS n FROM bank_questions GROUP BY level, section, kind ORDER BY level, section, kind",
    )
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn replace_is_idempotent() {
        let db = crate::connect_memory().await.unwrap();
        let p = NewPassage {
            id: "p1".into(),
            level: "N5".into(),
            section: "reading".into(),
            number: Some(1),
            title: None,
            content_html: "<p>x</p>".into(),
            images: vec![],
            issues: vec![],
        };
        let q = NewQuestion {
            id: "q1".into(),
            level: "N5".into(),
            section: "reading".into(),
            kind: "reading".into(),
            prompt_html: "?".into(),
            context_html: None,
            answer: 2,
            note: None,
            passage_id: Some("p1".into()),
            group_key: None,
            audio: None,
            images: vec!["images/a.png".into()],
            transcript: None,
            issues: vec!["x".into()],
            options: vec![(1, "a".into()), (2, "b".into())],
        };
        for _ in 0..2 {
            replace_source(&db, "test", &[p.clone()], &[q.clone()]).await.unwrap();
        }
        let c = counts(&db).await.unwrap();
        assert_eq!((c.len(), c[0].n), (1, 1));
        let opts: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM bank_options").fetch_one(&db).await.unwrap();
        assert_eq!(opts, 2);
    }
}

// ---------------------------------------------------------------- reading the bank

/// Problems that make a question unusable in an exam (see the import report).
pub const BLOCKING_ISSUES: [&str; 7] = [
    "no_marker",
    "missing_passage",
    "target_not_found",
    "missing_audio",
    "empty_prompt",
    "answer_not_in_options",
    "too_few_options",
];

fn blocking_json() -> String {
    serde_json::to_string(&BLOCKING_ISSUES).expect("strings serialize")
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Candidate {
    pub id: String,
    pub section: String,
    pub kind: String,
    pub passage_id: Option<String>,
    pub group_key: Option<String>,
}

/// Every usable question of a level: no blocking issue, and its passage (if any) has content.
pub async fn candidates(db: &Db, level: &str) -> sqlx::Result<Vec<Candidate>> {
    sqlx::query_as::<_, Candidate>(
        "SELECT q.id, q.section, q.kind, q.passage_id, q.group_key
         FROM bank_questions q LEFT JOIN bank_passages p ON p.id = q.passage_id
         WHERE q.level = ?1
           AND NOT EXISTS (SELECT 1 FROM json_each(q.issues) i WHERE i.value IN (SELECT value FROM json_each(?2)))
           AND (p.id IS NULL OR NOT EXISTS (SELECT 1 FROM json_each(p.issues) i WHERE i.value = 'empty_passage'))
         ORDER BY q.id",
    )
    .bind(level)
    .bind(blocking_json())
    .fetch_all(db)
    .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BankQuestion {
    pub id: String,
    pub level: String,
    pub section: String,
    pub kind: String,
    pub prompt_html: String,
    pub context_html: Option<String>,
    pub answer: i64,
    pub note: Option<String>,
    pub passage_id: Option<String>,
    pub group_key: Option<String>,
    pub audio: Option<String>,
    pub images: String,
    pub transcript: Option<String>,
}

impl BankQuestion {
    pub fn images(&self) -> Vec<String> {
        serde_json::from_str(&self.images).unwrap_or_default()
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BankOption {
    pub question_id: String,
    pub value: i64,
    pub label_html: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct BankPassage {
    pub id: String,
    pub number: Option<i64>,
    pub title: Option<String>,
    pub content_html: String,
    pub images: String,
}

impl BankPassage {
    pub fn images(&self) -> Vec<String> {
        serde_json::from_str(&self.images).unwrap_or_default()
    }
}

fn id_list(ids: &[String]) -> String {
    serde_json::to_string(ids).expect("strings serialize")
}

pub async fn questions(db: &Db, ids: &[String]) -> sqlx::Result<Vec<BankQuestion>> {
    sqlx::query_as::<_, BankQuestion>(
        "SELECT id, level, section, kind, prompt_html, context_html, answer, note, passage_id, group_key,
                audio, images, transcript
         FROM bank_questions WHERE id IN (SELECT value FROM json_each(?))",
    )
    .bind(id_list(ids))
    .fetch_all(db)
    .await
}

pub async fn options(db: &Db, question_ids: &[String]) -> sqlx::Result<Vec<BankOption>> {
    sqlx::query_as::<_, BankOption>(
        "SELECT question_id, value, label_html FROM bank_options
         WHERE question_id IN (SELECT value FROM json_each(?)) ORDER BY question_id, value",
    )
    .bind(id_list(question_ids))
    .fetch_all(db)
    .await
}

pub async fn passages(db: &Db, ids: &[String]) -> sqlx::Result<Vec<BankPassage>> {
    sqlx::query_as::<_, BankPassage>(
        "SELECT id, number, title, content_html, images FROM bank_passages WHERE id IN (SELECT value FROM json_each(?))",
    )
    .bind(id_list(ids))
    .fetch_all(db)
    .await
}

#[cfg(test)]
mod read_tests {
    use super::*;

    fn q(id: &str, kind: &str, issues: Vec<String>) -> NewQuestion {
        NewQuestion {
            id: id.into(),
            level: "N5".into(),
            section: "grammar".into(),
            kind: kind.into(),
            prompt_html: "p".into(),
            context_html: None,
            answer: 1,
            note: None,
            passage_id: None,
            group_key: None,
            audio: None,
            images: vec![],
            transcript: None,
            issues,
            options: vec![(1, "a".into()), (2, "b".into())],
        }
    }

    #[tokio::test]
    async fn candidates_skip_blocking_issues() {
        let db = crate::connect_memory().await.unwrap();
        let qs = vec![
            q("ok", "blank", vec![]),
            q("fixed", "blank", vec!["control_chars".into()]),
            q("bad", "other", vec!["no_marker".into()]),
        ];
        replace_source(&db, "t", &[], &qs).await.unwrap();
        let ids: Vec<_> = candidates(&db, "N5").await.unwrap().into_iter().map(|c| c.id).collect();
        assert_eq!(ids, ["fixed", "ok"]);
        assert_eq!(questions(&db, &ids).await.unwrap().len(), 2);
        assert_eq!(options(&db, &ids).await.unwrap().len(), 4);
    }
}
