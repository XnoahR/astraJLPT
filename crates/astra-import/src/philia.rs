//! Philia Space Anki decks (`.apkg` exports) → study cards.
//!
//! Note types read: `Kotoba Philia` (N5–N4, Minna no Nihongo), `Kotoba N3 Philia`
//! (Soumatome scenes), `Bunpo N3` (Minna / Soumatome) and `Bunpo Mori`
//! (日本語の森). Other note types in the files are skipped. Cards keep the deck's
//! own lesson order: Minna 第N課, Soumatome scenes/weeks, 日本語の森 parts.

use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::Context;
use astra_core::deck::{plain, Card, Clip, Example, Related};
use astra_db::deck::NewNote;
use regex::Regex;
use serde_json::Value;
use sqlx::Row;

/// Default exports, relative to the Philia Space Anki folder.
pub const DEFAULT_FILES: [&str; 4] = [
    "Philia Space Kotoba Deck.apkg",
    "Philia Space Kotoba Deck - N3 Soumatome.apkg",
    "Philia Space Bunpou Deck.apkg",
    "Philia Space Bunpou Deck - 日本語の森/Philia Space Bunpou - 日本語の森 N3・N2・N1.apkg",
];

/// Grammar lessons of 日本語の森 (no lesson field) are cut into parts of this size.
const MORI_PART: usize = 15;

pub struct Imported {
    pub notes: Vec<NewNote>,
    /// Media file names referenced by the cards, with their entry in the archive.
    pub media: Vec<(String, String)>,
    pub skipped_types: BTreeSet<String>,
}

// ---------------------------------------------------------------- HTML cleanup

static DROP_BLOCKS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<svg\b.*?</svg>|<script\b.*?</script>|<style\b.*?</style>|<audio\b.*?</audio>|<video\b.*?</video>").unwrap()
});
static SOUND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[sound:([^\]]+)\]").unwrap());
/// Some note types keep audio as `<audio src="…">` instead of `[sound:…]` (N3 words, 日本語の森 clips).
static AUDIO_SRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)<audio[^>]*\bsrc\s*=\s*["']([^"']+)["']"#).unwrap());
static IMG_SRC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)<img[^>]*\bsrc\s*=\s*["']([^"']+)["']"#).unwrap());
static ANY_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<(/?)([a-zA-Z][a-zA-Z0-9]*)\b[^>]*?(/?)>").unwrap());
/// Anki furigana: `漢字[かんじ]`, the base runs back to a space or a tag.
static FURIGANA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r" ?([^\s\[\]<>　]+)\[([^\[\]<>]+)\]").unwrap());
static LESSON_KA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"第\s*(\d+)\s*課").unwrap());
static LESSON_WEEK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"第([一二三四五六七八九十]+)週").unwrap());
static LEVEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bN([1-5])\b").unwrap());

const KEEP: [&str; 15] = ["b", "strong", "i", "em", "u", "small", "br", "ruby", "rt", "rp", "ol", "ul", "li", "sub", "sup"];

/// Keeps a small set of formatting tags (without attributes), drops the rest
/// with their attributes, and removes `[sound:…]` markers.
pub fn clean(html: &str) -> String {
    let html = DROP_BLOCKS.replace_all(html, "");
    let html = SOUND.replace_all(&html, "");
    let html = ANY_TAG.replace_all(&html, |c: &regex::Captures| {
        let name = c[2].to_ascii_lowercase();
        let name = match name.as_str() {
            "strong" => "b".to_owned(),
            "em" => "i".to_owned(),
            n => n.to_owned(),
        };
        if !KEEP.contains(&name.as_str()) {
            return String::new();
        }
        if name == "br" {
            "<br>".to_owned()
        } else {
            format!("<{}{}>", &c[1], name)
        }
    });
    html.replace("&nbsp;", " ").trim().to_owned()
}

/// Cleaned HTML with Anki furigana turned into `<ruby>`.
pub fn rich(html: &str) -> String {
    FURIGANA.replace_all(&clean(html), "<ruby>$1<rt>$2</rt></ruby>").into_owned()
}

fn sound(field: &str) -> Option<String> {
    SOUND.captures(field).or_else(|| AUDIO_SRC.captures(field)).map(|c| c[1].trim().to_owned()).filter(|s| !s.is_empty())
}

fn picture(field: &str) -> Option<String> {
    IMG_SRC.captures(field).map(|c| c[1].trim().to_owned())
}

