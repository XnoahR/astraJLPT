//! LyraPhi question bank -> AstraRust bank tables (see docs/PRD/005-mode-jlpt.md).
//!
//! Source: the Philia-Space export (`mondaiPhi_{questions,options,passages,assets}.sql`)
//! and LyraPhi's `public/assets/` files. Text is plain in the source; it is
//! escaped and turned into the small HTML vocabulary the exam pages render:
//! `<u>` (the word being asked), `<br>`, `<p>`, and
//! `<span class="bank-blank"></span>` / `bank-slot` / `bank-slot bank-star`
//! for answer blanks.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use anyhow::Context;
use astra_db::bank::{NewPassage, NewQuestion};
use regex::Regex;

use crate::sqldump::{self, Row};

pub const SOURCE: &str = "lyraphi";
const NO_PROMPT: &str = "[No prompt available]";

pub struct Imported {
    pub passages: Vec<NewPassage>,
    pub questions: Vec<NewQuestion>,
    /// Relative paths (`audio/x.mp3`, `images/y.png`, `transcripts/z.pdf`) to copy.
    pub files: Vec<String>,
    /// Title-card images left out (see `cards.rs`).
    pub dropped_cards: usize,
}

/// A context that only repeats the もんだい instruction.
fn is_instruction(s: &str) -> bool {
    s.contains("選びなさい") || s.contains("えらびなさい") || (s.contains("ください") && (s.contains("1・2・3・4") || s.contains("１・２・３・４")))
}

fn is_word_only(s: &str) -> bool {
    !s.contains(['。', '、', '？', '?']) && s.chars().count() <= 10
}

/// Choice labels that only repeat their number (the choices are in a picture).
fn is_number_label(label: &str, value: i64) -> bool {
    let digit = |c: char| match c {
        '0'..='9' => Some(c as i64 - '0' as i64),
        '０'..='９' => Some(c as i64 - '０' as i64),
        _ => None,
    };
    let mut chars = label.trim().chars();
    matches!((chars.next().and_then(digit), chars.next()), (Some(d), None) if d == value)
}

static PASSAGE_TITLE_JUNK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^reading passage\s*\d+$").unwrap());

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Remove the C1 control bytes left by a broken encoding (always `\x81` in this data).
fn strip_controls(s: &str) -> (String, bool) {
    let cleaned: String = s.chars().filter(|c| !('\u{80}'..='\u{9f}').contains(c)).collect();
    let changed = cleaned.len() != s.len();
    (cleaned, changed)
}

/// A blank: three or more underscores, or a single one between spaces (` _ `).
static BLANK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\u{3000} ]*[_＿]{3,}[\u{3000} ]*|[\u{3000} ]+[_＿][\u{3000} ]+").unwrap());
static STAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[　 ]*…?★…?[　 ]*").unwrap());
static NOTE_TARGET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(.+?)\s*=>\s*(.+?)\s*$").unwrap());
/// `sentence ==> paraphrase` notes mark 言い換え questions.
static NOTE_PARAPHRASE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"==>").unwrap());
/// `word: reading` / `word: example sentence` notes on word-only prompts.
static NOTE_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*([^:：]+?)\s*[:：]\s*(.+?)\s*$").unwrap());
static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"「([^「」]+)」").unwrap());

/// Numbered blank of a 文章の文法 / reading text: `___５___`, `（___５___）`, `…５…`.
static NUM_BLANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[（(]?[\u{3000} ]*(?:[_＿]{2,}[\u{3000} ]*([0-9０-９]{1,2})[\u{3000} ]*[_＿]{2,}|…([0-9０-９]{1,2})…)[\u{3000} ]*[）)]?").unwrap()
});
/// `「…１…」に入る` style question of a 文章の文法 text.
/// Captures the blank's number.
static CLOZE_PROMPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?:…([0-9０-９]{1,2})…|「([0-9０-９]{1,2})」).*(?:に入る|に入れ|になにをいれ|に何を入れ)").unwrap()
});
/// `「５」` used as a numbered blank inside a 文章の文法 text.
static QUOTED_NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"「([0-9０-９]{1,2})」").unwrap());

/// The blank number a cloze prompt asks about.
fn cloze_number(prompt: &str) -> Option<String> {
    let c = CLOZE_PROMPT.captures(prompt)?;
    c.get(1).or_else(|| c.get(2)).map(|m| m.as_str().to_owned())
}

