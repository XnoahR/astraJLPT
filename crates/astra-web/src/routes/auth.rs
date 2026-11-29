//! Discord OAuth2 (authorization code flow, `identify` scope), a local dev
//! login, and logout. Every flow returns the user to the page they came from
//! (`next`, restricted to same-site paths).

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{AppendHeaders, Html, IntoResponse, Redirect, Response};
use axum::Form;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;

use astra_db::users::{self, User};
use astra_db::sessions;

use crate::error::{AppError, AppResult};
use crate::i18n::{self, tr, tr_with, Lang, LANG_COOKIE};
use crate::routes::api::LANG_COOKIE_MAX_AGE;
use crate::session::{clear_cookie, read_cookie, set_cookie, MaybeUser, OAUTH_STATE_COOKIE, SESSION_COOKIE};
use crate::state::AppState;
use crate::views::{render, Chrome, DevLoginPage, MessagePage};

const DISCORD_AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const DISCORD_TOKEN: &str = "https://discord.com/api/oauth2/token";
const DISCORD_ME: &str = "https://discord.com/api/users/@me";
const NEXT_COOKIE: &str = "astra_next";

/// Only same-site absolute paths are allowed as redirect targets.
pub fn safe_next(next: Option<&str>) -> String {
    match next {
        Some(n)
            if n.starts_with('/')
                && !n.starts_with("//")
                && !n.contains('\\')
                && !n.chars().any(char::is_control)
                && n.len() <= 1024 =>
        {
            n.to_owned()
        }
        _ => "/".into(),
    }
}

fn redirect_uri(state: &AppState) -> String {
    format!("{}/auth/discord/callback", state.config.public_url)
}

/// Start a session, sync the language preference, and send the user to `next`.
async fn login_response(
    state: &AppState,
    headers: &HeaderMap,
    account: User,
    next: &str,
    extra: Vec<HeaderValue>,
) -> AppResult<Response> {
    if account.blocked_at.is_some() {
        tracing::info!("blocked account tried to log in: {} ({})", account.username, account.discord_id);
        let page = MessagePage { chrome: Chrome::new(state, &MaybeUser(None), "/"), title: tr("auth.blocked_title"), message: tr("auth.blocked") };
        let cookies: Vec<_> = extra.into_iter().map(|v| (header::SET_COOKIE, v)).collect();
        return Ok((StatusCode::FORBIDDEN, AppendHeaders(cookies), render(&page)?).into_response());
    }
    let secure = state.config.secure_cookies();
    let token = sessions::create(&state.db, account.id).await?;
    let mut cookies = vec![set_cookie(SESSION_COOKIE, &token, sessions::SESSION_TTL_SECONDS, secure)];

    // A saved account preference wins; otherwise remember what the visitor was using.
    match account.lang.as_deref().and_then(Lang::parse) {
        Some(saved) => cookies.push(set_cookie(LANG_COOKIE, saved.code(), LANG_COOKIE_MAX_AGE, secure)),
        None => users::set_lang(&state.db, account.id, i18n::from_headers(headers).code()).await?,
    }
    cookies.extend(extra);
    let cookies: Vec<_> = cookies.into_iter().map(|v| (header::SET_COOKIE, v)).collect();
    Ok((AppendHeaders(cookies), Redirect::to(next)).into_response())
}

#[derive(Deserialize)]
pub struct NextQuery {
    next: Option<String>,
}

pub async fn discord_start(State(state): State<AppState>, Query(q): Query<NextQuery>) -> AppResult<Response> {
    let oauth = state.config.discord_oauth.as_ref().ok_or(AppError::NotFound)?;
    let csrf = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 16]>());
    let redirect = redirect_uri(&state);
    let url = reqwest::Url::parse_with_params(
        DISCORD_AUTHORIZE,
        &[
            ("response_type", "code"),
            ("client_id", oauth.client_id.as_str()),
            ("scope", "identify"),
            ("redirect_uri", redirect.as_str()),
            ("state", csrf.as_str()),
            ("prompt", "none"),
        ],
    )?;
    let secure = state.config.secure_cookies();
    let next = URL_SAFE_NO_PAD.encode(safe_next(q.next.as_deref()));
    let cookies = AppendHeaders([
        (header::SET_COOKIE, set_cookie(OAUTH_STATE_COOKIE, &csrf, 600, secure)),
        (header::SET_COOKIE, set_cookie(NEXT_COOKIE, &next, 600, secure)),
    ]);
    Ok((cookies, Redirect::to(url.as_str())).into_response())
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

