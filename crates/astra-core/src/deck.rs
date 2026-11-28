//! Study cards built from the Philia Space Anki decks (Kotoba, Bunpou), and
//! the practice quiz made from them.
//!
//! The importer (`astra-import philia`) turns each Anki note into a [`Card`]
//! (cleaned HTML, furigana as `<ruby>`, media file names) stored as JSON in
//! `deck_notes.card`. Pages render the card; [`quiz`] makes questions from a
//! lesson's cards, with distractors from the same level.

use std::sync::LazyLock;

use rand::seq::SliceRandom;
use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Serialize};

/// The two decks used for practice.
pub const DECKS: [&str; 2] = ["kotoba", "bunpou"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Example {
    /// Japanese with `<ruby>` furigana; the studied word or pattern is in `<b>`.
    pub jp: String,
    /// Indonesian translation (may contain `<b>`).
    pub tr: String,
    pub audio: Option<String>,
}

/// A sentence from an anime scene (Nadeshiko), with a still and its audio.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    pub jp: String,
    pub tr: String,
    pub picture: Option<String>,
    pub audio: Option<String>,
    pub source: String,
}

/// A related word (synonym, antonym, …) or a nuance comparison row.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Related {
    /// `sin`, `ant`, `rel`, … (shown as a small label).
    pub kind: String,
    /// Japanese with `<ruby>`.
    pub word: String,
    pub meaning: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Card {
    /// Word or grammar pattern, as HTML (`<ruby>` for words, `<small>` variants for patterns).
    pub head: String,
    /// Kana reading (words only); variants separated by `・`.
    pub reading: String,
    /// Pitch accent number(s), e.g. `3` or `2・3`.
    pub pitch: String,
    pub audio: Option<String>,
    /// Meaning in Indonesian (HTML).
    pub meaning: String,
    /// Part of speech (N3 words).
    pub pos: String,
    /// Usage notes (HTML).
    pub notes: String,
    /// Grammar formation (HTML).
    pub formula: String,
    /// Grammar nuance, or word nuance explanation (HTML).
    pub nuance: String,
    pub related: Vec<Related>,
    pub examples: Vec<Example>,
    pub clips: Vec<Clip>,
}

impl Card {
    /// Every media file the card refers to.
    pub fn media(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.audio.as_deref().into_iter().collect();
        for e in &self.examples {
            out.extend(e.audio.as_deref());
        }
        for c in &self.clips {
            out.extend(c.picture.as_deref());
            out.extend(c.audio.as_deref());
        }
        out
    }
}

// ---------------------------------------------------------------- text helpers

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
static RUBY_RT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<rt>.*?</rt>|<rp>.*?</rp>").unwrap());
static BOLD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<b>(.*?)</b>").unwrap());

/// Text of an HTML fragment: furigana and tags removed, entities decoded, spaces collapsed.
pub fn plain(html: &str) -> String {
    let no_rt = RUBY_RT.replace_all(html, "");
    let text = TAG.replace_all(&no_rt, "");
    let text = text.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Katakana → hiragana, for comparing readings.
pub fn hiragana(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Accepted answers for a typed reading: each variant in hiragana, without spaces and marks.
pub fn reading_answers(reading: &str) -> Vec<String> {
    reading
        .split(['・', '／', '/', '、', ',', '；', ';'])
        .map(|r| hiragana(r).chars().filter(|c| !c.is_whitespace() && !"（）()〜～".contains(*c)).collect::<String>())
        .filter(|r| !r.is_empty())
        .collect()
}

fn has_kanji(s: &str) -> bool {
    s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c) || c == '々')
}

/// Short meaning for a choice: the plain text, at most `max` characters.
pub fn short_meaning(html: &str, max: usize) -> String {
    let p = plain(html);
    if p.chars().count() <= max {
        return p;
    }
    let cut: String = p.chars().take(max).collect();
    // prefer cutting at a separator
    match cut.rfind([' ', '·', ',', ';']) {
        Some(i) if i > max / 2 => format!("{}…", cut[..i].trim_end_matches([' ', '·', ',', ';'])),
        _ => format!("{cut}…"),
    }
}

// ---------------------------------------------------------------- quiz

/// A card as the quiz sees it.
#[derive(Debug, Clone)]
pub struct QuizCard {
    pub id: String,
    pub card: Card,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Word or pattern → choose the meaning.
    Meaning,
    /// Meaning → choose the word or pattern.
    Reverse,
    /// Word written with kanji → type its reading.
    Reading,
    /// Audio of the word → choose the word.
    Listen,
    /// Example sentence with the pattern blanked → choose the pattern.
    Blank,
}

