use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::i18n::tr;

/// Errors become a plain-text body with a matching status. Messages carried
/// in variants are already localized (build them with `i18n::tr`); the fixed
/// ones are localized here, inside the request's language scope.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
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
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, tr("err.unauthorized")),
            AppError::Forbidden => (StatusCode::FORBIDDEN, tr("err.forbidden")),
            AppError::NotFound => (StatusCode::NOT_FOUND, tr("err.not_found")),
            AppError::Internal(e) => {
                tracing::error!("{e:#}");
                (StatusCode::INTERNAL_SERVER_ERROR, tr("err.internal"))
            }
        };
        (status, message).into_response()
    }
}