fn kanji_number(s: &str) -> i64 {
    let digit = |c| "一二三四五六七八九".find(c).map(|i| i as i64 / 3 + 1);
    match s.chars().collect::<Vec<_>>()[..] {
        ['十'] => 10,
        ['十', d] => 10 + digit(d).unwrap_or(0),
        [d, '十'] => digit(d).unwrap_or(1) * 10,
        [d, '十', e] => digit(d).unwrap_or(1) * 10 + digit(e).unwrap_or(0),
        [d] => digit(d).unwrap_or(0),
        _ => 0,
    }
}

// ---------------------------------------------------------------- reading the archive

struct RawNote {
    guid: String,
    model: String,
    deck: String,
    due: i64,
    fields: HashMap<String, String>,
}

impl RawNote {
    fn f(&self, name: &str) -> &str {
        self.fields.get(name).map(String::as_str).unwrap_or("").trim()
    }
}

async fn read_notes(collection: &Path) -> anyhow::Result<Vec<RawNote>> {
    let url = format!("sqlite://{}?mode=ro", collection.display());
    let db = sqlx::SqlitePool::connect(&url).await.with_context(|| format!("opening {}", collection.display()))?;
    let col = sqlx::query("SELECT models, decks FROM col").fetch_one(&db).await?;
    let models: Value = serde_json::from_str(col.get::<&str, _>(0))?;
    let decks: Value = serde_json::from_str(col.get::<&str, _>(1))?;
    let rows = sqlx::query(
        "SELECT n.guid, n.mid, n.flds, MIN(c.did) AS did, MIN(c.due) AS due
         FROM notes n JOIN cards c ON c.nid = n.id GROUP BY n.id",
    )
    .fetch_all(&db)
    .await?;
    let mut out = Vec::new();
    for r in rows {
        let mid: i64 = r.get(1);
        let did: i64 = r.get(3);
        let Some(model) = models.get(mid.to_string()) else { continue };
        let names: Vec<&str> = model["flds"].as_array().into_iter().flatten().filter_map(|f| f["name"].as_str()).collect();
        let values = r.get::<&str, _>(2).split('\u{1f}').map(str::to_owned);
        out.push(RawNote {
            guid: r.get(0),
            model: model["name"].as_str().unwrap_or_default().to_owned(),
            deck: decks[did.to_string()]["name"].as_str().unwrap_or_default().replace('\u{1f}', "::"),
            due: r.get(4),
            fields: names.into_iter().map(str::to_owned).zip(values).collect(),
        });
    }
    db.close().await;
    Ok(out)
}

/// Reads one `.apkg`: its notes as study cards and the media they use.
pub async fn load(apkg: &Path, scratch: &Path) -> anyhow::Result<Imported> {
    let file = std::fs::File::open(apkg).with_context(|| format!("opening {}", apkg.display()))?;
    let mut zip = zip::ZipArchive::new(file).with_context(|| format!("reading {}", apkg.display()))?;
    let collection = scratch.join("collection.anki21");
    {
        let mut entry = zip.by_name("collection.anki21").context("no collection.anki21 (export with “Support older Anki versions”)")?;
        let mut out = std::fs::File::create(&collection)?;
        std::io::copy(&mut entry, &mut out)?;
    }
    let media_map: HashMap<String, String> = {
        let mut s = String::new();
        zip.by_name("media")?.read_to_string(&mut s)?;
        let v: HashMap<String, String> = serde_json::from_str(&s).context("media map")?;
        v.into_iter().map(|(entry, name)| (name, entry)).collect()
    };
    let raw = read_notes(&collection).await?;
    let _ = std::fs::remove_file(&collection);

    let mut skipped_types = BTreeSet::new();
    let mut notes = Vec::new();
    let mut lessons = Lessons::default();
    let mut sorted: Vec<&RawNote> = raw.iter().collect();
    sorted.sort_by_key(|n| (n.deck.clone(), n.due));
    for n in sorted {
        let built = match n.model.as_str() {
            "Kotoba Philia" | "Kotoba N3 Philia" => word_card(n),
            "Bunpo N3" | "Bunpo Mori" => grammar_card(n),
            other => {
                skipped_types.insert(other.to_owned());
                continue;
            }
        };
        let Some((deck, card)) = built else { continue };
        let level = LEVEL
            .captures(&n.deck)
            .or_else(|| LEVEL.captures(n.f("Level")))
            .map(|c| format!("N{}", &c[1]))
            .unwrap_or_else(|| "N5".to_owned());
        let lesson = lessons.place(n, deck, &level);
        notes.push(NewNote {
            id: n.guid.clone(),
            deck: deck.to_owned(),
            level,
            lesson_key: lesson.key,
            lesson_label: lesson.label,
            lesson_sub: lesson.sub,
            lesson_order: lesson.order,
            position: n.due,
            head: plain(&card.head),
            card: serde_json::to_string(&card)?,
        });
    }

    let mut media = BTreeSet::new();
    for n in &notes {
        let card: Card = serde_json::from_str(&n.card)?;
        for m in card.media() {
            media.insert(m.to_owned());
        }
    }
    let media = media.into_iter().filter_map(|name| media_map.get(&name).map(|e| (name, e.clone()))).collect();
    Ok(Imported { notes, media, skipped_types })
}

