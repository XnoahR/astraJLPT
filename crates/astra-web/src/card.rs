//! Leaderboard image for Discord (PRD 012): the top rows of a board drawn as
//! a PNG in the philia_dark colours, with Noto Sans JP Bold (OFL, see
//! `assets/fonts/OFL.txt`) so Japanese names render.

use ab_glyph::{Font, FontRef, PxScale};
use image::{imageops, ImageFormat, Rgba, RgbaImage};
use imageproc::drawing::{draw_filled_circle_mut, draw_filled_rect_mut, draw_text_mut, text_size};
use imageproc::rect::Rect;

const FONT: &[u8] = include_bytes!("../assets/fonts/NotoSansJP-Bold.ttf");

const BG: Rgba<u8> = Rgba([11, 20, 48, 255]); // #0b1430
const RAISED: Rgba<u8> = Rgba([19, 33, 74, 255]); // #13214a
const TEXT: Rgba<u8> = Rgba([230, 238, 252, 255]); // #e6eefc
const MUTED: Rgba<u8> = Rgba([159, 179, 216, 255]); // #9fb3d8
const ACCENT: Rgba<u8> = Rgba([142, 232, 255, 255]); // #8ee8ff
const EDGE: Rgba<u8> = Rgba([31, 46, 92, 255]); // #1f2e5c

const WIDTH: u32 = 1000;
const PAD: i32 = 48;
const ROW_H: i32 = 80;
const ROW_GAP: i32 = 10;
const AVATAR: u32 = 52;

pub struct CardRow {
    pub rank: usize,
    pub name: String,
    pub initial: String,
    pub sub: String,
    pub value: String,
    pub avatar: Option<RgbaImage>,
}

pub struct Card {
    /// Small line above the title.
    pub kicker: String,
    pub title: String,
    pub note: String,
    pub rows: Vec<CardRow>,
    pub empty: String,
    pub footer: String,
}

fn font() -> FontRef<'static> {
    FontRef::try_from_slice(FONT).expect("the bundled font parses")
}

/// Characters the font cannot draw (most emoji) are left out instead of boxes.
fn drawable(font: &FontRef, s: &str) -> String {
    s.chars().filter(|c| c.is_whitespace() || font.glyph_id(*c).0 != 0).collect()
}

fn width(font: &FontRef, size: f32, s: &str) -> i32 {
    text_size(PxScale::from(size), font, s).0 as i32
}

/// Shorten with an ellipsis to fit `max` pixels.
fn fit(font: &FontRef, size: f32, s: &str, max: i32) -> String {
    let s = drawable(font, s);
    if width(font, size, &s) <= max {
        return s;
    }
    let mut chars: Vec<char> = s.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let t: String = chars.iter().collect::<String>() + "…";
        if width(font, size, &t) <= max {
            return t;
        }
    }
    "…".into()
}

