//! Server-side scoring. The browser never receives answer keys before it
//! submits, so scores stored for the leaderboard come from here only.

use std::collections::HashMap;

use crate::content::Unit;

#[derive(Debug, Clone)]
pub struct GradedItem {
    pub question_id: String,
    pub part: String,
    pub choice: Option<u8>,
    pub key: u8,
    pub correct: bool,
}

#[derive(Debug, Clone)]
pub struct GradeResult {
    pub score: u32,
    pub total: u32,
    pub items: Vec<GradedItem>,
}

/// Grade `answers` (question id -> 1-based choice) against every scored
/// question in the unit. Unknown ids and out-of-range choices are ignored, and
/// unanswered questions count as wrong.
pub fn grade(unit: &Unit, answers: &HashMap<String, u8>) -> GradeResult {
    let mut items = Vec::with_capacity(unit.scored);
    let mut score = 0;
    for (section, q) in unit.scored_questions() {
        let key = q.key.expect("scored_questions only yields keyed questions");
        let choice = answers
            .get(&q.id)
            .copied()
            .filter(|c| (1..=q.options_html.len()).contains(&(*c as usize)));
        let correct = choice == Some(key);
        if correct {
            score += 1;
        }
        items.push(GradedItem {
            question_id: q.id.clone(),
            part: section.part.clone(),
            choice,
            key,
            correct,
        });
    }
    GradeResult { score, total: items.len() as u32, items }
}