pub async fn discord_callback(
    State(state): State<AppState>,
    user: MaybeUser,
    headers: HeaderMap,
    Query(q): Query<CallbackQuery>,
) -> AppResult<Response> {
    let oauth = state.config.discord_oauth.as_ref().ok_or(AppError::NotFound)?;
    let fail = |message: String| -> AppResult<Response> {
        let page = MessagePage {
            chrome: Chrome::new(&state, &user, "/"),
            title: tr("login.failed"),
            message,
        };
        Ok(render(&page)?.into_response())
    };

    if let Some(err) = q.error {
        return fail(tr_with("login.discord_error", &[("error", &err)]));
    }
    if q.state.is_none() || q.state != read_cookie(&headers, OAUTH_STATE_COOKIE) {
        return fail(tr("login.state_mismatch"));
    }
    let Some(code) = q.code else { return fail(tr("login.no_code")) };

    let discord_err = |e: reqwest::Error| {
        tracing::warn!("discord oauth: {e}");
        AppError::BadRequest(tr("login.discord_unreachable"))
    };
    let redirect = redirect_uri(&state);
    let token: Value = state
        .http
        .post(DISCORD_TOKEN)
        .basic_auth(&oauth.client_id, Some(&oauth.client_secret))
        .form(&[("grant_type", "authorization_code"), ("code", code.as_str()), ("redirect_uri", redirect.as_str())])
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(discord_err)?
        .json()
        .await
        .map_err(discord_err)?;
    let Some(access_token) = token.get("access_token").and_then(Value::as_str) else {
        return fail(tr("login.no_code"));
    };

    let me: Value = state
        .http
        .get(DISCORD_ME)
        .bearer_auth(access_token)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(discord_err)?
        .json()
        .await
        .map_err(discord_err)?;
    let Some(id) = me.get("id").and_then(Value::as_str) else { return fail(tr("login.no_code")) };
    let name = me
        .get("global_name")
        .and_then(Value::as_str)
        .or_else(|| me.get("username").and_then(Value::as_str))
        .unwrap_or("discord-user");
    let avatar = me
        .get("avatar")
        .and_then(Value::as_str)
        .map(|hash| format!("https://cdn.discordapp.com/avatars/{id}/{hash}.png?size=64"));

    let account = users::upsert(&state.db, id, name, avatar.as_deref()).await?;
    tracing::info!("discord login: {} ({})", account.username, account.discord_id);

    let next = read_cookie(&headers, NEXT_COOKIE)
        .and_then(|v| URL_SAFE_NO_PAD.decode(v).ok())
        .and_then(|b| String::from_utf8(b).ok());
    let next = safe_next(next.as_deref());
    let secure = state.config.secure_cookies();
    let clear = vec![clear_cookie(OAUTH_STATE_COOKIE, secure), clear_cookie(NEXT_COOKIE, secure)];
    login_response(&state, &headers, account, &next, clear).await
}

pub async fn dev_form(
    State(state): State<AppState>,
    user: MaybeUser,
    Query(q): Query<NextQuery>,
) -> AppResult<Html<String>> {
    if !state.config.dev_login {
        return Err(AppError::NotFound);
    }
    let admins: Vec<&str> = state.config.admin_discord_ids.iter().filter_map(|id| id.strip_prefix("dev:")).collect();
    let next = safe_next(q.next.as_deref());
    render(&DevLoginPage {
        chrome: Chrome::new(&state, &user, &next),
        next,
        admin_hint: if admins.is_empty() {
            String::new()
        } else {
            tr_with("dev.admin_hint", &[("names", &admins.join(", "))])
        },
    })
}

#[derive(Deserialize)]
pub struct DevLoginForm {
    name: String,
    next: Option<String>,
}

pub async fn dev_login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<DevLoginForm>,
) -> AppResult<Response> {
    if !state.config.dev_login {
        return Err(AppError::NotFound);
    }
    let name = form.name.trim();
    let valid = !name.is_empty()
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return Err(AppError::BadRequest(tr("dev.invalid_name")));
    }
    let account = users::upsert(&state.db, &format!("dev:{name}"), name, None).await?;
    let next = safe_next(form.next.as_deref());
    login_response(&state, &headers, account, &next, Vec::new()).await
}

#[derive(Deserialize)]
pub struct LogoutForm {
    next: Option<String>,
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap, Form(form): Form<LogoutForm>) -> AppResult<Response> {
    if let Some(token) = read_cookie(&headers, SESSION_COOKIE) {
        sessions::delete(&state.db, &token).await?;
    }
    let cookie = clear_cookie(SESSION_COOKIE, state.config.secure_cookies());
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to(&safe_next(form.next.as_deref()))).into_response())
}

#[cfg(test)]
mod tests {
    use super::safe_next;

    #[test]
    fn next_is_same_site_only() {
        assert_eq!(safe_next(Some("/papers/N1_07_2010.html?x=1")), "/papers/N1_07_2010.html?x=1");
        for bad in ["https://evil.example", "//evil.example", "/\\evil", "papers/x", "/a\r\nSet-Cookie: x"] {
            assert_eq!(safe_next(Some(bad)), "/", "{bad:?}");
        }
        assert_eq!(safe_next(None), "/");
    }
}
