//! LLM integration. The provider, model and API key are chosen by an admin in
//! the web UI and stored in the `settings` table; the API key is encrypted
//! with [`crypto::SecretBox`] and never sent back to the browser.

pub mod crypto;
pub mod explain;
pub mod provider;
pub mod settings;

pub use provider::{complete, ChatMessage, Completion, LlmError, Role};
pub use settings::{LlmSettings, NotReady, Provider, SettingsError, SettingsUpdate};
