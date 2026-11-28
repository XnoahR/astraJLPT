//! Stored LLM explanations. They double as a cache (a first explanation for the
//! same question, choice, provider and model is reused across users) and as the
//! per-user daily quota counter.

use crate::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Explanation {
    pub id: i64,
    pub user_id: i64,
    pub parent_id: Option<i64>,
    pub unit: String,
    pub question_id: String,
    pub choice: Option<i64>,
    pub provider: String,
    pub model: String,
    pub followup: Option<String>,
    pub response: String,
    pub created_at: i64,
}

const COLUMNS: &str =
    "id, user_id, parent_id, unit, question_id, choice, provider, model, followup, response, created_at";

pub struct NewExplanation<'a> {
    pub user_id: i64,
    pub parent_id: Option<i64>,
    pub unit: &'a str,
    pub question_id: &'a str,
    pub choice: Option<u8>,
    pub provider: &'a str,
    pub model: &'a str,
    pub followup: Option<&'a str>,
    pub response: &'a str,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
}

pub async fn insert(db: &Db, e: NewExplanation<'_>) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "INSERT INTO llm_explanations
             (user_id, parent_id, unit, question_id, choice, provider, model, followup, response,
              input_tokens, output_tokens, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING id",
    )
    .bind(e.user_id)
    .bind(e.parent_id)
    .bind(e.unit)
    .bind(e.question_id)
    .bind(e.choice.map(i64::from))
    .bind(e.provider)
    .bind(e.model)
    .bind(e.followup)
    .bind(e.response)
    .bind(e.input_tokens)
    .bind(e.output_tokens)
    .bind(astra_core::now())
    .fetch_one(db)
    .await
}

/// A first explanation for this exact question + choice + provider + model.
pub async fn find_cached(
    db: &Db,
    unit: &str,
    question_id: &str,
    choice: Option<u8>,
    provider: &str,
    model: &str,
) -> sqlx::Result<Option<Explanation>> {
    sqlx::query_as::<_, Explanation>(&format!(
        "SELECT {COLUMNS} FROM llm_explanations
         WHERE unit = ? AND question_id = ? AND choice IS ? AND provider = ? AND model = ?
           AND parent_id IS NULL
         ORDER BY id DESC LIMIT 1"
    ))
    .bind(unit)
    .bind(question_id)
    .bind(choice.map(i64::from))
    .bind(provider)
    .bind(model)
    .fetch_optional(db)
    .await
}

pub async fn get(db: &Db, id: i64) -> sqlx::Result<Option<Explanation>> {
    sqlx::query_as::<_, Explanation>(&format!("SELECT {COLUMNS} FROM llm_explanations WHERE id = ?"))
        .bind(id)
        .fetch_optional(db)
        .await
}

/// The conversation ending at `id`, oldest first (at most `max_len` entries).
pub async fn thread(db: &Db, id: i64, max_len: usize) -> sqlx::Result<Vec<Explanation>> {
    let mut out = Vec::new();
    let mut next = Some(id);
    while let Some(current) = next {
        if out.len() >= max_len {
            break;
        }
        let Some(row) = get(db, current).await? else { break };
        next = row.parent_id;
        out.push(row);
    }
    out.reverse();
    Ok(out)
}

/// Explanations the user generated (not served from cache) since `since`.
pub async fn count_since(db: &Db, user_id: i64, since: i64) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT COUNT(*) FROM llm_explanations WHERE user_id = ? AND created_at >= ?")
        .bind(user_id)
        .bind(since)
        .fetch_one(db)
        .await
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DailyUsage {
    pub day: String,
    pub calls: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

pub async fn daily_usage(db: &Db, days: i64) -> sqlx::Result<Vec<DailyUsage>> {
    sqlx::query_as::<_, DailyUsage>(
        "SELECT date(created_at, 'unixepoch') AS day, COUNT(*) AS calls,
                COALESCE(SUM(input_tokens), 0) AS input_tokens,
                COALESCE(SUM(output_tokens), 0) AS output_tokens
         FROM llm_explanations
         GROUP BY day ORDER BY day DESC LIMIT ?",
    )
    .bind(days)
    .fetch_all(db)
    .await
}