/// Copies the referenced media into `dir`, skipping files already there with the same size.
pub fn copy_media(apkg: &Path, media: &[(String, String)], dir: &Path) -> anyhow::Result<(usize, usize)> {
    std::fs::create_dir_all(dir)?;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(apkg)?)?;
    let (mut copied, mut skipped) = (0, 0);
    for (name, entry) in media {
        if name.contains(['/', '\\']) || name.starts_with('.') {
            continue;
        }
        let mut src = zip.by_name(entry)?;
        let target = dir.join(name);
        if target.metadata().is_ok_and(|m| m.len() == src.size()) {
            skipped += 1;
            continue;
        }
        let mut out = std::fs::File::create(&target)?;
        std::io::copy(&mut src, &mut out)?;
        copied += 1;
    }
    Ok((copied, skipped))
}

// ---------------------------------------------------------------- lessons

struct Lesson {
    key: String,
    label: String,
    sub: Option<String>,
    order: i64,
}

#[derive(Default)]
struct Lessons {
    /// N3 scenes in order of appearance.
    scenes: HashMap<String, i64>,
    /// 日本語の森 cards seen per level.
    mori: HashMap<String, usize>,
}

impl Lessons {
    fn place(&mut self, n: &RawNote, deck: &str, level: &str) -> Lesson {
        let lokasi = plain(n.f("Lokasi"));
        if n.model == "Kotoba N3 Philia" {
            let scene = n.f("Scene");
            let mut parts = scene.split('|');
            let jp = parts.next().unwrap_or("").trim().to_owned();
            let id = parts.next().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
            let next = self.scenes.len() as i64 + 1;
            let index = *self.scenes.entry(jp.clone()).or_insert(next);
            return Lesson { key: format!("s{index}"), label: jp, sub: id, order: 100 + index };
        }
        if let Some(c) = LESSON_KA.captures(&lokasi) {
            let ka: i64 = c[1].parse().unwrap_or(0);
            if deck == "kotoba" {
                return Lesson { key: format!("ka{ka}"), label: format!("第{ka}課"), sub: Some("Minna no Nihongo".into()), order: ka };
            }
            // Grammar: two to four patterns per lesson, so five lessons together.
            let first = (ka - 1) / 5 * 5 + 1;
            return Lesson {
                key: format!("ka{first}-{}", first + 4),
                label: format!("第{first}〜{}課", first + 4),
                sub: Some("Minna no Nihongo".into()),
                order: first,
            };
        }
        if let Some(c) = LESSON_WEEK.captures(&lokasi) {
            let week = kanji_number(&c[1]);
            return Lesson { key: format!("w{week}"), label: format!("第{}週", &c[1]), sub: Some("Soumatome".into()), order: 100 + week };
        }
        if n.model == "Bunpo Mori" || lokasi.contains("日本語の森") {
            let seen = self.mori.entry(level.to_owned()).or_default();
            let part = *seen / MORI_PART + 1;
            *seen += 1;
            return Lesson { key: format!("m{part}"), label: format!("パート{part}"), sub: Some("日本語の森".into()), order: 200 + part as i64 };
        }
        Lesson { key: "lain".into(), label: "その他".into(), sub: None, order: 900 }
    }
}

// ---------------------------------------------------------------- cards

