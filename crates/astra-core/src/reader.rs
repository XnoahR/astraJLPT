//! Index of the astraJLPT reader as the browser sees it.
//!
//! Progress is scored with the same data the reader grades with:
//! - `papers/<unit>.html` -> the `page-data` JSON (unit, storage key, level, ...),
//! - `assets/questions/<unit>.js` -> `{ questions: [{ id, key, domain, binding }] }`.
//!
//! A reader progress record (localStorage `paper2:<storage_unit>`) looks like
//! `{ answers: { <qid>: { selected: 1-4, firstCorrect?: bool } }, bindings: { <qid>: <binding> }, position, ... }`.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use serde::Deserialize;
use serde_json::Value;

/// Order used for listing levels: modern from easy to hard, then the old levels.
pub const LEVEL_ORDER: [&str; 9] = ["N5", "N4", "N3", "N2", "N1", "old-4", "old-3", "old-2", "old-1"];

#[derive(Debug)]
pub struct ReaderIndex {
    units: Vec<Arc<ReaderUnit>>,
    by_id: HashMap<String, Arc<ReaderUnit>>,
}

#[derive(Debug)]
pub struct ReaderUnit {
    pub unit: String,
    /// Key used by the reader's localStorage records (older units keep their old id).
    pub storage_unit: String,
    /// `N1`…`N5`, or `old-1`…`old-4` for the 1991–2009 levels.
    pub level: String,
    /// `calendar`, `historical`, `workbook`, `sample`, …
    pub kind: String,
    pub year: Option<i32>,
    pub month: Option<u8>,
    pub partial: bool,
    /// Exam time limit in seconds, when the reader has one.
    pub time_limit_s: Option<i64>,
    pub questions: Vec<ReaderQuestion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReaderQuestion {
    pub id: String,
    /// 1-based correct option; `None` for the few unscored questions.
    pub key: Option<u8>,
    /// `vocab`, `grammar` or `reading`.
    pub domain: String,
    pub binding: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub total: u32,
    pub answered: u32,
    pub correct: u32,
}

/// What a progress record means for one unit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub all: Tally,
    /// Questions with a recorded first try (auto-grade mode).
    pub first_total: u32,
    pub first_correct: u32,
    pub by_domain: BTreeMap<String, Tally>,
}

impl Summary {
    pub fn finished(&self) -> bool {
        self.all.total > 0 && self.all.answered == self.all.total
    }
}

#[derive(Deserialize)]
struct QuestionsFile {
    questions: Vec<ReaderQuestion>,
}

impl ReaderIndex {
    /// Load from `<editorial root>/astraJLPT/`.
    pub fn load(site_dir: &Path) -> anyhow::Result<Self> {
        let mut units = Vec::new();
        let papers = site_dir.join("papers");
        for entry in std::fs::read_dir(&papers).with_context(|| format!("reading {}", papers.display()))?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("html") {
                continue;
            }
            let html = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
            let Some(page) = page_data(&html) else { continue }; // redirect stubs have none
            let Some(paper) = page.get("paper") else { continue };
            let unit = str_of(paper, "unit");
            if unit.is_empty() {
                continue;
            }
            let questions_path = site_dir.join("assets/questions").join(format!("{unit}.js"));
            let questions = read_questions(&questions_path)?;
            units.push(Arc::new(ReaderUnit {
                storage_unit: Some(str_of(paper, "storage_unit")).filter(|s| !s.is_empty()).unwrap_or_else(|| unit.clone()),
                level: Some(str_of(paper, "catalog_level")).filter(|s| !s.is_empty()).unwrap_or_else(|| str_of(paper, "level")),
                kind: str_of(paper, "content_kind"),
                year: paper.get("year").and_then(Value::as_i64).map(|y| y as i32),
                month: paper.get("month").and_then(Value::as_u64).map(|m| m as u8),
                partial: paper.get("partial").and_then(Value::as_bool).unwrap_or(false),
                time_limit_s: paper.pointer("/timer/seconds").and_then(Value::as_i64),
                questions,
                unit,
            }));
        }
        units.sort_by(|a, b| {
            let level = |u: &ReaderUnit| LEVEL_ORDER.iter().position(|l| *l == u.level).unwrap_or(LEVEL_ORDER.len());
            (level(a), std::cmp::Reverse((a.year, a.month)), &a.unit).cmp(&(level(b), std::cmp::Reverse((b.year, b.month)), &b.unit))
        });
        let by_id = units.iter().map(|u| (u.unit.clone(), u.clone())).collect();
        Ok(Self { units, by_id })
    }

    pub fn units(&self) -> &[Arc<ReaderUnit>] {
        &self.units
    }

    pub fn get(&self, unit: &str) -> Option<&Arc<ReaderUnit>> {
        self.by_id.get(unit)
    }
}