/// Does the context hold the blank the question asks about (the whole text, not just its first sentence)?
fn has_blank(context: &str, n: &str) -> bool {
    NUM_BLANK.captures_iter(context).chain(QUOTED_NUM.captures_iter(context)).any(|c| {
        c.iter().skip(1).flatten().any(|m| m.as_str() == n)
    })
}

const BLANK_HTML: &str = "<span class=\"bank-blank\"></span>";
const SLOT_HTML: &str = "<span class=\"bank-slot\"></span>";
const STAR_HTML: &str = "<span class=\"bank-slot bank-star\">★</span>";

/// Escaped text with line breaks, blanks and ★ slots turned into markup.
fn text_html(s: &str, star: bool) -> String {
    let escaped = escape(s.trim());
    let with_star = if star { STAR.replace_all(&escaped, "\u{0}STAR\u{0}").into_owned() } else { escaped };
    let blank = if star { SLOT_HTML } else { BLANK_HTML };
    let numbered = NUM_BLANK.replace_all(&with_star, |c: &regex::Captures| {
        let n = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
        format!("<span class=\"cloze-slot\">{n}</span>")
    });
    BLANK
        .replace_all(&numbered, blank)
        .replace("\u{0}STAR\u{0}", STAR_HTML)
        .replace("\r\n", "\n")
        .replace('\n', "<br>")
}

/// Kind of question, from its section and shape. The grammar section of the
/// source mixes all 言語知識 question types:
/// - `vocab`: 漢字読み/表記 — one word underlined, choose its reading or spelling
/// - `blank`: 文法形式・文脈規定 — choose what fills the blank
/// - `star`: 文の組み立て — order four parts, answer the ★ one
/// - `paraphrase`: 言い換え類義 — choose the closest meaning
/// - `usage`: 用法 — choose the sentence that uses the word correctly
fn kind_of(section: &str, prompt: &str, note: Option<&str>, options: &[(i64, String)]) -> &'static str {
    let word_only = !prompt.contains(['。', '、', '？', '?']) && prompt.chars().count() <= 10;
    let long_options = !options.is_empty() && options.iter().all(|(_, o)| o.chars().count() >= 12);
    match section {
        "listening" => "listening",
        "reading" => "reading",
        _ if CLOZE_PROMPT.is_match(prompt) => "cloze",
        _ if prompt.contains('★') => "star",
        _ if BLANK.is_match(prompt) => "blank",
        _ if note.is_some_and(|n| NOTE_PARAPHRASE.is_match(n)) => "paraphrase",
        // `sentence => sentence` with sentence choices is a 言い換え, not a reading/writing question
        _ if note.is_some_and(|n| NOTE_TARGET.is_match(n)) && long_options && !word_only => "paraphrase",
        _ if note.is_some_and(|n| NOTE_TARGET.is_match(n)) => "vocab",
        _ if word_only && long_options => "usage",
        _ if word_only => "vocab",
        _ if long_options || QUOTED.is_match(prompt) => "paraphrase",
        _ => "other",
    }
}

fn underline_at(prompt_html: &str, target: &str) -> Option<String> {
    let target = escape(target.trim());
    if target.is_empty() {
        return None;
    }
    let at = prompt_html.find(&target)?;
    Some(format!("{}<u>{}</u>{}", &prompt_html[..at], target, &prompt_html[at + target.len()..]))
}

/// Mark the asked word in a vocabulary or paraphrase question:
/// - note `やま => 山` (either side may be the one in the prompt),
/// - a word-only prompt (the whole prompt is the word),
/// - a word in 「」 brackets (used by the source instead of an underline).
/// Returns `None` when the word cannot be located.
fn underline_target(prompt_html: &str, note: Option<&str>) -> Option<String> {
    if let Some(caps) = note.and_then(|n| NOTE_TARGET.captures(n)) {
        if let Some(html) = underline_at(prompt_html, &caps[1]).or_else(|| underline_at(prompt_html, &caps[2])) {
            return Some(html);
        }
    }
    if let Some(caps) = QUOTED.captures(prompt_html) {
        let whole = caps.get(0)?;
        return Some(format!("{}<u>{}</u>{}", &prompt_html[..whole.start()], &caps[1], &prompt_html[whole.end()..]));
    }
    let plain = !prompt_html.contains(['。', '、', '<']) && prompt_html.chars().count() <= 10;
    if plain && note.and_then(|n| NOTE_WORD.captures(n)).is_none_or(|c| c[1].trim() == prompt_html.trim()) {
        return Some(format!("<u>{}</u>", prompt_html.trim()));
    }
    None
}

