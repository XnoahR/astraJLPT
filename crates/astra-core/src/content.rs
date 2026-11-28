//! Read-only view of `editorial-json/` from the astraJLPT-Editorial checkout.
//!
//! Each unit lives at `editorial-json/<level>/<unit>/editorial_<unit>.json` and
//! contains `sections`, each with `items`. An item with a `type` (passage,
//! example, table, notice, note) is a display block; an item without one is a
//! question with `stem`, `options` and an integer `key` (1-based).
//!
//! Values are either plain strings or `{ "html": "..." }`. The editorial guide
//! says the two must stay distinct, so plain strings are escaped and HTML
//! objects are passed through unchanged.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context;
use serde_json::Value;

use crate::text::{escape_html, html_to_text};

pub const LEVELS: [&str; 5] = ["N1", "N2", "N3", "N4", "N5"];

#[derive(Debug)]
pub struct Catalog {
    units: Vec<Arc<Unit>>,
    by_id: HashMap<String, Arc<Unit>>,
}

#[derive(Debug)]
pub struct Unit {
    pub id: String,
    pub level: String,
    pub historical: bool,
    pub kind: String,
    pub title: String,
    /// Lower is better; see `editorial-json/uncertainty_index.json`.
    pub uncertainty: Option<i64>,
    pub sections: Vec<Section>,
    pub scored: usize,
    index: HashMap<String, (usize, usize)>,
}

#[derive(Debug)]
pub struct Section {
    pub id: String,
    /// `vocab` (文字・語彙・文法) or `reading` (読解).
    pub part: String,
    pub heading_html: String,
    pub items: Vec<Item>,
}

#[derive(Debug)]
pub enum Item {
    Question(Question),
    Block(Block),
}

#[derive(Debug)]
pub struct Question {
    pub id: String,
    pub stem_html: String,
    pub options_html: Vec<String>,
    /// 1-based index into `options_html`. `None` for the few unscored items.
    pub key: Option<u8>,
    pub explanation_html: Option<String>,
}

#[derive(Debug)]
pub struct Block {
    pub id: String,
    pub kind: String,
    pub content_html: String,
}

impl Catalog {
    pub fn load(editorial_root: &Path) -> anyhow::Result<Self> {
        let base = editorial_root.join("editorial-json");
        let uncertainty = load_uncertainty(&base);
        let mut units = Vec::new();

        for level in LEVELS {
            let dir = base.join(level);
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let id = entry.file_name().to_string_lossy().into_owned();
                let path = entry.path().join(format!("editorial_{id}.json"));
                if !path.is_file() {
                    continue;
                }
                let raw = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
                let json: Value =
                    serde_json::from_slice(&raw).with_context(|| format!("parsing {}", path.display()))?;
                let unit = Unit::from_json(level, &id, &json, uncertainty.get(&id).copied())
                    .with_context(|| format!("loading unit {id}"))?;
                units.push(Arc::new(unit));
            }
        }

        units.sort_by(|a, b| {
            (a.level.as_str(), a.historical, a.uncertainty.unwrap_or(i64::MAX), a.id.as_str()).cmp(&(
                b.level.as_str(),
                b.historical,
                b.uncertainty.unwrap_or(i64::MAX),
                b.id.as_str(),
            ))
        });
        let by_id = units.iter().map(|u| (u.id.clone(), u.clone())).collect();
        Ok(Self { units, by_id })
    }

    pub fn units(&self) -> &[Arc<Unit>] {
        &self.units
    }

    pub fn get(&self, id: &str) -> Option<&Arc<Unit>> {
        self.by_id.get(id)
    }

    pub fn question_count(&self) -> usize {
        self.units.iter().map(|u| u.scored).sum()
    }
}

impl Unit {
    fn from_json(level: &str, id: &str, json: &Value, uncertainty: Option<i64>) -> anyhow::Result<Self> {
        let generation = json.pointer("/exam/generation").and_then(Value::as_str).unwrap_or_default();
        let identity = json.pointer("/provenance/publication_identity");
        let kind = identity
            .and_then(|i| i.get("kind"))
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| kind_from_id(id).to_owned());

        let mut sections = Vec::new();
        let mut index = HashMap::new();
        let mut scored = 0;
        for (si, s) in json
            .get("sections")
            .and_then(Value::as_array)
            .context("missing sections")?
            .iter()
            .enumerate()
        {
            let mut items = Vec::new();
            for it in s.get("items").and_then(Value::as_array).into_iter().flatten() {
                let item_id = str_field(it, "id");
                if let Some(kind) = it.get("type").and_then(Value::as_str) {
                    items.push(Item::Block(Block {
                        id: item_id,
                        kind: kind.to_owned(),
                        content_html: html_of(it.get("content")),
                    }));
                    continue;
                }
                let key = it.get("key").and_then(Value::as_u64).and_then(|k| u8::try_from(k).ok());
                let options_html: Vec<String> = it
                    .get("options")
                    .and_then(Value::as_array)
                    .map(|opts| opts.iter().map(|o| html_of(Some(o))).collect())
                    .unwrap_or_default();
                let key = key.filter(|k| (1..=options_html.len()).contains(&(*k as usize)));
                if key.is_some() {
                    scored += 1;
                }
                index.insert(item_id.clone(), (si, items.len()));
                items.push(Item::Question(Question {
                    id: item_id,
                    stem_html: html_of(it.get("stem")),
                    options_html,
                    key,
                    explanation_html: it.get("explanation").map(|e| html_of(Some(e))).filter(|e| !e.is_empty()),
                }));
            }
            sections.push(Section {
                id: str_field(s, "id"),
                part: str_field(s, "part"),
                heading_html: html_of(s.get("heading")),
                items,
            });
        }