/// One question of a paper as a user answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerView {
    pub id: String,
    pub domain: String,
    pub key: Option<u8>,
    pub selected: Option<u8>,
    /// `None`: not answered, unscored, or answered before the question changed.
    pub correct: Option<bool>,
    pub first_correct: Option<bool>,
    /// The answer belongs to an older version of the question.
    pub stale: bool,
}

impl ReaderUnit {
    /// Every question with the user's answer, in paper order.
    pub fn answers(&self, record: &Value) -> Vec<AnswerView> {
        let answers = record.get("answers").and_then(Value::as_object);
        let bindings = record.get("bindings").and_then(Value::as_object);
        self.questions
            .iter()
            .map(|q| {
                let answer = answers.and_then(|a| a.get(&q.id));
                let stale = answer.is_some()
                    && bindings.and_then(|b| b.get(&q.id)).and_then(Value::as_str).is_some_and(|b| b != q.binding);
                let selected = answer
                    .and_then(|a| a.get("selected"))
                    .and_then(Value::as_u64)
                    .filter(|v| (1..=4).contains(v))
                    .map(|v| v as u8);
                AnswerView {
                    id: q.id.clone(),
                    domain: q.domain.clone(),
                    key: q.key,
                    selected,
                    correct: match (selected, q.key, stale) {
                        (Some(s), Some(k), false) => Some(s == k),
                        _ => None,
                    },
                    first_correct: answer.and_then(|a| a.get("firstCorrect")).and_then(Value::as_bool),
                    stale,
                }
            })
            .collect()
    }

    /// Score a reader progress record. Answers whose stored binding no longer
    /// matches the question (the question changed since) are ignored, as the
    /// reader itself does.
    pub fn summarize(&self, record: &Value) -> Summary {
        let answers = record.get("answers").and_then(Value::as_object);
        let bindings = record.get("bindings").and_then(Value::as_object);
        let mut s = Summary::default();
        for q in &self.questions {
            let Some(key) = q.key else { continue };
            let domain = s.by_domain.entry(q.domain.clone()).or_default();
            domain.total += 1;
            s.all.total += 1;
            let Some(answer) = answers.and_then(|a| a.get(&q.id)) else { continue };
            let stale = bindings
                .and_then(|b| b.get(&q.id))
                .and_then(Value::as_str)
                .is_some_and(|b| b != q.binding);
            let selected = answer.get("selected").and_then(Value::as_u64).filter(|v| (1..=4).contains(v));
            let Some(selected) = selected.filter(|_| !stale) else { continue };
            let correct = selected == u64::from(key);
            domain.answered += 1;
            s.all.answered += 1;
            if correct {
                domain.correct += 1;
                s.all.correct += 1;
            }
            if let Some(first) = answer.get("firstCorrect").and_then(Value::as_bool) {
                s.first_total += 1;
                if first {
                    s.first_correct += 1;
                }
            }
        }
        s
    }
}