fn paragraphs(s: &str) -> String {
    s.replace("\r\n", "\n")
        .split('\n')
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| format!("<p>{}</p>", text_html(l, false)))
        .collect()
}

/// Text of an HTML fragment without tags and spaces, for comparing texts.
fn plain(html: &str) -> String {
    let mut in_tag = false;
    html.chars()
        .filter(|c| match c {
            '<' => { in_tag = true; false }
            '>' => { in_tag = false; false }
            _ => !in_tag && !c.is_whitespace(),
        })
        .collect()
}

fn col(row: &Row, i: usize) -> Option<&str> {
    row.get(i).and_then(|v| v.as_deref())
}

fn read_dump(dir: &Path, name: &str) -> anyhow::Result<Vec<Row>> {
    let path = dir.join(name);
    let sql = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    sqldump::parse(&sql).with_context(|| format!("parsing {}", path.display()))
}

/// `assets/audio/x.mp3` -> `audio/x.mp3`
fn rel(local_path: &str) -> String {
    local_path.trim_start_matches("assets/").to_owned()
}

/// `audio/jlpt-n1_exercise-009_q04_audio.mp3` -> `transcripts/jlpt-n1_exercise-009_transcript.pdf`
fn transcript_for(audio: &str) -> Option<String> {
    static EXERCISE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(jlpt-n\d_exercise-\d+)_").unwrap());
    let caps = EXERCISE.captures(audio)?;
    Some(format!("transcripts/{}_transcript.pdf", &caps[1]))
}

