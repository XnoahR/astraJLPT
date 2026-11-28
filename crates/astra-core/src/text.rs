//! Small text helpers. The editorial HTML is trusted repository data, so the web
//! layer renders it as-is; these helpers only escape plain strings and flatten
//! HTML into readable text for LLM prompts.

/// Escape a plain-text editorial string for HTML and keep its line breaks.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\n' => out.push_str("<br>"),
            _ => out.push(c),
        }
    }
    out
}

/// Flatten editorial HTML into plain text.
///
/// - Ruby `<ruby>漢字<rt>かんじ</rt></ruby>` becomes `漢字(かんじ)`.
/// - Underlined text `<u>枠</u>` becomes `【枠】`, because JLPT stems use the
///   underline to mark the word being asked about.
/// - Images become `[gambar]`; block-level tags become line breaks.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut skip_depth = 0usize; // inside <rp>, <style> or <script>

    while let Some(lt) = rest.find('<') {
        if skip_depth == 0 {
            out.push_str(&decode_entities(&rest[..lt]));
        }
        let Some(gt_rel) = rest[lt..].find('>') else {
            rest = &rest[lt..];
            break;
        };
        let tag = &rest[lt + 1..lt + gt_rel];
        rest = &rest[lt + gt_rel + 1..];

        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();

        if matches!(name.as_str(), "rp" | "style" | "script") {
            if closing {
                skip_depth = skip_depth.saturating_sub(1);
            } else {
                skip_depth += 1;
            }
            continue;
        }
        if skip_depth > 0 {
            continue;
        }
        match (name.as_str(), closing) {
            ("rt", false) => out.push('('),
            ("rt", true) => out.push(')'),
            ("u", false) => out.push('【'),
            ("u", true) => out.push('】'),
            ("br", _) => out.push('\n'),
            ("img", _) => out.push_str("[gambar]"),
            ("td" | "th", true) => out.push_str("  "),
            ("p" | "div" | "tr" | "li" | "table" | "h1" | "h2" | "h3" | "h4", true) => out.push('\n'),
            _ => {}
        }
    }
    if skip_depth == 0 {
        out.push_str(&decode_entities(rest));
    }
    tidy_lines(&out)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_owned();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        let end = after.find(';').filter(|&e| e <= 10);
        let decoded = end.and_then(|e| {
            let ent = &after[..e];
            let ch = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
                _ => None,
            };
            ch.map(|c| (c, e))
        });
        match decoded {
            Some((c, e)) => {
                out.push(c);
                rest = &after[e + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn tidy_lines(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut blank_run = 0;
    for line in s.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank_run += 1;
            if blank_run > 1 {
                continue;
            }
        } else {
            blank_run = 0;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruby_underline_and_entities() {
        let html = "<p>従来の<u><ruby>枠<rp>(</rp><rt>わく</rt><rp>)</rp></ruby></u>を&amp;超えて</p><p>次</p>";
        assert_eq!(html_to_text(html), "従来の【枠(わく)】を&超えて\n次");
    }

    #[test]
    fn escape_keeps_newlines() {
        assert_eq!(escape_html("a<b>\nc"), "a&lt;b&gt;<br>c");
    }
}