        Ok(Self {
            id: id.to_owned(),
            level: level.to_owned(),
            historical: generation.starts_with("historical"),
            title: title_from_id(id),
            kind,
            uncertainty,
            sections,
            scored,
            index,
        })
    }

    pub fn question(&self, id: &str) -> Option<(&Section, &Question)> {
        let &(si, ii) = self.index.get(id)?;
        let section = &self.sections[si];
        match &section.items[ii] {
            Item::Question(q) => Some((section, q)),
            Item::Block(_) => None,
        }
    }

    /// Scored questions in paper order, with their section.
    pub fn scored_questions(&self) -> impl Iterator<Item = (&Section, &Question)> {
        self.sections.iter().flat_map(|s| {
            s.items.iter().filter_map(move |it| match it {
                Item::Question(q) if q.key.is_some() => Some((s, q)),
                _ => None,
            })
        })
    }

    /// Reading material shown before a question in its section (passages,
    /// tables, notices, notes). Instruction examples are left out.
    pub fn context_for(&self, question_id: &str) -> Vec<&Block> {
        let Some(&(si, ii)) = self.index.get(question_id) else { return Vec::new() };
        self.sections[si].items[..ii]
            .iter()
            .filter_map(|it| match it {
                Item::Block(b) if b.kind != "example" => Some(b),
                _ => None,
            })
            .collect()
    }

    pub fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            "workbook" => "Workbook resmi",
            "sample" => "Sample resmi",
            "set" | "expanded_set" => "Set latihan",
            _ if self.historical => "Ujian lama (1991–2009)",
            _ => "Ujian",
        }
    }

    pub fn reader_path(&self) -> String {
        format!("/site/papers/{}.html", self.id)
    }
}

impl Section {
    pub fn heading_text(&self) -> String {
        html_to_text(&self.heading_html)
    }

    pub fn part_label(&self) -> &'static str {
        part_label(&self.part)
    }
}

pub fn part_label(part: &str) -> &'static str {
    match part {
        "vocab" => "Kosakata & tata bahasa",
        "reading" => "Membaca",
        _ => "Lainnya",
    }
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned()
}

fn html_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => escape_html(s),
        Some(Value::Object(m)) => m.get("html").and_then(Value::as_str).unwrap_or_default().to_owned(),
        Some(other) => escape_html(&other.to_string()),
    }
}

fn kind_from_id(id: &str) -> &'static str {
    if id.contains("_workbook_") {
        "workbook"
    } else if id.contains("_sample_") {
        "sample"
    } else if id.contains("_set_") {
        "set"
    } else {
        "exam"
    }
}

/// `N1_07_2010` -> `Juli 2010`, `N4_workbook_2018` -> `Workbook 2018`.
fn title_from_id(id: &str) -> String {
    let parts: Vec<&str> = id.split('_').skip(1).collect();
    match parts.as_slice() {
        ["07", year] => format!("Juli {year}"),
        ["12", year] => format!("Desember {year}"),
        ["workbook", year] => format!("Workbook {year}"),
        ["sample", year] => format!("Sample {year}"),
        ["set", a, b] => format!("Set {a}/{b}"),
        [year] => (*year).to_owned(),
        _ => parts.join(" "),
    }
}

fn load_uncertainty(base: &Path) -> HashMap<String, i64> {
    let path = base.join("uncertainty_index.json");
    let parsed = std::fs::read(&path)
        .ok()
        .and_then(|raw| serde_json::from_slice::<Value>(&raw).ok());
    let Some(json) = parsed else {
        tracing::warn!("could not read {}", path.display());
        return HashMap::new();
    };
    json.get("entries")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e.get("unit")?.as_str()?.to_owned(), e.get("index")?.as_i64()?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(title_from_id("N1_07_2010"), "Juli 2010");
        assert_eq!(title_from_id("N4_workbook_2018"), "Workbook 2018");
        assert_eq!(title_from_id("N3_set_2011_2012"), "Set 2011/2012");
        assert_eq!(title_from_id("N1_1993"), "1993");
    }

    #[test]
    fn plain_strings_are_escaped_and_html_is_kept() {
        assert_eq!(html_of(Some(&Value::String("a<b".into()))), "a&lt;b");
        let obj: Value = serde_json::json!({"html": "<u>x</u>"});
        assert_eq!(html_of(Some(&obj)), "<u>x</u>");
    }
}