pub fn load(export_dir: &Path, assets_dir: &Path) -> anyhow::Result<Imported> {
    let questions = read_dump(export_dir, "mondaiPhi_questions.sql")?;
    let options = read_dump(export_dir, "mondaiPhi_options.sql")?;
    let passages = read_dump(export_dir, "mondaiPhi_passages.sql")?;
    let assets = read_dump(export_dir, "mondaiPhi_assets.sql")?;

    // options: id, question_id, value, label, sort_order
    let mut options_by_q: HashMap<String, Vec<(i64, String)>> = HashMap::new();
    for o in &options {
        let (Some(qid), Some(value), Some(label)) = (col(o, 1), col(o, 2), col(o, 3)) else { continue };
        let Ok(value) = value.parse::<i64>() else { continue };
        let (label, _) = strip_controls(label);
        let html = if is_number_label(&label, value) { String::new() } else { text_html(&label, false) };
        options_by_q.entry(qid.to_owned()).or_default().push((value, html));
    }

    // assets: id, type, source_url, s3_key, local_path, question_id, passage_id
    let mut audio_by_q: HashMap<String, String> = HashMap::new();
    let mut images_by_q: HashMap<String, Vec<String>> = HashMap::new();
    let mut images_by_p: HashMap<String, Vec<String>> = HashMap::new();
    let mut files = Vec::new();
    let mut dropped_cards = 0;
    for a in &assets {
        let Some(path) = col(a, 4).filter(|p| !p.is_empty()) else { continue };
        let path = rel(path);
        if !assets_dir.join(&path).is_file() {
            continue; // reported below through the questions that miss it
        }
        if crate::cards::is_title_card(&assets_dir.join(&path)) {
            dropped_cards += 1;
            continue;
        }
        match (col(a, 1), col(a, 5), col(a, 6)) {
            (Some("audio"), Some(q), _) => {
                audio_by_q.insert(q.to_owned(), path.clone());
            }
            (Some("image"), Some(q), _) if !path.ends_with(".pdf") => images_by_q.entry(q.to_owned()).or_default().push(path.clone()),
            (Some("image"), None, Some(p)) => images_by_p.entry(p.to_owned()).or_default().push(path.clone()),
            _ => {} // transcripts are linked by exercise name
        }
        files.push(path);
    }

    // passages: id, passage_number, title, content, level, section
    let bank_passages: Vec<NewPassage> = passages
        .iter()
        .filter_map(|p| {
            let id = col(p, 0)?.to_owned();
            let (content, fixed) = strip_controls(col(p, 3).unwrap_or_default());
            let mut issues = Vec::new();
            if fixed {
                issues.push("control_chars".to_owned());
            }
            if content.trim().is_empty() {
                issues.push("empty_passage".to_owned());
            }
            Some(NewPassage {
                level: col(p, 4)?.to_owned(),
                section: col(p, 5)?.to_owned(),
                number: col(p, 1).and_then(|n| n.parse().ok()),
                title: col(p, 2).map(|t| escape(t.trim())).filter(|t| !t.is_empty() && !PASSAGE_TITLE_JUNK.is_match(t)),
                content_html: paragraphs(&content),
                images: images_by_p.remove(&id).unwrap_or_default(),
                issues,
                id,
            })
        })
        .collect();

    // Plain text of each passage, to recognise contexts that only repeat it.
    let passage_text: HashMap<&str, String> =
        bank_passages.iter().map(|p| (p.id.as_str(), plain(&p.content_html))).collect();

    // questions: id, level, section, prompt, context, answer_value, answer_note, passage_id, source_group_key, version
    let mut bank_questions = Vec::new();
    for q in &questions {
        let (Some(id), Some(level), Some(section)) = (col(q, 0), col(q, 1), col(q, 2)) else { continue };
        let mut issues = Vec::new();
        let raw_prompt = col(q, 3).unwrap_or_default();
        let raw_prompt = if raw_prompt == NO_PROMPT { "" } else { raw_prompt };
        let (prompt, fixed) = strip_controls(raw_prompt);
        if fixed {
            issues.push("control_chars".to_owned());
        }
        let note = col(q, 6).map(|n| strip_controls(n).0).map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
        let mut opts = options_by_q.remove(id).unwrap_or_default();
        opts.sort_by_key(|(v, _)| *v);
        let kind = kind_of(section, &prompt, note.as_deref(), &opts);

        let passage = col(q, 7).and_then(|p| passage_text.get(p));
        let context = col(q, 4)
            .map(|c| strip_controls(c).0)
            .filter(|c| !c.trim().is_empty() && !is_instruction(c))
            // reading questions often carry (part of) their passage again
            .filter(|c| !passage.is_some_and(|p| p.contains(&plain(&text_html(c, false)))));
        let mut context_html = context.as_deref().map(|c| text_html(c, false));
        let mut prompt_html = text_html(&prompt, kind == "star");
        if kind == "cloze" {
            let n = cloze_number(&prompt).unwrap_or_default();
            // The source keeps only the paragraph around each blank; one sentence is too little to answer from.
            if !context.as_deref().is_some_and(|c| has_blank(c, &n) && c.chars().count() >= 80) {
                issues.push("missing_passage".to_owned());
            }
            let slot = |h: &str| QUOTED_NUM.replace_all(h, "<span class=\"cloze-slot\">$1</span>").into_owned();
            context_html = context_html.map(|c| slot(&c));
            prompt_html = slot(&prompt_html);
        }
        // Word-only prompt with its sentence in the context: underline the word in the sentence.
        if matches!(kind, "vocab" | "paraphrase") && is_word_only(&prompt) {
            if let Some(html) = context_html.as_deref().and_then(|c| underline_at(c, &prompt)) {
                prompt_html = html;
                context_html = None;
            }
        }
        let already_marked = prompt_html.contains("<u>");
        match (kind, if already_marked { Some(prompt_html.clone()) } else { underline_target(&prompt_html, note.as_deref()) }) {
            ("vocab" | "usage", Some(html)) => prompt_html = html,
            ("paraphrase", Some(html)) => prompt_html = html,
            ("vocab" | "usage", None) => issues.push("target_not_found".to_owned()),
            // 言い換え without a marked word: the whole sentence is compared, still answerable
            _ => {}
        }
        if kind == "other" {
            issues.push("no_marker".to_owned());
        }
        if prompt.trim().is_empty() && kind != "listening" {
            issues.push("empty_prompt".to_owned());
        }

        let answer = col(q, 5).and_then(|a| a.trim().parse::<i64>().ok()).unwrap_or(0);
        if !opts.iter().any(|(v, _)| *v == answer) {
            issues.push("answer_not_in_options".to_owned());
        }
        if opts.len() < 2 {
            issues.push("too_few_options".to_owned());
        }

        let audio = audio_by_q.remove(id);
        if kind == "listening" && audio.is_none() {
            issues.push("missing_audio".to_owned());
        }
        // Number-only choices without a picture are spoken in the audio (即時応答, 概要理解).
        let images = images_by_q.remove(id).unwrap_or_default();
        let transcript = audio.as_deref().and_then(transcript_for).filter(|t| assets_dir.join(t).is_file());
        if let Some(t) = &transcript {
            files.push(t.clone());
        }

        bank_questions.push(NewQuestion {
            id: id.to_owned(),
            level: level.to_owned(),
            section: section.to_owned(),
            kind: kind.to_owned(),
            prompt_html,
            context_html,
            answer,
            note,
            passage_id: col(q, 7).map(str::to_owned),
            group_key: col(q, 8).map(str::to_owned),
            audio,
            images,
            transcript,
            issues,
            options: opts,
        });
    }

    files.sort();
    files.dedup();
    Ok(Imported { passages: bank_passages, questions: bank_questions, files, dropped_cards })
}

