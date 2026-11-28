//! Serves the astraJLPT reader (`<editorial root>/astraJLPT/`) at `/`.
//!
//! Files are read from the editorial checkout and never modified on disk.
//! HTML responses get a small snippet before `</head>`: the AstraRust config,
//! the account widget, and (for Indonesian) the UI translation engine.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::LazyLock;

use axum::body::{to_bytes, Body};
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};
use tower::ServiceExt;

use crate::i18n::{self, Lang};
use crate::session::MaybeUser;
use crate::state::AppState;

const MAX_HTML_BYTES: usize = 32 * 1024 * 1024;

pub const ASTRA_JS: &str = include_str!("../assets/astra.js");
pub const ASTRA_CSS: &str = include_str!("../assets/astra.css");
pub const I18N_JS: &str = include_str!("../assets/i18n.js");
pub const PROGRESS_JS: &str = include_str!("../assets/progress.js");
pub const PHILIA_THEME_JS: &str = include_str!("../assets/philia-theme.js");
pub const EXAM_JS: &str = include_str!("../assets/exam.js");
pub const PRACTICE_JS: &str = include_str!("../assets/practice.js");

/// Cache-busting token for the embedded assets.
/// Version token for `?v=` on embedded assets.
pub static ASSET_VERSION: LazyLock<String> = LazyLock::new(|| {
    let mut h = DefaultHasher::new();
    (ASTRA_JS, ASTRA_CSS, I18N_JS, PROGRESS_JS, EXAM_JS, PRACTICE_JS, PHILIA_THEME_JS, i18n::READER_ID).hash(&mut h);
    format!("{:012x}", h.finish() & 0xffff_ffff_ffff)
});

/// Public URL of the media bucket (`ASTRA_MEDIA_URL`), set once at startup.
static MEDIA_BASE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

pub fn set_media_base(url: Option<String>) {
    let _ = MEDIA_BASE.set(url);
}

pub fn media_base() -> Option<&'static str> {
    MEDIA_BASE.get().and_then(|b| b.as_deref())
}

/// URL of a media file: `prefix` is `deck` (practice cards) or `bank` (JLPT mode).
/// With a bucket configured it is the bucket URL, otherwise the local route.
pub fn media_url(prefix: &str, path: &str) -> String {
    media_url_with(media_base(), prefix, path)
}

