//! Discord OAuth2 (authorization code flow, `identify` scope) and a local
//! dev login for testing without a Discord application.

use axum::extract::{Query, State};
use axum::http::{header, HeaderMap};
use axum::response::{AppendHeaders, Html, IntoResponse, Redirect, Response};
use axum::Form;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::Deserialize;
use serde_json::Value;

use astra_db::{sessions, users};

use crate::error::{AppError, AppResult};
use crate::session::{clear_cookie, read_cookie, set_cookie, MaybeUser, OAUTH_STATE_COOKIE, SESSION_COOKIE};
use crate::state::AppState;
use crate::views::{render, Chrome, DevLoginPage, MessagePage};

const DISCORD_AUTHORIZE: &str = "https://discord.com/oauth2/authorize";
const DISCORD_TOKEN: &str = "https://discord.com/api/oauth2/token";
const DISCORD_ME: &str = "https://discord.com/api/users/@me";

fn redirect_uri(state: &AppState) -> String {
    format!("{}/auth/discord/callback", state.config.public_url)
}

/// Create a session for `user_id` and send the browser home.
async fn login_response(state: &AppState, user_id: i64, extra_cookie: Option<axum::http::HeaderValue>) -> AppResult<Response> {
    let token = sessions::create(&state.db, user_id).await?;
    let secure = state.config.secure_cookies();
    let session = set_cookie(SESSION_COOKIE, &token, sessions::SESSION_TTL_SECONDS, secure);
    let cookies: Vec<_> = std::iter::once(session).chain(extra_cookie).map(|v| (header::SET_COOKIE, v)).collect();
    Ok((AppendHeaders(cookies), Redirect::to("/")).into_response())
}

pub async fn discord_start(State(state): State<AppState>) -> AppResult<Response> {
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
    let cookie = set_cookie(OAUTH_STATE_COOKIE, &csrf, 600, state.config.secure_cookies());
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to(url.as_str())).into_response())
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
        Ok(render(&MessagePage { chrome: Chrome::new(&state, &user), title: "Login gagal".into(), message })?
            .into_response())
    };

    if let Some(err) = q.error {
        return fail(format!("Discord mengembalikan: {err}"));
    }
    let expected = read_cookie(&headers, OAUTH_STATE_COOKIE);
    if q.state.is_none() || q.state != expected {
        return fail("Sesi login kedaluwarsa atau tidak cocok. Coba login lagi.".into());
    }
    let Some(code) = q.code else { return fail("Discord tidak mengirim kode login.".into()) };

    let discord_err = |e: reqwest::Error| AppError::BadGateway(format!("Gagal menghubungi Discord: {e}"));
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
    let access_token = token
        .get("access_token")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::BadGateway("Discord tidak mengirim access token".into()))?;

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
    let id = me.get("id").and_then(Value::as_str).ok_or_else(|| AppError::BadGateway("profil Discord tanpa id".into()))?;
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
    login_response(&state, account.id, Some(clear_cookie(OAUTH_STATE_COOKIE, state.config.secure_cookies()))).await
}

pub async fn dev_form(State(state): State<AppState>, user: MaybeUser) -> AppResult<Html<String>> {
    if !state.config.dev_login {
        return Err(AppError::NotFound);
    }
    let admins: Vec<&str> =
        state.config.admin_discord_ids.iter().filter_map(|id| id.strip_prefix("dev:")).collect();
    render(&DevLoginPage {
        chrome: Chrome::new(&state, &user),
        admin_hint: if admins.is_empty() {
            String::new()
        } else {
            format!("Nama dengan akses admin: {}", admins.join(", "))
        },
    })
}

#[derive(Deserialize)]
pub struct DevLoginForm {
    name: String,
}

pub async fn dev_login(State(state): State<AppState>, Form(form): Form<DevLoginForm>) -> AppResult<Response> {
    if !state.config.dev_login {
        return Err(AppError::NotFound);
    }
    let name = form.name.trim();
    let valid = !name.is_empty()
        && name.len() <= 32
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !valid {
        return Err(AppError::BadRequest("Nama hanya boleh huruf, angka, _ dan - (maks. 32).".into()));
    }
    let account = users::upsert(&state.db, &format!("dev:{name}"), name, None).await?;
    login_response(&state, account.id, None).await
}

pub async fn logout(State(state): State<AppState>, headers: HeaderMap) -> AppResult<Response> {
    if let Some(token) = read_cookie(&headers, SESSION_COOKIE) {
        sessions::delete(&state.db, &token).await?;
    }
    let cookie = clear_cookie(SESSION_COOKIE, state.config.secure_cookies());
    Ok(([(header::SET_COOKIE, cookie)], Redirect::to("/")).into_response())
}