fn examples(n: &RawNote, jp: &str, tr: &str, audio: &str, count: usize) -> Vec<Example> {
    (1..=count)
        .filter_map(|i| {
            let s = n.f(&format!("{jp}{i}"));
            (!plain(&rich(s)).is_empty()).then(|| Example {
                jp: rich(s),
                tr: clean(n.f(&format!("{tr}{i}"))),
                audio: sound(n.f(&format!("{audio}{i}"))),
            })
        })
        .collect()
}

fn clips(n: &RawNote, count: usize) -> Vec<Clip> {
    (1..=count)
        .filter_map(|i| {
            let s = n.f(&format!("Sentence{i}"));
            (!plain(&rich(s)).is_empty()).then(|| Clip {
                jp: rich(s),
                tr: clean(n.f(&format!("Translation{i}"))),
                picture: picture(n.f(&format!("Picture{i}"))),
                audio: sound(n.f(&format!("Audio{i}"))).or_else(|| sound(n.f(&format!("TTS{i}")))),
                source: plain(&clean(n.f(&format!("Source{i}")))),
            })
        })
        .collect()
}

/// `教師[きょうし] guru; 講師[こうし] pengajar` → related words.
fn related_list(field: &str, kind: &str) -> Vec<Related> {
    clean(field)
        .split([';', '；'])
        .filter_map(|item| {
            let item = item.trim();
            if item.is_empty() {
                return None;
            }
            let (word, meaning) = match item.find(']') {
                Some(i) => (&item[..=i], item[i + 1..].trim()),
                None => item.split_once(' ').unwrap_or((item, "")),
            };
            Some(Related { kind: kind.to_owned(), word: rich(word.trim()), meaning: meaning.to_owned() })
        })
        .collect()
}

/// N3 `Rel`: `ant| 空席[くうせき]|kursi kosong;rl| 満員[まんいん]|penuh sesak`.
fn related_n3(field: &str) -> Vec<Related> {
    clean(field)
        .split(';')
        .filter_map(|item| {
            let mut p = item.split('|').map(str::trim);
            let kind = p.next()?;
            let word = p.next()?;
            let meaning = p.next().unwrap_or("");
            let kind = match kind {
                "ant" => "ant",
                "syn" | "sin" => "sin",
                _ => "rel",
            };
            (!word.is_empty()).then(|| Related { kind: kind.into(), word: rich(word), meaning: meaning.to_owned() })
        })
        .collect()
}

/// N3 `Nuance`: `満席|まんせき|kursi penuh|penjelasan;満員|…` → a short list.
fn nuance_n3(field: &str, warn: &str) -> String {
    let mut out = String::new();
    let items: Vec<String> = clean(field)
        .split(';')
        .filter_map(|item| {
            let p: Vec<&str> = item.split('|').map(str::trim).collect();
            match p[..] {
                [w, r, m, d, ..] => Some(format!("<li><b>{w}</b>（{r}）{m}: {d}</li>")),
                [w, r, m] => Some(format!("<li><b>{w}</b>（{r}）{m}</li>")),
                _ => None,
            }
        })
        .collect();
    if !items.is_empty() {
        out = format!("<ul>{}</ul>", items.concat());
    }
    let warn = clean(warn);
    if !warn.is_empty() {
        out.push_str(&format!("<p>{warn}</p>"));
    }
    out
}

fn word_card(n: &RawNote) -> Option<(&'static str, Card)> {
    let head = if n.f("Furigana").is_empty() { rich(n.f("Word")) } else { rich(n.f("Furigana")) };
    if plain(&head).is_empty() {
        return None;
    }
    let n3 = n.model == "Kotoba N3 Philia";
    let mut card = Card {
        head,
        reading: plain(&clean(n.f("Reading"))),
        pitch: plain(&clean(n.f("Pitch"))),
        audio: sound(n.f("WordAudio")),
        meaning: clean(n.f("Meaning")),
        pos: plain(&clean(n.f("POS"))),
        notes: rich(n.f("Notes")),
        ..Card::default()
    };
    if n3 {
        card.related = related_n3(n.f("Rel"));
        card.nuance = nuance_n3(n.f("Nuance"), n.f("NuanceWarn"));
        let souma = n.f("SoumaEx");
        if !plain(&rich(souma)).is_empty() {
            card.examples.push(Example { jp: rich(souma), tr: clean(n.f("SoumaTr")), audio: sound(n.f("SoumaAudio")) });
        }
        card.examples.extend(examples(n, "Ex", "ExTr", "ExAudio", 3));
    } else {
        card.related = related_list(n.f("Synonyms"), "sin");
        card.related.extend(related_list(n.f("Antonyms"), "ant"));
        card.examples = examples(n, "Ex", "ExTranslation", "ExAudio", 3);
    }
    card.clips = clips(n, 3);
    Some(("kotoba", card))
}