pub fn media_url_with(base: Option<&str>, prefix: &str, path: &str) -> String {
    let mut encoded = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"._-~/".contains(&b) {
            encoded.push(b as char);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    match base {
        Some(base) => format!("{base}/{prefix}/{encoded}"),
        None if prefix == "deck" => format!("/latihan/media/{encoded}"),
        None => format!("/jlpt/media/{encoded}"),
    }
}

/// Fallback handler: every path that is not an AstraRust route.
pub async fn handler(State(state): State<AppState>, user: MaybeUser, mut req: Request) -> Response {
    let html_like = looks_like_html(req.uri().path());
    if html_like {
        // The injected snippet depends on the visitor, so never answer HTML with 304.
        let headers = req.headers_mut();
        headers.remove(header::IF_NONE_MATCH);
        headers.remove(header::IF_MODIFIED_SINCE);
        headers.remove(header::RANGE);
    }
    let path_and_query = req.uri().path_and_query().map(|p| p.as_str().to_owned()).unwrap_or_else(|| "/".into());

    let response = match state.site.clone().oneshot(req).await {
        Ok(r) => r.map(Body::new),
        Err(never) => match never {},
    };
    let is_html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    if !is_html || response.status() != StatusCode::OK {
        return response;
    }

    let (mut parts, body) = response.into_parts();
    let bytes = match to_bytes(body, MAX_HTML_BYTES).await {
        Ok(b) => b,
        Err(e) => {
            tracing::error!("reading {path_and_query}: {e}");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };
    let html = String::from_utf8_lossy(&bytes);
    let progress = match paper_unit(&path_and_query) {
        Some(unit) => progress_config(&state, &user, unit).await,
        None => None,
    };
    let page = inject(&html, &snippet(&state, &user, i18n::current(), &path_and_query, true, progress));

    parts.headers.remove(header::ETAG);
    parts.headers.remove(header::LAST_MODIFIED);
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache, private"));
    Response::from_parts(parts, Body::from(page))
}

/// `/papers/<unit>.html` -> `<unit>`.
fn paper_unit(path_and_query: &str) -> Option<&str> {
    let path = path_and_query.split(['?', '#']).next()?;
    path.strip_prefix("/papers/")?.strip_suffix(".html").filter(|u| !u.contains('/'))
}

/// What progress.js needs: the storage key and the server's copy, for logged-in users.
async fn progress_config(state: &AppState, user: &MaybeUser, unit: &str) -> Option<Value> {
    let account = user.0.as_ref()?;
    let reader_unit = state.reader.get(unit)?;
    let saved = match astra_db::progress::get(&state.db, account.user.id, &reader_unit.unit).await {
        Ok(row) => row,
        Err(e) => {
            tracing::error!("loading progress for {unit}: {e}");
            return None; // without the server copy, syncing could overwrite newer data
        }
    };
    let parse = |s: &Option<String>| s.as_deref().and_then(|s| serde_json::from_str::<Value>(s).ok()).unwrap_or(Value::Null);
    Some(json!({
        "unit": reader_unit.unit,
        "storage": reader_unit.storage_unit,
        "server": saved.map(|p| json!({
            "paper": parse(&p.paper_json),
            "timer": parse(&p.timer_json),
            "updatedAt": p.updated_at,
        })),
    }))
}

fn looks_like_html(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or_default();
    last.is_empty() || last.ends_with(".html") || !last.contains('.')
}

/// Insert `snippet` right before `</head>` (or at the start if there is none).
pub fn inject(html: &str, snippet: &str) -> String {
    let at = find_ci(html, "</head>").unwrap_or(0);
    let mut out = String::with_capacity(html.len() + snippet.len());
    out.push_str(&html[..at]);
    out.push_str(snippet);
    out.push_str(&html[at..]);
    out
}

fn find_ci(haystack: &str, needle: &str) -> Option<usize> {
    haystack.as_bytes().windows(needle.len()).position(|w| w.eq_ignore_ascii_case(needle.as_bytes()))
}

/// The `<head>` additions shared by reader pages and AstraRust's own pages.
/// `translate_reader` loads the reader translation (only needed on reader pages).
pub fn snippet(
    state: &AppState,
    user: &MaybeUser,
    lang: Lang,
    next: &str,
    translate_reader: bool,
    progress: Option<Value>,
) -> String {
    let v = ASSET_VERSION.as_str();
    let has_progress = progress.is_some();
    let config = json!({
        "progress": progress,
        "lang": lang.code(),
        "next": next,
        "user": user.0.as_ref().map(|u| json!({
            "id": u.user.id,
            "name": u.user.username,
            "avatar": u.user.avatar_url,
            "admin": u.is_admin,
        })),
        "login": {
            "discord": state.config.discord_oauth.is_some(),
            "dev": state.config.dev_login,
        },
        "t": i18n::group(lang, "widget."),
    });
    // `</` must not appear inside an inline script.
    let config = config.to_string().replace("</", "<\\/");

    let mut out = format!(
        "<link rel=\"stylesheet\" href=\"/_astra/astra.css?v={v}\">\
         <script>window.AstraRust={config};</script>\
         <script src=\"/_astra/philia-theme.js?v={v}\"></script>"
    );
    if has_progress {
        // Synchronous on purpose: it must run before the reader's app.js.
        out.push_str(&format!("<script src=\"/_astra/progress.js?v={v}\"></script>"));
    }
    if translate_reader && lang == Lang::Id {
        out.push_str(&format!(
            "<script src=\"/_astra/i18n.js?v={v}\"></script>\
             <script src=\"/_astra/i18n/reader.id.js?v={v}\"></script>"
        ));
    }
    out.push_str(&format!("<script src=\"/_astra/astra.js?v={v}\" defer></script>"));
    out
}

/// `/_astra/i18n/reader.id.js`: starts the engine with the Indonesian dictionary.
pub fn reader_dictionary_js() -> String {
    format!("AstraI18n.start({});", i18n::READER_ID)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_urls() {
        assert_eq!(media_url_with(None, "deck", "nade_1.webp"), "/latihan/media/nade_1.webp");
        assert_eq!(media_url_with(None, "bank", "audio/a b.mp3"), "/jlpt/media/audio/a%20b.mp3");
        assert_eq!(media_url_with(Some("https://m.example"), "deck", "x.mp3"), "https://m.example/deck/x.mp3");
        assert_eq!(media_url_with(Some("https://m.example"), "bank", "images/q 1.gif"), "https://m.example/bank/images/q%201.gif");
    }

    #[test]
    fn injects_before_head_end() {
        let out = inject("<html><HEAD><title>x</title></HEAD><body></body></html>", "<!--s-->");
        assert_eq!(out, "<html><HEAD><title>x</title><!--s--></HEAD><body></body></html>");
        assert_eq!(inject("<p>no head</p>", "<!--s-->"), "<!--s--><p>no head</p>");
    }

    #[test]
    fn paper_units_from_paths() {
        assert_eq!(paper_unit("/papers/N4_workbook_2018.html"), Some("N4_workbook_2018"));
        assert_eq!(paper_unit("/papers/N4_workbook_2018.html?x=1"), Some("N4_workbook_2018"));
        assert_eq!(paper_unit("/levels/N4.html"), None);
        assert_eq!(paper_unit("/papers/a/b.html"), None);
    }

    #[test]
    fn html_paths() {
        for p in ["/", "/index.html", "/papers/N1_07_2010.html", "/levels/"] {
            assert!(looks_like_html(p), "{p}");
        }
        for p in ["/assets/app.js", "/assets/pdfs/N1_07_2010.pdf", "/assets/site.css"] {
            assert!(!looks_like_html(p), "{p}");
        }
    }
}
