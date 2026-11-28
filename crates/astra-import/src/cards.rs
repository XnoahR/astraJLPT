//! Detects the "title card" images of the source: a framed 593×441 (listening)
//! or 593×285 (reading) GIF with three centred lines such as
//! `JLPT N4 / LISTENING EXERCISE 14 / QUESTION 3`. They come from the source
//! site's videos and carry no question content. Real pictures and the framed
//! choice cards (`1 2まい / 2 4まい / ...`, left-aligned) are kept.

use std::path::Path;

const CARD_SIZES: [(u16, u16); 2] = [(593, 441), (593, 285)];

/// Rows of dark pixels inside the frame: (top, bottom, left, right).
fn text_rows(rgba: &[u8], w: usize, h: usize) -> Vec<(usize, usize, usize, usize)> {
    let dark = |x: usize, y: usize| {
        let i = (y * w + x) * 4;
        let (r, g, b, a) = (rgba[i] as u32, rgba[i + 1] as u32, rgba[i + 2] as u32, rgba[i + 3]);
        a > 0 && (r * 299 + g * 587 + b * 114) / 1000 < 100
    };
    let (x0, x1, y0, y1) = (50, w.saturating_sub(50), 30, h.saturating_sub(30));
    let mut rows = Vec::new();
    let mut cur: Option<(usize, usize, usize, usize)> = None;
    for y in y0..y1 {
        let xs: Vec<usize> = (x0..x1).filter(|&x| dark(x, y)).collect();
        match (xs.first(), xs.last(), cur.as_mut()) {
            (Some(&l), Some(&r), Some(c)) => {
                c.1 = y;
                c.2 = c.2.min(l);
                c.3 = c.3.max(r);
            }
            (Some(&l), Some(&r), None) => cur = Some((y, y, l, r)),
            _ => {
                if let Some(c) = cur.take() {
                    if c.1 - c.0 >= 6 {
                        rows.push(c);
                    }
                }
            }
        }
    }
    rows
}

pub fn is_title_card(path: &Path) -> bool {
    if path.extension().and_then(|e| e.to_str()) != Some("gif") {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else { return false };
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let Ok(mut decoder) = options.read_info(file) else { return false };
    if !CARD_SIZES.contains(&(decoder.width(), decoder.height())) {
        return false;
    }
    let Ok(Some(frame)) = decoder.read_next_frame() else { return false };
    let (w, h) = (frame.width as usize, frame.height as usize);
    let rows = text_rows(&frame.buffer, w, h);
    let centred = rows.iter().all(|&(_, _, l, r)| ((l + r) as f64 / 2.0 - w as f64 / 2.0).abs() < 25.0);
    let lefts: Vec<usize> = rows.iter().map(|r| r.2).collect();
    let aligned = lefts.iter().max().zip(lefts.iter().min()).is_some_and(|(a, b)| a - b <= 8);
    rows.len() == 3 && centred && !aligned
}