fn str_of(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The JSON inside `<script id="page-data" type="application/json">…</script>`.
pub fn page_data(html: &str) -> Option<Value> {
    const OPEN: &str = "<script id=\"page-data\" type=\"application/json\">";
    let start = html.find(OPEN)? + OPEN.len();
    let end = start + html[start..].find("</script>")?;
    serde_json::from_str(&html[start..end]).ok()
}

fn read_questions(path: &Path) -> anyhow::Result<Vec<ReaderQuestion>> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let json = text
        .trim()
        .strip_prefix("globalThis.AstraQuestions =")
        .and_then(|s| s.trim().strip_suffix(';'))
        .with_context(|| format!("unexpected format in {}", path.display()))?;
    let file: QuestionsFile = serde_json::from_str(json).with_context(|| format!("parsing {}", path.display()))?;
    Ok(file.questions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn unit() -> ReaderUnit {
        let q = |id: &str, key: Option<u8>, domain: &str| ReaderQuestion {
            id: id.into(),
            key,
            domain: domain.into(),
            binding: format!("b-{id}"),
        };
        ReaderUnit {
            unit: "N5_x".into(),
            storage_unit: "N5_old".into(),
            level: "N5".into(),
            kind: "calendar".into(),
            year: Some(2020),
            month: Some(7),
            partial: false,
            time_limit_s: Some(3000),
            questions: vec![q("q1", Some(1), "vocab"), q("q2", Some(2), "vocab"), q("q3", Some(3), "reading"), q("q4", None, "reading")],
        }
    }

    #[test]
    fn summarizes_like_the_reader() {
        let record = json!({
            "answers": {
                "q1": { "selected": 1, "firstCorrect": true },
                "q2": { "selected": 4, "firstCorrect": false },
                "q3": { "selected": 3 },
                "q4": { "selected": 1 },
                "unknown": { "selected": 1 }
            },
            "bindings": { "q1": "b-q1", "q2": "b-q2", "q3": "b-q3" }
        });
        let s = unit().summarize(&record);
        assert_eq!(s.all, Tally { total: 3, answered: 3, correct: 2 });
        assert_eq!((s.first_total, s.first_correct), (2, 1));
        assert_eq!(s.by_domain["vocab"], Tally { total: 2, answered: 2, correct: 1 });
        assert!(s.finished());
    }

    #[test]
    fn stale_bindings_and_bad_values_are_ignored() {
        let record = json!({
            "answers": { "q1": { "selected": 1 }, "q2": { "selected": 9 }, "q3": { "selected": "3" } },
            "bindings": { "q1": "changed" }
        });
        assert_eq!(unit().summarize(&record).all, Tally { total: 3, answered: 0, correct: 0 });
        assert_eq!(unit().summarize(&json!(null)).all.answered, 0);
    }

    #[test]
    fn answers_per_question() {
        let record = json!({
            "answers": { "q1": { "selected": 1, "firstCorrect": true }, "q2": { "selected": 4, "firstCorrect": false }, "q3": { "selected": 3 }, "q4": { "selected": 2 } },
            "bindings": { "q3": "changed" }
        });
        let rows = unit().answers(&record);
        let got: Vec<_> = rows.iter().map(|r| (r.id.as_str(), r.selected, r.correct, r.first_correct, r.stale)).collect();
        assert_eq!(got, [
            ("q1", Some(1), Some(true), Some(true), false),
            ("q2", Some(4), Some(false), Some(false), false),
            ("q3", Some(3), None, None, true),
            ("q4", Some(2), None, None, false),
        ]);
        assert!(unit().answers(&json!(null)).iter().all(|r| r.selected.is_none()));
    }

    #[test]
    fn page_data_extraction() {
        let html = r#"<body><script id="page-data" type="application/json">{"paper":{"unit":"N4_x"}}</script>"#;
        assert_eq!(page_data(html).unwrap()["paper"]["unit"], "N4_x");
        assert!(page_data("<p>none</p>").is_none());
    }
}

#[cfg(test)]
mod real_reader {
    /// Loads the real reader next to AstraRust when it is there.
    #[test]
    fn loads_every_paper() {
        let site = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../astraJLPT-Editorial/astraJLPT");
        if !site.is_dir() {
            eprintln!("skipping: no reader at {}", site.display());
            return;
        }
        let index = super::ReaderIndex::load(&site).unwrap();
        assert_eq!(index.units().len(), 201);
        let u = index.get("N4_workbook_2018").unwrap();
        assert_eq!((u.storage_unit.as_str(), u.level.as_str()), ("N4_07_2018", "N4"));
        assert_eq!(u.questions.iter().filter(|q| q.key.is_some()).count(), 70);
        assert_eq!(index.units()[0].level, "N5");
    }
}
