use axum::extract::{Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;

use crate::state::AppState;

mod admin;
mod api;
mod auth;
mod pages;

pub fn router(state: AppState) -> Router {
    let site_dir = state.config.editorial_root.join("astraJLPT");

    Router::new()
        .route("/", get(pages::index))
        .route("/units/{unit}", get(pages::unit))
        .route("/leaderboard", get(pages::global_leaderboard))
        .route("/leaderboard/{unit}", get(pages::unit_leaderboard))
        .route("/u/{id}", get(pages::profile))
        .route("/auth/discord", get(auth::discord_start))
        .route("/auth/discord/callback", get(auth::discord_callback))
        .route("/auth/dev", get(auth::dev_form).post(auth::dev_login))
        .route("/auth/logout", post(auth::logout))
        .route("/api/attempts", post(api::start_attempt))
        .route("/api/attempts/{id}/submit", post(api::submit_attempt))
        .route("/api/attempts/{id}/explain", post(api::explain))
        .route("/api/grade", post(api::grade_guest))
        .route("/api/leaderboard", get(api::leaderboard))
        .route("/admin", get(admin::page))
        .route("/admin/llm", post(admin::save))
        .route("/admin/llm/test", post(admin::test))
        .route("/static/app.css", get(app_css))
        .route("/static/play.js", get(play_js))
        // The original static reader and PDFs, for comparison and printing.
        .nest_service("/site", ServeDir::new(site_dir))
        .layer(middleware::from_fn(same_origin))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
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
            return (StatusCode::FORBIDDEN, "Permintaan lintas situs ditolak.").into_response();
        }
    }
    next.run(req).await
}

async fn app_css(State(_): State<AppState>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/css; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")],
        include_str!("../../static/app.css"),
    )
}

async fn play_js(State(_): State<AppState>) -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")],
        include_str!("../../static/play.js"),
    )
}
