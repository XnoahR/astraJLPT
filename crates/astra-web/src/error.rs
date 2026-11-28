use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// Errors become a plain-text body with a matching status, which both the
/// pages and `static/play.js` can show directly.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict(String),
    TooManyRequests(String),
    Unavailable(String),
    BadGateway(String),
    Internal(anyhow::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl<E: Into<anyhow::Error>> From<E> for AppError {
    fn from(e: E) -> Self {
        AppError::Internal(e.into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "Silakan login dulu.".into()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "Kamu tidak punya akses ke halaman ini.".into()),
            AppError::NotFound => (StatusCode::NOT_FOUND, "Tidak ditemukan.".into()),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m),
            AppError::TooManyRequests(m) => (StatusCode::TOO_MANY_REQUESTS, m),
            AppError::Unavailable(m) => (StatusCode::SERVICE_UNAVAILABLE, m),
            AppError::BadGateway(m) => (StatusCode::BAD_GATEWAY, m),
            AppError::Internal(e) => {
                tracing::error!("{e:#}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Terjadi kesalahan di server.".into())
            }
        };
        (status, message).into_response()
    }
}
