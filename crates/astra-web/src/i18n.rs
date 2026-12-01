//! UI language (Indonesian by default, English optional).
//!
//! - AstraRust's own text lives in `i18n/app.json` (`key -> {id, en}`) and is
//!   looked up with [`t`] / [`tr`] or `tr.t("key")` in templates.
//! - The old reader's text is translated in the browser by `assets/i18n.js`
//!   with `i18n/reader.id.json`.
//!
//! The language comes from the `astra_lang` cookie. [`middleware`] puts it in a
//! task-local so handlers and error responses can use [`current`].

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use axum::extract::Request;
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;
use serde::Deserialize;

use crate::session::read_cookie;

pub const LANG_COOKIE: &str = "astra_lang";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Id,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Id => "id",
            Lang::En => "en",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "id" => Some(Lang::Id),
            "en" => Some(Lang::En),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    en: String,
}

static APP: LazyLock<HashMap<String, Entry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../i18n/app.json")).expect("i18n/app.json must be valid JSON")
});

/// Reader dictionary, served to the browser as-is.
pub const READER_ID: &str = include_str!("../i18n/reader.id.json");

/// Text for `key` in `lang`. Unknown keys log a warning and render as `⚠key`
/// (the tests make sure every used key exists).
pub fn t(lang: Lang, key: &str) -> &'static str {
    match APP.get(key) {
        Some(e) => match lang {
            Lang::Id => e.id.as_str(),
            Lang::En => e.en.as_str(),
        },
        None => {
            tracing::warn!("missing i18n key {key}");
            "⚠"
        }
    }
}

tokio::task_local! {
    static LANG: Lang;
}

/// Language of the request being handled (Indonesian outside a request).
pub fn current() -> Lang {
    LANG.try_with(|l| *l).unwrap_or(Lang::Id)
}

/// `t(current(), key)` as an owned string, with `{name}` placeholders filled in.
pub fn tr(key: &str) -> String {
    t(current(), key).to_owned()
}

pub fn tr_with(key: &str, args: &[(&str, &str)]) -> String {
    let mut s = tr(key);
    for (name, value) in args {
        s = s.replace(&format!("{{{name}}}"), value);
    }
    s
}

pub fn from_headers(headers: &HeaderMap) -> Lang {
    read_cookie(headers, LANG_COOKIE).and_then(|v| Lang::parse(&v)).unwrap_or(Lang::Id)
}

pub async fn middleware(req: Request, next: Next) -> Response {
    let lang = from_headers(req.headers());
    LANG.scope(lang, next.run(req)).await
}

/// Run `f` in `lang` instead of the request's own language.
pub async fn with_lang<F: std::future::Future>(lang: Lang, f: F) -> F::Output {
    LANG.scope(lang, f).await
}

/// All `prefix.*` entries for `lang`, for handing to browser scripts.
pub fn group(lang: Lang, prefix: &str) -> BTreeMap<&'static str, &'static str> {
    APP.iter()
        .filter(|(k, _)| k.starts_with(prefix))
        .map(|(k, e)| (k.as_str(), if lang == Lang::Id { e.id.as_str() } else { e.en.as_str() }))
        .collect()
}

/// Template helper: `{{ tr.t("key") }}`.
#[derive(Clone, Copy)]
pub struct Tr(pub Lang);

impl Tr {
    pub fn t(&self, key: &str) -> &'static str {
        t(self.0, key)
    }
    pub fn code(&self) -> &'static str {
        self.0.code()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_both_languages() {
        for (key, e) in APP.iter() {
            assert!(!e.id.trim().is_empty(), "{key}: empty id");
            assert!(!e.en.trim().is_empty(), "{key}: empty en");
        }
    }

    /// Every key referenced from Rust code, templates and astra.js must exist.
    #[test]
    fn every_used_key_exists() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        for dir in ["src", "templates", "assets"] {
            collect(&root.join(dir), &mut files);
        }
        let mut missing = Vec::new();
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            for marker in ["t(\"", "tr(\"", "tr_with(\"", "T('", "T(\""] {
                for (i, _) in text.match_indices(marker) {
                    // `expect("...")` also ends in `t("`; require a real call.
                    let before = text[..i].chars().next_back();
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let rest = &text[i + marker.len()..];
                    let end = rest.find(['"', '\'']).unwrap();
                    let key = &rest[..end];
                    let looks_like_key = key.contains('.')
                        && key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
                    if looks_like_key && !APP.contains_key(key) {
                        missing.push(format!("{key} ({})", file.display()));
                    }
                }
            }
        }
        assert!(missing.is_empty(), "missing i18n keys:\n{}", missing.join("\n"));
    }

    fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect(&p, out);
            } else if matches!(p.extension().and_then(|e| e.to_str()), Some("rs" | "html" | "js")) {
                out.push(p);
            }
        }
    }

    #[test]
    fn placeholders() {
        let s = LANG.sync_scope(Lang::En, || tr_with("admin.key_saved", &[("hint", "…1234")]));
        assert_eq!(s, "Saved (…1234)");
    }
}
