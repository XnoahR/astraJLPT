//! LLM configuration: an ordered list of provider profiles (the first ready
//! one answers; the rest are fallbacks) and a few global limits.
//!
//! Stored in the `settings` table: `llm.profiles` (JSON, no secrets),
//! `llm.key.<id>` (API key encrypted with [`SecretBox`]) and
//! `llm.keyscope.<id>` (`format|base_url` the key was entered for: a key is
//! only ever sent there, so editing a profile's URL can't leak it).

use std::collections::HashMap;

use anyhow::Context;
use astra_db::{settings as kv, Db};
use serde::{Deserialize, Serialize};

use crate::crypto::SecretBox;
use crate::presets::{self, Preset};

pub const ANTHROPIC_DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const ANTHROPIC_DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
/// `""` means "do not send `output_config.effort`" (needed for models without effort support).
pub const EFFORTS: [&str; 6] = ["", "low", "medium", "high", "xhigh", "max"];
/// Most profiles kept.
pub const MAX_PROFILES: usize = 12;

const KEY_PROFILES: &str = "llm.profiles";
const KEY_MAX_TOKENS: &str = "llm.max_tokens";
const KEY_DAILY_LIMIT: &str = "llm.daily_limit";
const KEY_LANGUAGE: &str = "llm.language";
// Single-provider settings from before profiles; migrated on first load.
const OLD_PROVIDER: &str = "llm.provider";
const OLD_BASE_URL: &str = "llm.base_url";
const OLD_MODEL: &str = "llm.model";
const OLD_API_KEY: &str = "llm.api_key";
const OLD_API_KEY_SCOPE: &str = "llm.api_key_scope";
const OLD_EFFORT: &str = "llm.effort";
const OLD_FALLBACKS: &str = "llm.fallbacks";

fn key_name(id: &str) -> String {
    format!("llm.key.{id}")
}
fn scope_name(id: &str) -> String {
    format!("llm.keyscope.{id}")
}

/// Wire format spoken by a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Anthropic Messages: `POST {base}/v1/messages`.
    Anthropic,
    /// OpenAI Chat Completions: `POST {base}/chat/completions`.
    OpenaiChat,
    /// OpenAI Responses: `POST {base}/responses`.
    OpenaiResponses,
}

impl Format {
    pub const ALL: [Format; 3] = [Format::Anthropic, Format::OpenaiChat, Format::OpenaiResponses];

    pub fn as_str(self) -> &'static str {
        match self {
            Format::Anthropic => "anthropic",
            Format::OpenaiChat => "openai_chat",
            Format::OpenaiResponses => "openai_responses",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.as_str() == s)
    }
}

/// One provider. Not `Debug`-printable with its key: the key lives apart.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Preset it was made from (`custom` for none).
    pub preset: String,
    pub format: Format,
    pub base_url: String,
    pub model: String,
    /// Extra request headers (`name`, `value`), e.g. for gateways.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// Anthropic only: `output_config.effort` (`""` = not sent).
    #[serde(default)]
    pub effort: String,
    /// Anthropic only: server-side fallback model on refusals.
    #[serde(default)]
    pub server_fallbacks: bool,
    pub enabled: bool,
}

impl Profile {
    pub fn preset(&self) -> Option<&'static Preset> {
        presets::get(&self.preset)
    }

    /// Base URL with the provider default filled in.
    pub fn base_url(&self) -> String {
        match (self.base_url.trim().trim_end_matches('/'), self.format) {
            ("", Format::Anthropic) => ANTHROPIC_DEFAULT_BASE_URL.to_owned(),
            (b, _) => b.to_owned(),
        }
    }

    pub fn model(&self) -> &str {
        match (self.format, self.model.trim()) {
            (Format::Anthropic, "") if self.preset == "anthropic" => ANTHROPIC_DEFAULT_MODEL,
            (_, m) => m,
        }
    }

    fn scope(&self) -> String {
        format!("{}|{}", self.format.as_str(), self.base_url())
    }

    /// Whether this profile can be used without a key (local servers).
    pub fn key_optional(&self) -> bool {
        self.preset().is_some_and(|p| !p.needs_key) || self.base_url().starts_with("http://localhost") || self.base_url().starts_with("http://127.")
    }
}

