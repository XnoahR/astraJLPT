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
