//! Known providers. Choosing one in the admin page fills the format and base
//! URL; everything stays editable, and `custom` starts empty.

use crate::settings::Format;

pub struct Preset {
    pub id: &'static str,
    pub label: &'static str,
    /// Format chosen first.
    pub format: Format,
    /// Base URL per format the provider speaks (`None`: not offered).
    pub anthropic_url: Option<&'static str>,
    pub chat_url: Option<&'static str>,
    pub responses_url: Option<&'static str>,
    pub needs_key: bool,
    /// Where to get a key (provider docs), shown under the key field.
    pub key_url: &'static str,
}

impl Preset {
    pub fn url(&self, format: Format) -> Option<&'static str> {
        match format {
            Format::Anthropic => self.anthropic_url,
            Format::OpenaiChat => self.chat_url,
            Format::OpenaiResponses => self.responses_url,
        }
    }

    pub fn formats(&self) -> Vec<Format> {
        Format::ALL.into_iter().filter(|f| self.id == "custom" || self.url(*f).is_some()).collect()
    }
}

pub const PRESETS: [Preset; 9] = [
    Preset {
        id: "anthropic",
        label: "Anthropic (Claude)",
        format: Format::Anthropic,
        anthropic_url: Some("https://api.anthropic.com"),
        chat_url: None,
        responses_url: None,
        needs_key: true,
        key_url: "https://console.anthropic.com/settings/keys",
    },
    Preset {
        id: "openai",
        label: "OpenAI",
        format: Format::OpenaiResponses,
        anthropic_url: None,
        chat_url: Some("https://api.openai.com/v1"),
        responses_url: Some("https://api.openai.com/v1"),
        needs_key: true,
        key_url: "https://platform.openai.com/api-keys",
    },
    Preset {
        id: "openrouter",
        label: "OpenRouter",
        format: Format::OpenaiChat,
        anthropic_url: None,
        chat_url: Some("https://openrouter.ai/api/v1"),
        responses_url: None,
        needs_key: true,
        key_url: "https://openrouter.ai/settings/keys",
    },
    Preset {
        id: "opencode_zen",
        label: "OpenCode Zen",
        format: Format::OpenaiChat,
        anthropic_url: Some("https://opencode.ai/zen"),
        chat_url: Some("https://opencode.ai/zen/v1"),
        responses_url: Some("https://opencode.ai/zen/v1"),
        needs_key: true,
        key_url: "https://opencode.ai/docs/zen",
    },
    Preset {
        id: "opencode_go",
        label: "OpenCode Go",
        format: Format::OpenaiChat,
        anthropic_url: None,
        chat_url: Some("https://opencode.ai/zen/go/v1"),
        responses_url: None,
        needs_key: true,
        key_url: "https://opencode.ai/docs/zen",
    },
    Preset {
        id: "commandcode",
        label: "Command Code",
        format: Format::OpenaiChat,
        anthropic_url: Some("https://api.commandcode.ai/provider"),
        chat_url: Some("https://api.commandcode.ai/provider/v1"),
        responses_url: None,
        needs_key: true,
        key_url: "https://commandcode.ai/docs/provider-api",
    },
    Preset {
        id: "gemini",
        label: "Google Gemini (OpenAI-compatible)",
        format: Format::OpenaiChat,
        anthropic_url: None,
        chat_url: Some("https://generativelanguage.googleapis.com/v1beta/openai"),
        responses_url: None,
        needs_key: true,
        key_url: "https://aistudio.google.com/apikey",
    },
    Preset {
        id: "ollama",
        label: "Ollama (lokal)",
        format: Format::OpenaiChat,
        anthropic_url: None,
        chat_url: Some("http://localhost:11434/v1"),
        responses_url: None,
        needs_key: false,
        key_url: "",
    },
    Preset {
        id: "custom",
        label: "Custom",
        format: Format::OpenaiChat,
        anthropic_url: None,
        chat_url: None,
        responses_url: None,
        needs_key: true,
        key_url: "",
    },
];

pub fn get(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_consistent() {
        for p in &PRESETS {
            if p.id != "custom" {
                assert!(p.url(p.format).is_some(), "{}: its first format has a URL", p.id);
            }
            for f in Format::ALL {
                if let Some(u) = p.url(f) {
                    assert!(u.starts_with("https://") || u.starts_with("http://localhost"), "{}", p.id);
                    assert!(!u.ends_with('/'));
                }
            }
        }
        assert_eq!(get("commandcode").unwrap().formats(), [Format::Anthropic, Format::OpenaiChat]);
        assert_eq!(get("custom").unwrap().formats().len(), 3);
    }
}
