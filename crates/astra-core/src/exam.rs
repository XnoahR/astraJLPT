//! JLPT mode: exam templates, question choice and scoring (no I/O).
//!
//! Questions that share a reading passage or a listening group form one unit
//! and are always chosen together, so a section can end up slightly over its
//! target count (as in LyraPhi).

use std::collections::{BTreeMap, HashMap};

use rand::seq::SliceRandom;
use rand::Rng;

/// Display order of the 言語知識 question kinds, as in a JLPT paper.
pub const KIND_ORDER: [&str; 6] = ["vocab", "paraphrase", "usage", "blank", "star", "cloze"];
/// Display order of the sections.
pub const SECTION_ORDER: [&str; 3] = ["grammar", "reading", "listening"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// Full practice exam: 45 言語知識, 15 読解, 15 聴解.
    Jlpt,
    /// Short exam: 18 / 6 / 6.
    Quick,
}

impl Template {
    pub const ALL: [Template; 2] = [Template::Jlpt, Template::Quick];

    pub fn as_str(self) -> &'static str {
        match self {
            Template::Jlpt => "jlpt",
            Template::Quick => "quick",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.as_str() == s)
    }

    pub fn counts(self) -> [(&'static str, usize); 3] {
        match self {
            Template::Jlpt => [("grammar", 45), ("reading", 15), ("listening", 15)],
            Template::Quick => [("grammar", 18), ("reading", 6), ("listening", 6)],
        }
    }

    pub fn question_count(self) -> usize {
        self.counts().iter().map(|(_, n)| n).sum()
    }

    /// Suggested time; the user chooses the actual one.
    pub fn default_minutes(self) -> u32 {
        match self {
            Template::Jlpt => 90,
            Template::Quick => 35,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub id: String,
    pub section: String,
    pub kind: String,
    pub passage_id: Option<String>,
    pub group_key: Option<String>,
}

impl Candidate {
    fn unit_key(&self) -> &str {
        self.passage_id.as_deref().or(self.group_key.as_deref()).unwrap_or(&self.id)
    }
}

/// Choose questions for one exam, in display order.
pub fn select<R: Rng>(candidates: &[Candidate], template: Template, rng: &mut R) -> Vec<String> {
    let mut out = Vec::new();
    for (section, target) in template.counts() {
        // Units keep the source order of their questions.
        let mut units: Vec<Vec<&Candidate>> = Vec::new();
        let mut index: HashMap<&str, usize> = HashMap::new();
        for c in candidates.iter().filter(|c| c.section == section) {
            let i = *index.entry(c.unit_key()).or_insert_with(|| {
                units.push(Vec::new());
                units.len() - 1
            });
            units[i].push(c);
        }
        units.shuffle(rng);
        let mut chosen: Vec<&Candidate> = Vec::new();
        for unit in units {
            if chosen.len() >= target {
                break;
            }
            chosen.extend(unit);
        }
        if section == "grammar" {
            // Group by kind like a paper; the shuffled order is kept within a kind.
            let rank = |k: &str| KIND_ORDER.iter().position(|x| *x == k).unwrap_or(KIND_ORDER.len());
            chosen.sort_by_key(|c| rank(&c.kind));
        }
        out.extend(chosen.into_iter().map(|c| c.id.clone()));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionTally {
    pub section: String,
    pub correct: i64,
    pub total: i64,
}

/// Score answers. `questions` are `(id, section, correct option)` in exam order.
pub fn score(questions: &[(String, String, i64)], answers: &BTreeMap<String, i64>) -> Vec<SectionTally> {
    SECTION_ORDER
        .iter()
        .filter_map(|section| {
            let rows: Vec<_> = questions.iter().filter(|(_, s, _)| s == section).collect();
            if rows.is_empty() {
                return None;
            }
            let correct = rows.iter().filter(|(id, _, key)| answers.get(id) == Some(key)).count();
            Some(SectionTally { section: (*section).to_owned(), correct: correct as i64, total: rows.len() as i64 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn c(id: &str, section: &str, kind: &str, passage: Option<&str>) -> Candidate {
        Candidate {
            id: id.into(),
            section: section.into(),
            kind: kind.into(),
            passage_id: passage.map(str::to_owned),
            group_key: None,
        }
    }

    #[test]
    fn selection_keeps_units_and_orders_kinds() {
        let mut cands = Vec::new();
        for i in 0..60 {
            let kind = ["star", "blank", "vocab"][i % 3];
            cands.push(c(&format!("g{i}"), "grammar", kind, None));
        }
        for p in 0..10 {
            for j in 0..3 {
                cands.push(c(&format!("r{p}-{j}"), "reading", "reading", Some(&format!("p{p}"))));
            }
        }
        for i in 0..30 {
            cands.push(c(&format!("l{i}"), "listening", "listening", None));
        }
        let ids = select(&cands, Template::Quick, &mut StdRng::seed_from_u64(7));
        let section = |id: &str| cands.iter().find(|c| c.id == id).unwrap();
        let grammar: Vec<_> = ids.iter().map(|i| section(i)).filter(|c| c.section == "grammar").collect();
        assert_eq!(grammar.len(), 18);
        let kinds: Vec<_> = grammar.iter().map(|c| c.kind.as_str()).collect();
        let mut sorted = kinds.clone();
        sorted.sort_by_key(|k| KIND_ORDER.iter().position(|x| x == k));
        assert_eq!(kinds, sorted, "grouped by kind in paper order");

        let reading: Vec<_> = ids.iter().map(|i| section(i)).filter(|c| c.section == "reading").collect();
        assert_eq!(reading.len(), 6, "two whole passages of three questions");
        for chunk in reading.chunks(3) {
            assert!(chunk.iter().all(|c| c.passage_id == chunk[0].passage_id), "passage questions stay together");
        }
        assert_eq!(ids.iter().filter(|i| i.starts_with('l')).count(), 6);
        assert_eq!(ids.first().map(|i| section(i).section.as_str()), Some("grammar"));
        assert_eq!(ids.last().map(|i| section(i).section.as_str()), Some("listening"));
    }

    #[test]
    fn scoring_per_section() {
        let qs = vec![
            ("a".into(), "grammar".into(), 1),
            ("b".into(), "grammar".into(), 2),
            ("c".into(), "listening".into(), 3),
        ];
        let answers = BTreeMap::from([("a".to_owned(), 1), ("b".to_owned(), 1), ("c".to_owned(), 3)]);
        assert_eq!(
            score(&qs, &answers),
            vec![
                SectionTally { section: "grammar".into(), correct: 1, total: 2 },
                SectionTally { section: "listening".into(), correct: 1, total: 1 },
            ]
        );
    }
}