fn grammar_card(n: &RawNote) -> Option<(&'static str, Card)> {
    let head = clean(n.f("Grammar"));
    if plain(&head).is_empty() {
        return None;
    }
    let mut nuance = clean(n.f("Nuance"));
    let detail = rich(n.f("Detail"));
    if !plain(&detail).is_empty() {
        nuance.push_str(&detail);
    }
    let card = Card {
        head,
        meaning: clean(n.f("Meaning")),
        formula: rich(n.f("Formula")),
        nuance,
        examples: examples(n, "Ex", "ExTranslation", "ExAudio", 5),
        clips: clips(n, 5),
        ..Card::default()
    };
    Some(("bunpou", card))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_and_rubies() {
        assert_eq!(clean(r##"<span style="x">Guru</span> <b class="y">dosen</b>[sound:a.mp3]<a href="#"><svg><circle/></svg></a>"##), "Guru <b>dosen</b>");
        assert_eq!(rich("先生[せんせい]に 相談[そうだん]しました。"), "<ruby>先生<rt>せんせい</rt></ruby>に<ruby>相談<rt>そうだん</rt></ruby>しました。");
        assert_eq!(rich("作文[さくぶん]を<b>書[か]かせた</b>"), "<ruby>作文<rt>さくぶん</rt></ruby>を<b><ruby>書<rt>か</rt></ruby>かせた</b>");
        assert_eq!(sound("[sound:x_1.mp3]"), Some("x_1.mp3".into()));
        assert_eq!(sound(r#"<audio src="w.mp3" preload="none"></audio>"#), Some("w.mp3".into()));
        assert_eq!(sound(r##"<a class="replay-button" href="#"><svg></svg></a><audio class="mo-au" hidden preload="none" src="nade_x.mp3"></audio>"##), Some("nade_x.mp3".into()));
        assert_eq!(picture(r#"<img src="nade_1.webp">"#), Some("nade_1.webp".into()));
        assert_eq!(kanji_number("十二"), 12);
        assert_eq!(kanji_number("三"), 3);
    }

    #[test]
    fn related_words() {
        let r = related_list("教師[きょうし] guru (profesi); 講師[こうし] pengajar, dosen tamu", "sin");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].word, "<ruby>教師<rt>きょうし</rt></ruby>");
        assert_eq!(r[1].meaning, "pengajar, dosen tamu");
        let r = related_n3("ant| 空席[くうせき]|kursi kosong;rl| 満員[まんいん]|penuh sesak orang");
        assert_eq!((r[0].kind.as_str(), r[1].kind.as_str(), r[1].meaning.as_str()), ("ant", "rel", "penuh sesak orang"));
        assert!(nuance_n3("満席|まんせき|kursi penuh|Semua kursi terisi.", "").starts_with("<ul><li><b>満席</b>"));
    }

    fn raw(model: &str, deck: &str, lokasi: &str) -> RawNote {
        RawNote {
            guid: "g".into(),
            model: model.into(),
            deck: deck.into(),
            due: 1,
            fields: [("Lokasi".to_owned(), lokasi.to_owned())].into(),
        }
    }

    #[test]
    fn lessons_follow_the_books() {
        let mut l = Lessons::default();
        let k = l.place(&raw("Kotoba Philia", "x::1. N5", "第12課"), "kotoba", "N5");
        assert_eq!((k.key.as_str(), k.label.as_str(), k.order), ("ka12", "第12課", 12));
        let g = l.place(&raw("Bunpo N3", "x::1. N5", "第12課"), "bunpou", "N5");
        assert_eq!((g.key.as_str(), g.label.as_str()), ("ka11-15", "第11〜15課"));
        let w = l.place(&raw("Bunpo N3", "x::3. N3", "第二週・三日目"), "bunpou", "N3");
        assert_eq!((w.key.as_str(), w.label.as_str(), w.order), ("w2", "第二週", 102));
        let m: Vec<String> = (0..16).map(|_| l.place(&raw("Bunpo Mori", "x::5. N2", "日本語の森"), "bunpou", "N2").key).collect();
        assert_eq!((m[0].as_str(), m[15].as_str()), ("m1", "m2"));
    }
}
