use anyhow::Context;
use astra_db::{settings as kv, Db};

use crate::crypto::SecretBox;

pub const ANTHROPIC_DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const ANTHROPIC_DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// `""` means "do not send `output_config.effort`" (needed for models without effort support).
pub const EFFORTS: [&str; 6] = ["", "low", "medium", "high", "xhigh", "max"];

const KEY_PROVIDER: &str = "llm.provider";
const KEY_BASE_URL: &str = "llm.base_url";
const KEY_MODEL: &str = "llm.model";
const KEY_API_KEY: &str = "llm.api_key";
/// `provider|base_url` the key was entered for. A key is only ever sent to that
/// destination, so switching provider or base URL can't leak it elsewhere.
const KEY_API_KEY_SCOPE: &str = "llm.api_key_scope";

fn key_scope(provider: Provider, base_url: &str) -> String {
    format!("{}|{}", provider.as_str(), base_url.trim().trim_end_matches('/'))
}
const KEY_EFFORT: &str = "llm.effort";
const KEY_FALLBACKS: &str = "llm.fallbacks";
const KEY_MAX_TOKENS: &str = "llm.max_tokens";
const KEY_DAILY_LIMIT: &str = "llm.daily_limit";
const KEY_LANGUAGE: &str = "llm.language";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    Disabled,
    Anthropic,
    /// Any server speaking the OpenAI `/chat/completions` format
    /// (OpenAI, OpenRouter, Ollama, LM Studio, vLLM, ...).
    OpenAiCompatible,
}

impl Provider {
    pub const ALL: [Provider; 3] = [Provider::Disabled, Provider::Anthropic, Provider::OpenAiCompatible];

    pub fn as_str(self) -> &'static str {
        match self {
            Provider::Disabled => "disabled",
            Provider::Anthropic => "anthropic",
            Provider::OpenAiCompatible => "openai_compatible",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "anthropic" => Provider::Anthropic,
            "openai_compatible" => Provider::OpenAiCompatible,
            _ => Provider::Disabled,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Provider::Disabled => "Nonaktif",
            Provider::Anthropic => "Anthropic (Claude)",
            Provider::OpenAiCompatible => "OpenAI-compatible (OpenAI, OpenRouter, Ollama, ...)",
        }
    }
}

/// Why the saved configuration cannot be used. The web layer turns these into
/// localized messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotReady {
    #[error("AI is disabled")]
    Disabled,
    #[error("no API key for this provider")]
    MissingApiKey,
    #[error("no base URL")]
    MissingBaseUrl,
    #[error("no model")]
    MissingModel,
}