#[derive(Debug, Clone, Serialize)]
pub struct Question {
    pub note: String,
    pub kind: Kind,
    /// HTML shown as the question (word, meaning, or sentence with a blank).
    pub prompt: String,
    /// Translation shown under a sentence prompt.
    pub hint: String,
    pub audio: Option<String>,
    /// Choices (HTML); empty for typed questions.
    pub choices: Vec<String>,
    /// Index of the right choice.
    pub answer: usize,
    /// Accepted typed answers (hiragana).
    pub accept: Vec<String>,
}

/// Builds up to `size` questions, one per card. Cards in `focus` (never seen or
/// answered wrong before) come first. Distractors come from `pool` (the whole level).
pub fn quiz(deck: &str, cards: &[QuizCard], pool: &[QuizCard], focus: &[String], size: usize, rng: &mut impl Rng) -> Vec<Question> {
    let mut order: Vec<&QuizCard> = cards.iter().collect();
    order.shuffle(rng);
    order.sort_by_key(|c| !focus.contains(&c.id));
    order.truncate(size);
    order.shuffle(rng);
    order.into_iter().filter_map(|c| question(deck, c, pool, rng)).collect()
}

fn question(deck: &str, c: &QuizCard, pool: &[QuizCard], rng: &mut impl Rng) -> Option<Question> {
    let card = &c.card;
    let mut kinds = vec![Kind::Meaning, Kind::Reverse];
    if deck == "kotoba" {
        if has_kanji(&plain(&card.head)) && !reading_answers(&card.reading).is_empty() {
            kinds.extend([Kind::Reading, Kind::Reading]);
        }
        if card.audio.is_some() {
            kinds.push(Kind::Listen);
        }
    } else if !bold_parts(card).is_empty() {
        kinds.extend([Kind::Blank, Kind::Blank]);
    }
    let base = base(&c.id);
    // A few tries: a kind may lack distractors.
    for _ in 0..4 {
        let kind = kinds.choose(rng)?.clone();
        let q = match kind {
            Kind::Meaning => choices(rng, c, pool, |x| short_meaning(&x.card.meaning, 70)).map(|(choices, answer)| Question {
                kind: Kind::Meaning,
                prompt: head_without_ruby(&card.head),
                choices,
                answer,
                ..base.clone()
            }),
            Kind::Reverse => choices(rng, c, pool, |x| head_without_ruby(&x.card.head)).map(|(choices, answer)| Question {
                kind: Kind::Reverse,
                prompt: short_meaning(&card.meaning, 140),
                choices,
                answer,
                ..base.clone()
            }),
            Kind::Listen => choices(rng, c, pool, |x| head_without_ruby(&x.card.head)).map(|(choices, answer)| Question {
                kind: Kind::Listen,
                audio: card.audio.clone(),
                choices,
                answer,
                ..base.clone()
            }),
            Kind::Reading => Some(Question {
                kind: Kind::Reading,
                prompt: head_without_ruby(&card.head),
                accept: reading_answers(&card.reading),
                ..base.clone()
            }),
            Kind::Blank => blank(rng, c, pool, &base),
        };
        if q.is_some() {
            return q;
        }
    }
    None
}

fn base(note: &str) -> Question {
    Question {
        note: note.to_owned(),
        kind: Kind::Meaning,
        prompt: String::new(),
        hint: String::new(),
        audio: None,
        choices: vec![],
        answer: 0,
        accept: vec![],
    }
}

/// The word or pattern without its furigana (the reading is what is asked).
fn head_without_ruby(head: &str) -> String {
    RUBY_RT.replace_all(head, "").replace("<ruby>", "").replace("</ruby>", "")
}

/// Four choices: the card's own label and three different ones from the pool.
fn choices(rng: &mut impl Rng, c: &QuizCard, pool: &[QuizCard], label: impl Fn(&QuizCard) -> String) -> Option<(Vec<String>, usize)> {
    let right = label(c);
    if plain(&right).is_empty() {
        return None;
    }
    let mut seen = vec![plain(&right)];
    let mut others: Vec<&QuizCard> = pool.iter().filter(|x| x.id != c.id).collect();
    others.shuffle(rng);
    let mut out = vec![right];
    for x in others {
        let l = label(x);
        let p = plain(&l);
        if p.is_empty() || seen.contains(&p) {
            continue;
        }
        seen.push(p);
        out.push(l);
        if out.len() == 4 {
            break;
        }
    }
    if out.len() < 4 {
        return None;
    }
    let right = out[0].clone();
    out.shuffle(rng);
    let answer = out.iter().position(|x| *x == right)?;
    Some((out, answer))
}

/// Bold part of each example sentence of a card.
fn bold_parts(card: &Card) -> Vec<(&Example, String)> {
    card.examples
        .iter()
        .filter_map(|e| BOLD.captures(&e.jp).map(|m| (e, m[1].to_owned())))
        .filter(|(_, b)| !plain(b).is_empty())
        .collect()
}

