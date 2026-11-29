//! Cookie session handling and the user extractors.
//!
//! The session cookie holds a random token; the database stores only its hash.
//! Cookies are `HttpOnly` and `SameSite=Lax`, and `routes::same_origin` rejects
//! cross-origin POSTs, which together cover CSRF for this app.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue};

use astra_db::users::User;

use crate::error::AppError;
use crate::state::AppState;

pub const SESSION_COOKIE: &str = "astra_session";
pub const OAUTH_STATE_COOKIE: &str = "astra_oauth_state";

pub fn read_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_owned())
}

pub fn set_cookie(name: &str, value: &str, max_age: i64, secure: bool) -> HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("{name}={value}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"))
        .expect("cookie values are URL-safe base64")
}

pub fn clear_cookie(name: &str, secure: bool) -> HeaderValue {
    set_cookie(name, "", 0, secure)
}

#[derive(Clone, Debug)]
pub struct CurrentUser {
    pub user: User,
    pub is_admin: bool,
}

/// The logged-in user, if any. Never rejects.
pub struct MaybeUser(pub Option<CurrentUser>);

impl FromRequestParts<AppState> for MaybeUser {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let Some(token) = read_cookie(&parts.headers, SESSION_COOKIE) else {
            return Ok(MaybeUser(None));
        };
        let user = match astra_db::sessions::user_for_token(&state.db, &token).await {
            Ok(u) => u,
            Err(e) => {
                tracing::error!("session lookup: {e}");
                None
            }
        };
        Ok(MaybeUser(user.map(|user| CurrentUser {
            is_admin: user.role == "admin" || state.config.is_admin(&user.discord_id),
            user,
        })))
    }
}

/// Rejects with 401 when nobody is logged in.
pub struct RequireUser(pub CurrentUser);

impl FromRequestParts<AppState> for RequireUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let MaybeUser(user) = MaybeUser::from_request_parts(parts, state).await.unwrap_or(MaybeUser(None));
        user.map(RequireUser).ok_or(AppError::Unauthorized)
    }
}

/// Rejects with 401/403 unless the user is an admin: role `admin` (set in the
/// superadmin console) or a Discord id in `ASTRA_ADMIN_DISCORD_IDS`.
pub struct RequireAdmin(pub CurrentUser);

impl FromRequestParts<AppState> for RequireAdmin {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let RequireUser(user) = RequireUser::from_request_parts(parts, state).await?;
        if user.is_admin {
            Ok(RequireAdmin(user))
        } else {
            Err(AppError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cookie_among_others() {
        let mut h = HeaderMap::new();
        h.insert(header::COOKIE, HeaderValue::from_static("a=1; astra_session=tok-123; b=2"));
        assert_eq!(read_cookie(&h, SESSION_COOKIE).as_deref(), Some("tok-123"));
        assert_eq!(read_cookie(&h, "missing"), None);
    }
}
