//! Shared building blocks for the AstraRust binaries.
//!
//! - [`config`]: environment configuration shared by the web server and the bot.
//! - [`content`]: loads `editorial-json/` from the astraJLPT-Editorial checkout.
//! - [`deck`]: study cards from the Philia Space Anki decks and the practice quiz.
//! - [`grading`]: server-side scoring against the answer keys.
//! - [`text`]: HTML escaping and HTML-to-plain-text for LLM prompts.

pub mod config;
pub mod content;
pub mod deck;
pub mod exam;
pub mod grading;
pub mod password;
pub mod reader;
pub mod text;
pub mod time;

/// Current Unix time in seconds.
pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

/// `754` -> `"12:34"`, `3754` -> `"1:02:34"`.
pub fn fmt_duration(seconds: i64) -> String {
    let s = seconds.max(0);
    let (h, m, s) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn duration_format() {
        assert_eq!(super::fmt_duration(754), "12:34");
        assert_eq!(super::fmt_duration(3754), "1:02:34");
        assert_eq!(super::fmt_duration(-5), "0:00");
    }
}