/// An example sentence with the pattern replaced by a blank; the choices are the
/// pattern and bold parts of other patterns' examples.
fn blank(rng: &mut impl Rng, c: &QuizCard, pool: &[QuizCard], base: &Question) -> Option<Question> {
    let parts = bold_parts(&c.card);
    let (example, right) = parts.choose(rng)?;
    let mut seen = vec![plain(right)];
    let mut out = vec![right.clone()];
    let mut others: Vec<&QuizCard> = pool.iter().filter(|x| x.id != c.id).collect();
    others.shuffle(rng);
    for x in others {
        let Some((_, b)) = bold_parts(&x.card).choose(rng).cloned() else { continue };
        let p = plain(&b);
        if seen.contains(&p) {
            continue;
        }
        seen.push(p);
        out.push(b);
        if out.len() == 4 {
            break;
        }
    }
    if out.len() < 4 {
        return None;
    }
    out.shuffle(rng);
    let answer = out.iter().position(|x| x == right)?;
    let prompt = BOLD.replacen(&example.jp, 1, "<span class=\"practice-blank\">（　　　）</span>").into_owned();
    Some(Question { kind: Kind::Blank, prompt, hint: example.tr.clone(), choices: out, answer, ..base.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn word(id: &str, head: &str, reading: &str, meaning: &str) -> QuizCard {
        QuizCard {
            id: id.into(),
            card: Card {
                head: head.into(),
                reading: reading.into(),
                meaning: meaning.into(),
                audio: Some(format!("{id}.mp3")),
                ..Card::default()
            },
        }
    }

    fn pattern(id: &str, head: &str, meaning: &str, bold: &str) -> QuizCard {
        QuizCard {
            id: id.into(),
            card: Card {
                head: head.into(),
                meaning: meaning.into(),
                examples: vec![Example { jp: format!("雨に<b>{bold}</b>。"), tr: "x".into(), audio: None }],
                ..Card::default()
            },
        }
    }

    #[test]
    fn text_helpers() {
        assert_eq!(plain("<ruby>先生<rt>せんせい</rt></ruby> は <b>いい</b>&amp;"), "先生 は いい&");
        assert_eq!(reading_answers("ヤマ・さん"), ["やま", "さん"]);
        assert_eq!(short_meaning("Guru · dosen · dokter (sebutan hormat)", 16), "Guru · dosen…");
        assert_eq!(head_without_ruby("<ruby>先生<rt>せんせい</rt></ruby>"), "先生");
    }

    #[test]
    fn quiz_questions_have_four_distinct_choices() {
        let cards = vec![
            word("a", "<ruby>先生<rt>せんせい</rt></ruby>", "せんせい", "Guru"),
            word("b", "<ruby>学生<rt>がくせい</rt></ruby>", "がくせい", "Murid"),
            word("c", "<ruby>会社<rt>かいしゃ</rt></ruby>", "かいしゃ", "Kantor"),
            word("d", "だれ", "だれ", "Siapa"),
            word("e", "<ruby>銀行<rt>ぎんこう</rt></ruby>", "ぎんこう", "Bank"),
        ];
        let mut rng = rand::rngs::StdRng::seed_from_u64(7);
        let qs = quiz("kotoba", &cards, &cards, &["d".into()], 3, &mut rng);
        assert_eq!(qs.len(), 3);
        assert!(qs.iter().any(|q| q.note == "d"), "focus cards come first");
        for q in &qs {
            if q.kind == Kind::Reading {
                assert!(!q.accept.is_empty() && q.choices.is_empty());
                assert!(!q.prompt.contains("<rt>"), "the reading is not shown");
            } else {
                assert_eq!(q.choices.len(), 4);
                let mut p: Vec<_> = q.choices.iter().map(|c| plain(c)).collect();
                p.sort();
                p.dedup();
                assert_eq!(p.len(), 4);
            }
        }
    }

    #[test]
    fn grammar_blanks() {
        let cards = vec![
            pattern("a", "〜られる", "Pasif", "降られて"),
            pattern("b", "〜させる", "Kausatif", "降らせて"),
            pattern("c", "〜ている", "Sedang", "降っている"),
            pattern("d", "〜ながら", "Sambil", "降りながら"),
        ];
        let mut rng = rand::rngs::StdRng::seed_from_u64(1);
        let q = blank(&mut rng, &cards[0], &cards, &base("a")).unwrap();
        assert!(q.prompt.contains("practice-blank") && !q.prompt.contains("降られて"));
        assert_eq!(q.choices[q.answer], "降られて");
    }
}
