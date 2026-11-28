use axum::extract::Request;
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use tower_http::trace::TraceLayer;

use crate::i18n::{self, tr};
use crate::site;
use crate::state::AppState;

mod admin;
mod api;
mod auth;
mod home;
mod latihan;
pub mod jlpt;
mod me;

/// AstraRust routes. Everything else falls through to the astraJLPT reader
/// (`site::handler`), so AstraRust paths must not collide with reader files:
/// they live under `/_astra/`, `/auth/`, `/api/`, `/me/`, `/jlpt`, `/latihan` and `/admin`,
/// plus `/` itself (the home menu; the reader's catalog stays at `/index.html`).
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/_astra/astra.js", get(|| asset("text/javascript", site::ASTRA_JS.to_owned())))
        .route("/_astra/astra.css", get(|| asset("text/css", site::ASTRA_CSS.to_owned())))
        .route("/_astra/i18n.js", get(|| asset("text/javascript", site::I18N_JS.to_owned())))
        .route("/_astra/i18n/reader.id.js", get(|| asset("text/javascript", site::reader_dictionary_js())))
        .route("/_astra/progress.js", get(|| asset("text/javascript", site::PROGRESS_JS.to_owned())))
        .route("/_astra/exam.js", get(|| asset("text/javascript", site::EXAM_JS.to_owned())))
        .route("/auth/discord", get(auth::discord_start))
        .route("/auth/discord/callback", get(auth::discord_callback))
        .route("/auth/dev", get(auth::dev_form).post(auth::dev_login))
        .route("/auth/logout", post(auth::logout))
        .route("/api/lang", post(api::set_lang))
        .route("/api/progress/{unit}", post(api::save_progress))
        .route("/", get(home::page))
        .route("/me/progress", get(me::progress_page))
        .route("/jlpt", get(jlpt::home))
        .route("/jlpt/start", post(jlpt::start))
        .route("/jlpt/s/{id}", get(jlpt::take))
        .route("/jlpt/s/{id}/submit", post(jlpt::submit))
        .route("/jlpt/s/{id}/abandon", post(jlpt::abandon))
        .route("/jlpt/r/{id}", get(jlpt::result))
        .route("/jlpt/media/{*path}", get(jlpt::media_file))
        .route("/api/jlpt/{id}/answer", post(jlpt::answer))
        .route("/latihan", get(latihan::hub))
        .route("/latihan/media/{file}", get(latihan::media_file))
        .route("/latihan/{deck}", get(latihan::deck_page))
        .route("/latihan/{deck}/{level}/{lesson}", get(latihan::study))
        .route("/latihan/{deck}/{level}/{lesson}/kuis", get(latihan::quiz))
        .route("/api/latihan/answer", post(latihan::answer))
        .route("/_astra/practice.js", get(|| asset("text/javascript", site::PRACTICE_JS.to_owned())))
        .route("/_astra/img/{name}", get(image))
        .route("/admin", get(admin::page))
        .route("/admin/llm", post(admin::save))
        .route("/admin/llm/test", post(admin::test))
        .fallback(site::handler)
        .layer(middleware::from_fn(same_origin))
        .layer(middleware::from_fn(i18n::middleware))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Ayumu, the Philia Space mascot, in the practice pages.
async fn image(axum::extract::Path(name): axum::extract::Path<String>) -> Response {
    let bytes: &'static [u8] = match name.as_str() {
        "ayumu-think.webp" => include_bytes!("../../assets/img/ayumu-think.webp"),
        "ayumu-happy.webp" => include_bytes!("../../assets/img/ayumu-happy.webp"),
        "ayumu-pleasant.webp" => include_bytes!("../../assets/img/ayumu-pleasant.webp"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    ([(header::CONTENT_TYPE, "image/webp"), (header::CACHE_CONTROL, "public, max-age=604800")], bytes).into_response()
}

/// Embedded assets are versioned with `?v=`, so they can be cached for long.
async fn asset(content_type: &'static str, body: String) -> Response {
    (
        [
            (header::CONTENT_TYPE, format!("{content_type}; charset=utf-8")),
            (header::CACHE_CONTROL, "public, max-age=31536000, immutable".to_owned()),
        ],
        body,
    )
        .into_response()
}

/// Reject state-changing requests whose `Origin` is a different site.
async fn same_origin(req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }
    let headers = req.headers();
    if let (Some(origin), Some(host)) = (
        headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()),
        headers.get(header::HOST).and_then(|v| v.to_str().ok()),
    ) {
        let authority = origin.split_once("://").map(|(_, a)| a).unwrap_or(origin);
        if authority != host {
            return (StatusCode::FORBIDDEN, tr("err.cross_site")).into_response();
        }
    }
    next.run(req).await
}