/// A rejected admin form value.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("base URL must start with http:// or https://")]
    BaseUrl,
    #[error("unknown effort value")]
    Effort,
    #[error("max_tokens must be between 256 and 128000")]
    MaxTokens,
    #[error("daily limit must be between 0 and 10000")]
    DailyLimit,
    #[error("language must be 1-40 characters")]
    Language,
    #[error(transparent)]
    Storage(#[from] anyhow::Error),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

/// Current LLM configuration. Not `Debug`, so the API key cannot end up in logs.
#[derive(Clone)]
pub struct LlmSettings {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    pub effort: String,
    pub fallbacks: bool,
    pub max_tokens: u32,
    /// Generated explanations per user per UTC day. Admins are exempt.
    pub daily_limit: i64,
    pub language: String,
    api_key: Option<String>,
    /// A stored key exists but could not be decrypted.
    pub key_unreadable: bool,
    /// A stored key exists but was entered for another provider or base URL,
    /// so it is not used.
    pub key_other_scope: bool,
}

impl Default for LlmSettings {
    fn default() -> Self {
        Self {
            provider: Provider::Disabled,
            base_url: String::new(),
            model: String::new(),
            effort: "medium".into(),
            fallbacks: true,
            max_tokens: 16_000,
            daily_limit: 20,
            language: "Bahasa Indonesia".into(),
            api_key: None,
            key_unreadable: false,
            key_other_scope: false,
        }
    }
}

impl LlmSettings {
    pub async fn load(db: &Db, secret: &SecretBox) -> anyhow::Result<Self> {
        let map = kv::get_prefix(db, "llm.").await?;
        let d = Self::default();
        let get = |k: &str| map.get(k).cloned();
        let provider = Provider::parse(get(KEY_PROVIDER).as_deref().unwrap_or_default());
        let base_url = get(KEY_BASE_URL).unwrap_or(d.base_url);
        let in_scope = map.get(KEY_API_KEY_SCOPE) == Some(&key_scope(provider, &base_url));
        let (api_key, key_unreadable, key_other_scope) = match map.get(KEY_API_KEY) {
            None => (None, false, false),
            Some(_) if !in_scope => (None, false, true),
            Some(enc) => match secret.decrypt(enc) {
                Ok(k) => (Some(k), false, false),
                Err(e) => {
                    tracing::warn!("LLM API key: {e:#}");
                    (None, true, false)
                }
            },
        };
        Ok(Self {
            provider,
            base_url,
            model: get(KEY_MODEL).unwrap_or(d.model),
            effort: get(KEY_EFFORT).unwrap_or(d.effort),
            fallbacks: get(KEY_FALLBACKS).map(|v| v == "1").unwrap_or(d.fallbacks),
            max_tokens: get(KEY_MAX_TOKENS).and_then(|v| v.parse().ok()).unwrap_or(d.max_tokens),
            daily_limit: get(KEY_DAILY_LIMIT).and_then(|v| v.parse().ok()).unwrap_or(d.daily_limit),
            language: get(KEY_LANGUAGE).unwrap_or(d.language),
            api_key,
            key_unreadable,
            key_other_scope,
        })
    }

    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref()
    }

    pub fn has_key(&self) -> bool {
        self.api_key.is_some()
    }

    /// `…wxyz`, safe to show in the admin page.
    pub fn key_hint(&self) -> Option<String> {
        let key = self.api_key.as_deref()?;
        let tail: String = key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        Some(if key.chars().count() > 8 { format!("…{tail}") } else { "…".into() })
    }

    pub fn model(&self) -> &str {
        match (self.provider, self.model.trim()) {
            (Provider::Anthropic, "") => ANTHROPIC_DEFAULT_MODEL,
            (_, m) => m,
        }
    }

    /// Why the configuration cannot be used yet, if it cannot.
    pub fn check_ready(&self) -> Result<(), NotReady> {
        match self.provider {
            Provider::Disabled => Err(NotReady::Disabled),
            Provider::Anthropic if self.api_key.is_none() => Err(NotReady::MissingApiKey),
            Provider::OpenAiCompatible if self.base_url.trim().is_empty() => Err(NotReady::MissingBaseUrl),
            Provider::OpenAiCompatible if self.model.trim().is_empty() => Err(NotReady::MissingModel),
            _ => Ok(()),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.check_ready().is_ok()
    }
}

/// Values submitted from the admin form.
pub struct SettingsUpdate {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    pub effort: String,
    pub fallbacks: bool,
    pub max_tokens: u32,
    pub daily_limit: i64,
    pub language: String,
    /// `Some` replaces the stored key; `None` keeps it.
    pub new_api_key: Option<String>,
    pub clear_api_key: bool,
}

pub async fn save(db: &Db, secret: &SecretBox, u: &SettingsUpdate) -> Result<(), SettingsError> {
    let base_url = u.base_url.trim().trim_end_matches('/');
    if !base_url.is_empty() && !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
        return Err(SettingsError::BaseUrl);
    }
    if !EFFORTS.contains(&u.effort.as_str()) {
        return Err(SettingsError::Effort);
    }
    if !(256..=128_000).contains(&u.max_tokens) {
        return Err(SettingsError::MaxTokens);
    }
    if !(0..=10_000).contains(&u.daily_limit) {
        return Err(SettingsError::DailyLimit);
    }
    let language = u.language.trim();
    if language.is_empty() || language.chars().count() > 40 {
        return Err(SettingsError::Language);
    }

    kv::set(db, KEY_PROVIDER, u.provider.as_str()).await?;
    kv::set(db, KEY_BASE_URL, base_url).await?;
    kv::set(db, KEY_MODEL, u.model.trim()).await?;
    kv::set(db, KEY_EFFORT, &u.effort).await?;
    kv::set(db, KEY_FALLBACKS, if u.fallbacks { "1" } else { "0" }).await?;
    kv::set(db, KEY_MAX_TOKENS, &u.max_tokens.to_string()).await?;
    kv::set(db, KEY_DAILY_LIMIT, &u.daily_limit.to_string()).await?;
    kv::set(db, KEY_LANGUAGE, language).await?;

    if u.clear_api_key {
        kv::delete(db, KEY_API_KEY).await?;
        kv::delete(db, KEY_API_KEY_SCOPE).await?;
    } else if let Some(key) = u.new_api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        kv::set(db, KEY_API_KEY, &secret.encrypt(key)).await.context("saving API key")?;
        kv::set(db, KEY_API_KEY_SCOPE, &key_scope(u.provider, base_url)).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(provider: Provider) -> SettingsUpdate {
        SettingsUpdate {
            provider,
            base_url: String::new(),
            model: String::new(),
            effort: "medium".into(),
            fallbacks: true,
            max_tokens: 16_000,
            daily_limit: 5,
            language: "Bahasa Indonesia".into(),
            new_api_key: Some("sk-ant-test-abcd1234".into()),
            clear_api_key: false,
        }
    }

    #[tokio::test]
    async fn key_is_encrypted_at_rest_and_kept_when_blank() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        save(&db, &secret, &update(Provider::Anthropic)).await.unwrap();

        let raw = kv::get_prefix(&db, "llm.api_key").await.unwrap();
        assert!(!raw["llm.api_key"].contains("sk-ant"), "stored encrypted");

        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.api_key(), Some("sk-ant-test-abcd1234"));
        assert_eq!(s.key_hint().as_deref(), Some("…1234"));
        assert_eq!(s.model(), ANTHROPIC_DEFAULT_MODEL);
        assert!(s.is_ready());

        let mut keep = update(Provider::Anthropic);
        keep.new_api_key = None;
        save(&db, &secret, &keep).await.unwrap();
        assert!(LlmSettings::load(&db, &secret).await.unwrap().has_key());

        let mut clear = keep;
        clear.clear_api_key = true;
        save(&db, &secret, &clear).await.unwrap();
        assert!(!LlmSettings::load(&db, &secret).await.unwrap().is_ready());
    }

    #[tokio::test]
    async fn key_is_not_sent_to_another_provider_or_base_url() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        save(&db, &secret, &update(Provider::Anthropic)).await.unwrap();

        let mut switched = update(Provider::OpenAiCompatible);
        switched.base_url = "https://openrouter.ai/api/v1".into();
        switched.model = "some/model".into();
        switched.new_api_key = None;
        save(&db, &secret, &switched).await.unwrap();
        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.api_key(), None, "Anthropic key must not follow the switch");
        assert!(s.key_other_scope);

        switched.base_url = "https://elsewhere.example/v1".into();
        switched.new_api_key = Some("sk-or-1".into());
        save(&db, &secret, &switched).await.unwrap();
        switched.base_url = "https://attacker.example/v1".into();
        switched.new_api_key = None;
        save(&db, &secret, &switched).await.unwrap();
        assert_eq!(LlmSettings::load(&db, &secret).await.unwrap().api_key(), None, "base URL change drops the key");
    }

    #[tokio::test]
    async fn rejects_bad_values() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        let mut u = update(Provider::OpenAiCompatible);
        u.base_url = "ftp://example".into();
        assert!(save(&db, &secret, &u).await.is_err());
        u.base_url = "http://localhost:11434/v1".into();
        u.effort = "ultra".into();
        assert!(save(&db, &secret, &u).await.is_err());
    }
}
