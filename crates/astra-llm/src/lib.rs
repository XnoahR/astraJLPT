//! LLM integration. Providers are profiles chosen by an admin in the web UI
//! (presets for Anthropic, OpenAI, OpenRouter, OpenCode, Command Code, Gemini,
//! Ollama, or custom), tried in order with fallback. API keys are encrypted
//! with [`crypto::SecretBox`] and never sent back to the browser.

pub mod crypto;
pub mod explain;
pub mod presets;
pub mod provider;
pub mod settings;

pub use provider::{complete, complete_with, list_models, ChatMessage, Completion, LlmError, Role};
pub use settings::{Format, LlmSettings, NotReady, Profile, ProfileWithKey, SettingsError};