/// Why a profile (or the whole configuration) cannot be used. The web layer
/// turns these into localized messages.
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
    #[error("name must be 1-40 characters")]
    Name,
    #[error("a header line is not `Name: value`")]
    Header,
    #[error("too many profiles")]
    TooMany,
    #[error("no such profile")]
    NotFound,
    #[error(transparent)]
    Storage(#[from] anyhow::Error),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

/// A profile with its key, ready to call. Not `Debug`, so the key can't reach logs.
#[derive(Clone)]
pub struct ProfileWithKey {
    pub profile: Profile,
    api_key: Option<String>,
    /// A stored key exists but could not be decrypted.
    pub key_unreadable: bool,
    /// A stored key exists but was entered for another format or base URL.
    pub key_other_scope: bool,
}

impl ProfileWithKey {
    pub fn new(profile: Profile, api_key: Option<String>) -> Self {
        Self { profile, api_key, key_unreadable: false, key_other_scope: false }
    }

    pub fn api_key(&self) -> Option<&str> {
        self.api_key.as_deref()
    }

    /// `…wxyz`, safe to show in the admin page.
    pub fn key_hint(&self) -> Option<String> {
        let key = self.api_key.as_deref()?;
        let tail: String = key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
        Some(if key.chars().count() > 8 { format!("…{tail}") } else { "…".into() })
    }

    pub fn check_ready(&self) -> Result<(), NotReady> {
        let p = &self.profile;
        if !p.enabled {
            return Err(NotReady::Disabled);
        }
        if p.base_url().is_empty() {
            return Err(NotReady::MissingBaseUrl);
        }
        if p.model().is_empty() {
            return Err(NotReady::MissingModel);
        }
        if self.api_key.is_none() && !p.key_optional() {
            return Err(NotReady::MissingApiKey);
        }
        Ok(())
    }

    pub fn is_ready(&self) -> bool {
        self.check_ready().is_ok()
    }
}

/// The whole LLM configuration. Not `Debug` (holds keys).
#[derive(Clone)]
pub struct LlmSettings {
    /// In fallback order.
    pub profiles: Vec<ProfileWithKey>,
    pub max_tokens: u32,
    /// Generated explanations per user per UTC day. Admins are exempt.
    pub daily_limit: i64,
    pub language: String,
}

impl Default for LlmSettings {
    fn default() -> Self {
        Self { profiles: vec![], max_tokens: 16_000, daily_limit: 20, language: "Bahasa Indonesia".into() }
    }
}

fn decrypt_key(map: &HashMap<String, String>, secret: &SecretBox, p: &Profile) -> (Option<String>, bool, bool) {
    match map.get(&key_name(&p.id)) {
        None => (None, false, false),
        Some(_) if map.get(&scope_name(&p.id)) != Some(&p.scope()) => (None, false, true),
        Some(enc) => match secret.decrypt(enc) {
            Ok(k) => (Some(k), false, false),
            Err(e) => {
                tracing::warn!("LLM API key of profile {}: {e:#}", p.id);
                (None, true, false)
            }
        },
    }
}

impl LlmSettings {
    pub async fn load(db: &Db, secret: &SecretBox) -> anyhow::Result<Self> {
        migrate_single_provider(db).await?;
        let map = kv::get_prefix(db, "llm.").await?;
        let d = Self::default();
        let profiles: Vec<Profile> = match map.get(KEY_PROFILES) {
            Some(json) => serde_json::from_str(json).context("llm.profiles")?,
            None => vec![],
        };
        Ok(Self {
            profiles: profiles
                .into_iter()
                .map(|p| {
                    let (api_key, key_unreadable, key_other_scope) = decrypt_key(&map, secret, &p);
                    ProfileWithKey { profile: p, api_key, key_unreadable, key_other_scope }
                })
                .collect(),
            max_tokens: map.get(KEY_MAX_TOKENS).and_then(|v| v.parse().ok()).unwrap_or(d.max_tokens),
            daily_limit: map.get(KEY_DAILY_LIMIT).and_then(|v| v.parse().ok()).unwrap_or(d.daily_limit),
            language: map.get(KEY_LANGUAGE).cloned().unwrap_or(d.language),
        })
    }

    /// Ready profiles, in the order they are tried.
    pub fn chain(&self) -> impl Iterator<Item = &ProfileWithKey> {
        self.profiles.iter().filter(|p| p.is_ready())
    }

    pub fn get(&self, id: &str) -> Option<&ProfileWithKey> {
        self.profiles.iter().find(|p| p.profile.id == id)
    }

    /// Why nothing can answer, if nothing can.
    pub fn check_ready(&self) -> Result<(), NotReady> {
        if self.chain().next().is_some() {
            return Ok(());
        }
        // the most useful reason: the first enabled profile's problem
        match self.profiles.iter().find(|p| p.profile.enabled) {
            Some(p) => p.check_ready(),
            None => Err(NotReady::Disabled),
        }
    }

    pub fn is_ready(&self) -> bool {
        self.check_ready().is_ok()
    }
}

/// Global limits from the admin form.
pub struct GlobalUpdate {
    pub max_tokens: u32,
    pub daily_limit: i64,
    pub language: String,
}

pub async fn save_global(db: &Db, u: &GlobalUpdate) -> Result<(), SettingsError> {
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
    kv::set(db, KEY_MAX_TOKENS, &u.max_tokens.to_string()).await?;
    kv::set(db, KEY_DAILY_LIMIT, &u.daily_limit.to_string()).await?;
    kv::set(db, KEY_LANGUAGE, language).await?;
    Ok(())
}

/// `Name: value` lines → headers. Hop-by-hop and auth headers are refused:
/// keys go in the key field, where they are encrypted.
pub fn parse_headers(text: &str) -> Result<Vec<(String, String)>, SettingsError> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':').ok_or(SettingsError::Header)?;
        let name = name.trim();
        let ok_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        let reserved = ["authorization", "x-api-key", "host", "content-length", "content-type"].contains(&name.to_ascii_lowercase().as_str());
        if !ok_name || reserved || value.contains(['\r', '\n']) {
            return Err(SettingsError::Header);
        }
        out.push((name.to_owned(), value.trim().to_owned()));
    }
    Ok(out)
}