/// Greedy word wrap into at most `lines` lines.
fn wrap(font: &FontRef, size: f32, s: &str, max: i32, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in drawable(font, s).split_whitespace() {
        let candidate = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if width(font, size, &candidate) <= max || line.is_empty() {
            line = candidate;
        } else {
            out.push(std::mem::take(&mut line));
            line = word.to_owned();
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    if out.len() > lines {
        out.truncate(lines);
        let last = out.pop().unwrap_or_default();
        out.push(fit(font, size, &format!("{last} …"), max));
    }
    out
}

/// The avatar cut to a circle (soft edge), `AVATAR` pixels wide.
fn round(avatar: &RgbaImage) -> RgbaImage {
    let mut img = imageops::resize(avatar, AVATAR, AVATAR, imageops::FilterType::Triangle);
    let r = AVATAR as f32 / 2.0;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let d = ((x as f32 + 0.5 - r).powi(2) + (y as f32 + 0.5 - r).powi(2)).sqrt();
        let cover = (r - d + 0.5).clamp(0.0, 1.0);
        p.0[3] = (p.0[3] as f32 * cover) as u8;
    }
    img
}

pub fn render(card: &Card) -> anyhow::Result<Vec<u8>> {
    let font = font();
    let inner = WIDTH as i32 - 2 * PAD;
    let note = wrap(&font, 20.0, &card.note, inner, 2);
    let rows = card.rows.len().max(1) as i32;
    let header = PAD + 30 + 58 + note.len() as i32 * 30 + 28;
    let height = header + rows * (ROW_H + ROW_GAP) + 20 + 40 + PAD;
    let mut img = RgbaImage::from_pixel(WIDTH, height as u32, BG);

    // Header: accent rule, kicker, title, note.
    draw_filled_rect_mut(&mut img, Rect::at(PAD, PAD - 18).of_size(56, 4), ACCENT);
    let mut y = PAD;
    draw_text_mut(&mut img, ACCENT, PAD, y, PxScale::from(22.0), &font, &fit(&font, 22.0, &card.kicker, inner));
    y += 30;
    draw_text_mut(&mut img, TEXT, PAD, y, PxScale::from(44.0), &font, &fit(&font, 44.0, &card.title, inner));
    y += 58;
    for line in &note {
        draw_text_mut(&mut img, MUTED, PAD, y, PxScale::from(20.0), &font, line);
        y += 30;
    }
    y += 28;

    if card.rows.is_empty() {
        draw_filled_rect_mut(&mut img, Rect::at(PAD, y).of_size(inner as u32, ROW_H as u32), RAISED);
        let msg = fit(&font, 24.0, &card.empty, inner - 48);
        draw_text_mut(&mut img, MUTED, PAD + 24, y + (ROW_H - 30) / 2, PxScale::from(24.0), &font, &msg);
        y += ROW_H + ROW_GAP;
    }
    for row in &card.rows {
        draw_filled_rect_mut(&mut img, Rect::at(PAD, y).of_size(inner as u32, ROW_H as u32), RAISED);
        let top = row.rank <= 3;
        if top {
            draw_filled_rect_mut(&mut img, Rect::at(PAD, y).of_size(5, ROW_H as u32), ACCENT);
        }
        // Rank, right-aligned in its column.
        let rank = row.rank.to_string();
        let size = if top { 34.0 } else { 28.0 };
        let rw = width(&font, size, &rank);
        draw_text_mut(&mut img, if top { ACCENT } else { MUTED }, PAD + 70 - rw, y + (ROW_H - size as i32) / 2 - 4, PxScale::from(size), &font, &rank);
        // Avatar or initial.
        let ax = PAD + 92;
        let ay = y + (ROW_H - AVATAR as i32) / 2;
        match &row.avatar {
            Some(a) => imageops::overlay(&mut img, &round(a), ax as i64, ay as i64),
            None => {
                let r = AVATAR as i32 / 2;
                draw_filled_circle_mut(&mut img, (ax + r, ay + r), r, EDGE);
                let ini = drawable(&font, &row.initial);
                let iw = width(&font, 26.0, &ini);
                draw_text_mut(&mut img, TEXT, ax + r - iw / 2, ay + r - 18, PxScale::from(26.0), &font, &ini);
            }
        }
        // Value on the right, then the name and the line under it in what is left.
        let vw = width(&font, 32.0, &row.value);
        let vx = PAD + inner - 24 - vw;
        draw_text_mut(&mut img, TEXT, vx, y + (ROW_H - 32) / 2 - 4, PxScale::from(32.0), &font, &row.value);
        let nx = ax + AVATAR as i32 + 18;
        let room = vx - 24 - nx;
        draw_text_mut(&mut img, TEXT, nx, y + 12, PxScale::from(26.0), &font, &fit(&font, 26.0, &row.name, room));
        draw_text_mut(&mut img, MUTED, nx, y + 46, PxScale::from(18.0), &font, &fit(&font, 18.0, &row.sub, room));
        y += ROW_H + ROW_GAP;
    }

    // Footer.
    y += 20;
    draw_filled_rect_mut(&mut img, Rect::at(PAD, y).of_size(inner as u32, 1), EDGE);
    draw_text_mut(&mut img, MUTED, PAD, y + 14, PxScale::from(18.0), &font, &fit(&font, 18.0, &card.footer, inner));

    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png)?;
    Ok(png.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_rows_and_empty_boards() {
        let row = |rank: usize, name: &str| CardRow {
            rank,
            name: name.into(),
            initial: name.chars().next().unwrap().to_string(),
            sub: "60/77 benar · 1:02:03 · 2026-11-29".into(),
            value: "78%".into(),
            avatar: (rank == 2).then(|| RgbaImage::from_pixel(64, 64, Rgba([200, 80, 80, 255]))),
        };
        let card = Card {
            kicker: "astraJLPT · 順位".into(),
            title: "Ujian JLPT N4".into(),
            note: "Nilai terbaik tiap orang di ujian Mode JLPT jenis JLPT (ujian lengkap), level N4.".into(),
            rows: vec![row(1, "はなこ🌸"), row(2, "kenji"), row(4, &"a-very-long-name-".repeat(6))],
            empty: "Belum ada".into(),
            footer: "astra.philiaspace.my.id/leaderboard".into(),
        };
        let png = render(&card).unwrap();
        let img = image::load_from_memory(&png).unwrap();
        assert_eq!(img.width(), WIDTH);
        assert!(img.height() > 300);
        let empty = render(&Card { rows: Vec::new(), ..card }).unwrap();
        assert!(image::load_from_memory(&empty).is_ok());
    }

    #[test]
    fn text_helpers() {
        let f = font();
        assert_eq!(drawable(&f, "はな🌸ko"), "はなko", "emoji the font lacks are dropped");
        let long = fit(&f, 20.0, &"x".repeat(200), 100);
        assert!(long.ends_with('…') && width(&f, 20.0, &long) <= 100);
        assert_eq!(wrap(&f, 20.0, "a b c", 1000, 2), ["a b c"]);
        assert!(wrap(&f, 20.0, &"word ".repeat(100), 200, 2).len() == 2);
    }
}