/// Copy the referenced asset files into `<data dir>/bank/`, skipping files
/// that are already there with the same size. Returns (copied, skipped).
pub fn copy_files(files: &[String], from: &Path, to: &Path) -> anyhow::Result<(usize, usize)> {
    let (mut copied, mut skipped) = (0, 0);
    for f in files {
        let (src, dst): (PathBuf, PathBuf) = (from.join(f), to.join(f));
        let same = std::fs::metadata(&dst).ok().zip(std::fs::metadata(&src).ok()).is_some_and(|(d, s)| d.len() == s.len());
        if same {
            skipped += 1;
            continue;
        }
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, &dst).with_context(|| format!("copying {}", src.display()))?;
        copied += 1;
    }
    Ok((copied, skipped))
}

/// Summary written to `data/bank/import-report.json` and printed.
pub fn report(imported: &Imported) -> serde_json::Value {
    let mut by_level: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    let mut issues: BTreeMap<String, Vec<serde_json::Value>> = BTreeMap::new();
    for q in &imported.questions {
        *by_level.entry(q.level.clone()).or_default().entry(q.kind.clone()).or_default() += 1;
        for issue in &q.issues {
            issues.entry(issue.clone()).or_default().push(serde_json::json!({
                "id": q.id, "level": q.level, "kind": q.kind, "prompt": q.prompt_html,
            }));
        }
    }
    for p in &imported.passages {
        for issue in &p.issues {
            issues.entry(format!("passage_{issue}")).or_default().push(serde_json::json!({ "id": p.id, "level": p.level }));
        }
    }
    serde_json::json!({
        "questions": imported.questions.len(),
        "passages": imported.passages.len(),
        "files": imported.files.len(),
        "dropped_title_cards": imported.dropped_cards,
        "by_level_and_kind": by_level,
        "issues": issues.iter().map(|(k, v)| (k.clone(), serde_json::json!({ "count": v.len(), "items": v }))).collect::<serde_json::Map<_, _>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_blanks_and_stars() {
        let (p, fixed) = strip_controls("映画の上映\u{81}_______\u{3000}、試写会が行われた。");
        assert!(fixed);
        assert_eq!(kind_of("grammar", &p, None, &[]), "blank");
        assert_eq!(text_html(&p, false), "映画の上映<span class=\"bank-blank\"></span>、試写会が行われた。");
        assert_eq!(text_html("確信したが _ 、私は", false), "確信したが<span class=\"bank-blank\"></span>、私は");

        let (s, _) = strip_controls("持って、\u{81}_______\u{3000}\u{81}_______\u{3000}…★… \u{81}_______\u{3000}いる。");
        assert_eq!(kind_of("grammar", &s, None, &[]), "star");
        assert_eq!(
            text_html(&s, true),
            "持って、<span class=\"bank-slot\"></span><span class=\"bank-slot\"></span><span class=\"bank-slot bank-star\">★</span><span class=\"bank-slot\"></span>いる。"
        );
    }

    fn opts(labels: &[&str]) -> Vec<(i64, String)> {
        labels.iter().enumerate().map(|(i, l)| (i as i64 + 1, (*l).to_owned())).collect()
    }

    #[test]
    fn underlines_vocab_target_from_note() {
        let note = Some("やま => 山");
        let o = opts(&["山", "川", "海", "空"]);
        assert_eq!(kind_of("grammar", "ははとやまにのぼりました。", note, &o), "vocab");
        assert_eq!(underline_target("ははとやまにのぼりました。", note).unwrap(), "ははと<u>やま</u>にのぼりました。");
        // reversed note direction
        assert_eq!(underline_target("本人に尋ねたら、そくざに否定された。", Some("即座に => そくざに")).unwrap(), "本人に尋ねたら、<u>そくざに</u>否定された。");
        assert!(underline_target("ちがう文です。", note).is_none());
    }

    #[test]
    fn classifies_word_only_usage_and_paraphrase() {
        let short = opts(&["雷車", "雷社", "電社", "電車"]);
        assert_eq!(kind_of("grammar", "でんしゃ", Some("でんしゃ: 電車"), &short), "vocab");
        assert_eq!(underline_target("でんしゃ", Some("でんしゃ: 電車")).unwrap(), "<u>でんしゃ</u>");

        let sentences = opts(&["今では携帯電話にはいろいろな用事がある。", "結婚のために用事をやめる女性が大勢いる。", "その部屋はあなたの用事に使っていい。", "ゲームをしているうちに用事を忘れてしまった。"]);
        assert_eq!(kind_of("grammar", "用事", Some("用事: ゲームをしているうちに用事を忘れてしまった。"), &sentences), "usage");

        let short2 = opts(&["修理した", "借りた", "検査した", "買った"]);
        assert_eq!(kind_of("grammar", "先週、車を「レンタルした」。", None, &short2), "paraphrase");
        assert_eq!(underline_target("先週、車を「レンタルした」。", None).unwrap(), "先週、車を<u>レンタルした</u>。");
        assert_eq!(kind_of("grammar", "おととしりょこうしました。", Some("おととしりょこうしました。==> りょこうはにねんまえです。"), &short2), "paraphrase");
    }

    #[test]
    fn numbered_blanks_and_cloze() {
        assert_eq!(text_html("「___２___」である", false), "「<span class=\"cloze-slot\">２</span>」である");
        assert_eq!(text_html("（___５___）、時間", false), "<span class=\"cloze-slot\">５</span>、時間");
        assert_eq!(text_html("「…１…」に入る", false), "「<span class=\"cloze-slot\">１</span>」に入る");
        assert_eq!(kind_of("grammar", "「…１…」に入る最も適当なものはどれか。", None, &[]), "cloze");
        assert_eq!(kind_of("grammar", "「３」に何を入れますか。", None, &[]), "cloze");
        let sentences = [(1, "ここのりょうりはおいしいです。".to_owned()), (2, "ここのりょうりはやすいです。".to_owned())];
        assert_eq!(kind_of("grammar", "このしょくどうはまずいです。", Some("まずい => おいしくない"), &sentences), "paraphrase");
        assert_eq!(cloze_number("「３」に何を入れますか。").as_deref(), Some("３"));
        assert!(has_blank("ときぐらいだ。___１___　、つらい", "１") && !has_blank("「５」、とても", "３"));
        assert_eq!(plain("<p>a b</p><p>c</p>"), "abc");
    }

    #[test]
    fn cleans_context_and_labels() {
        assert!(is_instruction("次の文の …★…　に入る最もよいものを、1・2・3・4から一つ選びなさい。"));
        assert!(!is_instruction("おもいにもつを もって、えきまであるきました。"));
        assert!(is_number_label("1", 1) && is_number_label(" ２ ", 2) && !is_number_label("2まい", 2));
        assert!(PASSAGE_TITLE_JUNK.is_match("Reading Passage 12") && !PASSAGE_TITLE_JUNK.is_match("お知らせ"));
    }

    #[test]
    fn escapes_and_links() {
        assert_eq!(text_html("a < b\nc", false), "a &lt; b<br>c");
        assert_eq!(paragraphs("一\n\n二"), "<p>一</p><p>二</p>");
        assert_eq!(
            transcript_for("audio/jlpt-n1_exercise-009_q04_audio.mp3").as_deref(),
            Some("transcripts/jlpt-n1_exercise-009_transcript.pdf")
        );
    }
}