/// A profile from the admin form; `id` empty creates one.
pub struct ProfileUpdate {
    pub id: String,
    pub name: String,
    pub preset: String,
    pub format: Format,
    pub base_url: String,
    pub model: String,
    pub headers: Vec<(String, String)>,
    pub effort: String,
    pub server_fallbacks: bool,
    pub enabled: bool,
    /// `Some` replaces the stored key; `None` keeps it.
    pub new_api_key: Option<String>,
    pub clear_api_key: bool,
}

async fn stored_profiles(db: &Db) -> anyhow::Result<Vec<Profile>> {
    let map = kv::get_prefix(db, KEY_PROFILES).await?;
    Ok(match map.get(KEY_PROFILES) {
        Some(json) => serde_json::from_str(json).context("llm.profiles")?,
        None => vec![],
    })
}

async fn store_profiles(db: &Db, profiles: &[Profile]) -> Result<(), SettingsError> {
    kv::set(db, KEY_PROFILES, &serde_json::to_string(profiles).context("profiles json")?).await?;
    Ok(())
}

fn new_id() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..8).map(|_| char::from(b"abcdefghijklmnopqrstuvwxyz0123456789"[rng.gen_range(0..36)])).collect()
}

/// Creates or updates a profile. Returns its id.
pub async fn save_profile(db: &Db, secret: &SecretBox, u: &ProfileUpdate) -> Result<String, SettingsError> {
    let base_url = u.base_url.trim().trim_end_matches('/');
    if !base_url.is_empty() && !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
        return Err(SettingsError::BaseUrl);
    }
    if !EFFORTS.contains(&u.effort.as_str()) {
        return Err(SettingsError::Effort);
    }
    let name = u.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(SettingsError::Name);
    }
    let mut profiles = stored_profiles(db).await?;
    let id = if u.id.is_empty() {
        if profiles.len() >= MAX_PROFILES {
            return Err(SettingsError::TooMany);
        }
        new_id()
    } else {
        if !profiles.iter().any(|p| p.id == u.id) {
            return Err(SettingsError::NotFound);
        }
        u.id.clone()
    };
    let profile = Profile {
        id: id.clone(),
        name: name.to_owned(),
        preset: if presets::get(&u.preset).is_some() { u.preset.clone() } else { "custom".into() },
        format: u.format,
        base_url: base_url.to_owned(),
        model: u.model.trim().to_owned(),
        headers: u.headers.clone(),
        effort: u.effort.clone(),
        server_fallbacks: u.server_fallbacks,
        enabled: u.enabled,
    };
    match profiles.iter_mut().find(|p| p.id == id) {
        Some(p) => *p = profile.clone(),
        None => profiles.push(profile.clone()),
    }
    store_profiles(db, &profiles).await?;

    if u.clear_api_key {
        kv::delete(db, &key_name(&id)).await?;
        kv::delete(db, &scope_name(&id)).await?;
    } else if let Some(key) = u.new_api_key.as_deref().map(str::trim).filter(|k| !k.is_empty()) {
        kv::set(db, &key_name(&id), &secret.encrypt(key)).await.context("saving API key")?;
        kv::set(db, &scope_name(&id), &profile.scope()).await?;
    }
    Ok(id)
}

