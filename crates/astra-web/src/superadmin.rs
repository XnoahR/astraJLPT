//! Superadmin console guard (PRD 010): the password login at `/admin/raychi`.
//!
//! - The password is checked against `ASTRA_SUPERADMIN_PASSWORD_HASH` (Argon2id);
//!   without a valid hash every console route answers 404.
//! - Sessions live in memory only (a restart logs the superadmin out). The
//!   cookie holds a random token; the map stores its SHA-256.
//! - Failed logins lock the client (5 tries) and, as a backstop against many
//!   addresses, the whole login (20 tries) for 15 minutes. Behind Caddy the
//!   client is the first `X-Forwarded-For` address, which Caddy sets itself.

use std::collections::HashMap;
use std::sync::Mutex;

use axum::http::HeaderMap;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sha2::{Digest, Sha256};

/// Where the console lives.
pub const BASE: &str = "/admin/raychi";
pub const COOKIE: &str = "astra_super";
pub const SESSION_SECONDS: i64 = 12 * 3600;
const CLIENT_TRIES: u32 = 5;
const GLOBAL_TRIES: u32 = 20;
const LOCK_SECONDS: i64 = 15 * 60;
const ALL: &str = "*";

#[derive(Default)]
pub struct Guard {
    /// SHA-256 of the session token → expiry (unix seconds).
    sessions: Mutex<HashMap<String, i64>>,
    /// Client (and [`ALL`]) → failed tries and when the count resets or the lock ends.
    failures: Mutex<HashMap<String, (u32, i64)>>,
}

fn digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

/// The address a login attempt comes from.
pub fn client(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "direct".into())
}

impl Guard {
    /// Seconds until `client` may try again, if it is locked out.
    pub fn locked_for(&self, client: &str, now: i64) -> Option<i64> {
        let failures = self.failures.lock().expect("lock");
        [client, ALL]
            .iter()
            .zip([CLIENT_TRIES, GLOBAL_TRIES])
            .filter_map(|(key, limit)| failures.get(*key).filter(|(n, until)| *n >= limit && *until > now).map(|(_, until)| until - now))
            .max()
    }

    pub fn record_failure(&self, client: &str, now: i64) {
        let mut failures = self.failures.lock().expect("lock");
        failures.retain(|_, (_, until)| *until > now);
        for key in [client, ALL] {
            let entry = failures.entry(key.to_owned()).or_insert((0, now + LOCK_SECONDS));
            entry.0 += 1;
            entry.1 = now + LOCK_SECONDS; // a lock (or the count) lasts 15 minutes after the last try
        }
    }

    pub fn clear_failures(&self, client: &str) {
        self.failures.lock().expect("lock").remove(client);
    }

    /// Start a session; returns the cookie token.
    pub fn start(&self, now: i64) -> String {
        let token = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
        let mut sessions = self.sessions.lock().expect("lock");
        sessions.retain(|_, expires| *expires > now);
        sessions.insert(digest(&token), now + SESSION_SECONDS);
        token
    }

    pub fn check(&self, token: &str, now: i64) -> bool {
        self.sessions.lock().expect("lock").get(&digest(token)).is_some_and(|expires| *expires > now)
    }

    pub fn end(&self, token: &str) {
        self.sessions.lock().expect("lock").remove(&digest(token));
    }
}

/// `Set-Cookie` for the console session: only sent to the console's paths,
/// never cross-site.
pub fn cookie(token: &str, max_age: i64, secure: bool) -> axum::http::HeaderValue {
    let secure = if secure { "; Secure" } else { "" };
    axum::http::HeaderValue::from_str(&format!("{COOKIE}={token}; Path={BASE}; HttpOnly; SameSite=Strict; Max-Age={max_age}{secure}"))
        .expect("URL-safe base64")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sessions_expire_and_end() {
        let g = Guard::default();
        let t = g.start(1000);
        assert!(g.check(&t, 1000 + SESSION_SECONDS - 1));
        assert!(!g.check(&t, 1000 + SESSION_SECONDS));
        assert!(!g.check("forged", 1000));
        g.end(&t);
        assert!(!g.check(&t, 1001));
    }

    #[test]
    fn locks_a_client_then_everyone() {
        let g = Guard::default();
        for _ in 0..CLIENT_TRIES - 1 {
            g.record_failure("1.1.1.1", 0);
        }
        assert_eq!(g.locked_for("1.1.1.1", 0), None);
        g.record_failure("1.1.1.1", 0);
        assert_eq!(g.locked_for("1.1.1.1", 10), Some(LOCK_SECONDS - 10));
        assert_eq!(g.locked_for("2.2.2.2", 10), None, "other clients may still try");
        assert_eq!(g.locked_for("1.1.1.1", LOCK_SECONDS), None, "the lock ends");

        // Many addresses: the global backstop.
        let g = Guard::default();
        for i in 0..GLOBAL_TRIES {
            g.record_failure(&format!("10.0.0.{i}"), 0);
        }
        assert!(g.locked_for("9.9.9.9", 1).is_some());
        // A success clears the client's own count, not the global one.
        let g = Guard::default();
        g.record_failure("1.1.1.1", 0);
        g.clear_failures("1.1.1.1");
        assert_eq!(g.failures.lock().unwrap().get("1.1.1.1"), None);
    }

    #[test]
    fn client_is_the_first_forwarded_address() {
        let mut h = HeaderMap::new();
        assert_eq!(client(&h), "direct");
        h.insert("x-forwarded-for", "203.0.113.7, 10.0.0.1".parse().unwrap());
        assert_eq!(client(&h), "203.0.113.7");
    }

    #[test]
    fn dotenv_keeps_a_single_quoted_hash() {
        // A PHC hash is full of `$`; in .env it must be single-quoted so dotenvy
        // does not expand it.
        let hash = astra_core::password::hash("pw").unwrap();
        let env = format!("ASTRA_SUPERADMIN_PASSWORD_HASH='{hash}'\n");
        let (_, value) = dotenvy::from_read_iter(env.as_bytes()).next().unwrap().unwrap();
        assert_eq!(value, hash);
        assert!(astra_core::password::verify("pw", &value));
    }
}
