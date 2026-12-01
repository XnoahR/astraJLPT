//! Guard for the public read-only API (PRD 012, `routes/public.rs`): answers
//! are cached for [`CACHE_SECONDS`] and each client may ask [`CLIENT_LIMIT`]
//! times a minute. Both live in memory only.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use serde_json::Value;

pub const CACHE_SECONDS: i64 = 60;
pub const CLIENT_LIMIT: u32 = 60;
const WINDOW_SECONDS: i64 = 60;
/// Above this many tracked clients, expired ones are dropped first.
const MAX_CLIENTS: usize = 10_000;

#[derive(Default)]
pub struct PublicApi {
    /// Cache key → (expiry, answer).
    cache: Mutex<HashMap<String, (i64, Arc<Value>)>>,
    /// Client → (requests in the window, when the window ends).
    hits: Mutex<HashMap<String, (u32, i64)>>,
}

impl PublicApi {
    /// Count a request; `Err(seconds)` tells the client when to try again.
    pub fn allow(&self, client: &str, now: i64) -> Result<(), i64> {
        let mut hits = self.hits.lock().expect("lock");
        if hits.len() > MAX_CLIENTS {
            hits.retain(|_, (_, until)| *until > now);
        }
        let entry = hits.entry(client.to_owned()).or_insert((0, now + WINDOW_SECONDS));
        if entry.1 <= now {
            *entry = (0, now + WINDOW_SECONDS);
        }
        if entry.0 >= CLIENT_LIMIT {
            return Err(entry.1 - now);
        }
        entry.0 += 1;
        Ok(())
    }

    pub fn cached(&self, key: &str, now: i64) -> Option<Arc<Value>> {
        self.cache.lock().expect("lock").get(key).filter(|(until, _)| *until > now).map(|(_, v)| v.clone())
    }

    pub fn store(&self, key: String, value: Value, now: i64) -> Arc<Value> {
        let value = Arc::new(value);
        let mut cache = self.cache.lock().expect("lock");
        cache.retain(|_, (until, _)| *until > now);
        cache.insert(key, (now + CACHE_SECONDS, value.clone()));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn limits_each_client_per_minute() {
        let api = PublicApi::default();
        for _ in 0..CLIENT_LIMIT {
            assert!(api.allow("a", 100).is_ok());
        }
        assert_eq!(api.allow("a", 110), Err(50), "blocked until the window ends");
        assert!(api.allow("b", 110).is_ok(), "other clients are not affected");
        assert!(api.allow("a", 160).is_ok(), "a new window starts");
    }

    #[test]
    fn cache_expires() {
        let api = PublicApi::default();
        api.store("k".into(), json!({"x": 1}), 0);
        assert_eq!(api.cached("k", CACHE_SECONDS - 1).unwrap()["x"], 1);
        assert!(api.cached("k", CACHE_SECONDS).is_none());
        assert!(api.cached("other", 0).is_none());
    }
}