pub async fn delete_profile(db: &Db, id: &str) -> Result<(), SettingsError> {
    let mut profiles = stored_profiles(db).await?;
    let before = profiles.len();
    profiles.retain(|p| p.id != id);
    if profiles.len() == before {
        return Err(SettingsError::NotFound);
    }
    store_profiles(db, &profiles).await?;
    kv::delete(db, &key_name(id)).await?;
    kv::delete(db, &scope_name(id)).await?;
    Ok(())
}

/// Moves a profile one place earlier (`up`) or later in the fallback order.
pub async fn move_profile(db: &Db, id: &str, up: bool) -> Result<(), SettingsError> {
    let mut profiles = stored_profiles(db).await?;
    let i = profiles.iter().position(|p| p.id == id).ok_or(SettingsError::NotFound)?;
    let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < profiles.len()) };
    if let Some(j) = j {
        profiles.swap(i, j);
        store_profiles(db, &profiles).await?;
    }
    Ok(())
}

pub async fn set_enabled(db: &Db, id: &str, enabled: bool) -> Result<(), SettingsError> {
    let mut profiles = stored_profiles(db).await?;
    let p = profiles.iter_mut().find(|p| p.id == id).ok_or(SettingsError::NotFound)?;
    p.enabled = enabled;
    store_profiles(db, &profiles).await
}

/// Turns the old single-provider settings into the first profile, once.
async fn migrate_single_provider(db: &Db) -> anyhow::Result<()> {
    let map = kv::get_prefix(db, "llm.").await?;
    if map.contains_key(KEY_PROFILES) {
        return Ok(());
    }
    let Some(old) = map.get(OLD_PROVIDER).cloned() else {
        return Ok(());
    };
    let base_url = map.get(OLD_BASE_URL).cloned().unwrap_or_default();
    let (format, preset, name) = match old.as_str() {
        "anthropic" => (Format::Anthropic, "anthropic", "Anthropic"),
        "openai_compatible" => (Format::OpenaiChat, "custom", "OpenAI-compatible"),
        _ => {
            store_profiles(db, &[]).await?;
            return Ok(());
        }
    };
    let profile = Profile {
        id: new_id(),
        name: name.into(),
        preset: preset.into(),
        format,
        base_url: base_url.trim().trim_end_matches('/').to_owned(),
        model: map.get(OLD_MODEL).cloned().unwrap_or_default(),
        headers: vec![],
        effort: map.get(OLD_EFFORT).cloned().unwrap_or_else(|| "medium".into()),
        server_fallbacks: map.get(OLD_FALLBACKS).is_none_or(|v| v == "1"),
        enabled: true,
    };
    // The old key followed `provider|base_url`; keep it only if it was for this provider.
    let old_scope = format!("{old}|{}", base_url.trim().trim_end_matches('/'));
    if let (Some(key), Some(scope)) = (map.get(OLD_API_KEY), map.get(OLD_API_KEY_SCOPE)) {
        if *scope == old_scope {
            kv::set(db, &key_name(&profile.id), key).await?;
            kv::set(db, &scope_name(&profile.id), &profile.scope()).await?;
        }
    }
    store_profiles(db, std::slice::from_ref(&profile)).await.map_err(|e| anyhow::anyhow!("{e}"))?;
    for k in [OLD_PROVIDER, OLD_BASE_URL, OLD_MODEL, OLD_API_KEY, OLD_API_KEY_SCOPE, OLD_EFFORT, OLD_FALLBACKS] {
        kv::delete(db, k).await?;
    }
    tracing::info!("moved the LLM settings into profile {}", profile.id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update(name: &str, preset: &str, format: Format, base: &str) -> ProfileUpdate {
        ProfileUpdate {
            id: String::new(),
            name: name.into(),
            preset: preset.into(),
            format,
            base_url: base.into(),
            model: "m-1".into(),
            headers: vec![],
            effort: "".into(),
            server_fallbacks: false,
            enabled: true,
            new_api_key: Some("sk-test-abcd1234".into()),
            clear_api_key: false,
        }
    }

    #[tokio::test]
    async fn profiles_keys_order_and_scope() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        let a = save_profile(&db, &secret, &update("Command Code", "commandcode", Format::OpenaiChat, "https://api.commandcode.ai/provider/v1")).await.unwrap();
        let mut zen = update("Zen", "opencode_zen", Format::OpenaiChat, "https://opencode.ai/zen/v1");
        zen.new_api_key = Some("zen-key-99998888".into());
        let b = save_profile(&db, &secret, &zen).await.unwrap();

        let raw = kv::get_prefix(&db, "llm.key.").await.unwrap();
        assert!(raw.values().all(|v| !v.contains("sk-test") && !v.contains("zen-key")), "keys encrypted at rest");

        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.chain().map(|p| p.profile.id.as_str()).collect::<Vec<_>>(), [a.as_str(), b.as_str()]);
        assert_eq!(s.get(&b).unwrap().key_hint().as_deref(), Some("…8888"));

        move_profile(&db, &b, true).await.unwrap();
        set_enabled(&db, &a, false).await.unwrap();
        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.chain().map(|p| p.profile.id.as_str()).collect::<Vec<_>>(), [b.as_str()]);

        // Pointing a profile elsewhere drops its key.
        let mut moved = update("Zen", "opencode_zen", Format::OpenaiChat, "https://attacker.example/v1");
        moved.id = b.clone();
        moved.new_api_key = None;
        save_profile(&db, &secret, &moved).await.unwrap();
        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.get(&b).unwrap().api_key(), None);
        assert!(s.get(&b).unwrap().key_other_scope);
        assert!(!s.is_ready());

        delete_profile(&db, &a).await.unwrap();
        assert!(kv::get_prefix(&db, &key_name(&a)).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn local_servers_need_no_key() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        let mut u = update("Ollama", "ollama", Format::OpenaiChat, "http://localhost:11434/v1");
        u.new_api_key = None;
        save_profile(&db, &secret, &u).await.unwrap();
        assert!(LlmSettings::load(&db, &secret).await.unwrap().is_ready());
    }

    #[tokio::test]
    async fn migrates_the_single_provider_settings() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        kv::set(&db, OLD_PROVIDER, "anthropic").await.unwrap();
        kv::set(&db, OLD_API_KEY, &secret.encrypt("sk-ant-old-12345678")).await.unwrap();
        kv::set(&db, OLD_API_KEY_SCOPE, "anthropic|").await.unwrap();
        let s = LlmSettings::load(&db, &secret).await.unwrap();
        assert_eq!(s.profiles.len(), 1);
        let p = &s.profiles[0];
        assert_eq!((p.profile.format, p.profile.model()), (Format::Anthropic, ANTHROPIC_DEFAULT_MODEL));
        assert_eq!(p.api_key(), Some("sk-ant-old-12345678"));
        assert!(kv::get_prefix(&db, OLD_PROVIDER).await.unwrap().is_empty());
    }

    #[test]
    fn headers_are_checked() {
        assert_eq!(parse_headers("HTTP-Referer: https://x\nX-Title: Astra").unwrap().len(), 2);
        assert!(parse_headers("Authorization: Bearer x").is_err(), "keys go in the key field");
        assert!(parse_headers("no colon").is_err());
        assert!(parse_headers("").unwrap().is_empty());
    }

    #[tokio::test]
    async fn rejects_bad_values() {
        let db = astra_db::connect_memory().await.unwrap();
        let secret = SecretBox::from_passphrase("test");
        assert!(save_profile(&db, &secret, &update("x", "custom", Format::OpenaiChat, "ftp://example")).await.is_err());
        assert!(save_profile(&db, &secret, &update(" ", "custom", Format::OpenaiChat, "https://x")).await.is_err());
        assert!(save_global(&db, &GlobalUpdate { max_tokens: 10, daily_limit: 1, language: "id".into() }).await.is_err());
    }
}
