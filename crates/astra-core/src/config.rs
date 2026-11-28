use std::path::PathBuf;

use anyhow::{bail, Context};

#[derive(Clone, Debug)]
pub struct DiscordOAuth {
    pub client_id: String,
    pub client_secret: String,
}

/// Configuration read from the environment (and `.env`, loaded by the binaries).
#[derive(Clone, Debug)]
pub struct Config {
    pub bind: String,
    pub public_url: String,
    pub editorial_root: PathBuf,
    pub data_dir: PathBuf,
    pub database_url: String,
    pub secret: Option<String>,
    pub discord_oauth: Option<DiscordOAuth>,
    pub discord_webhook_url: Option<String>,
    pub discord_bot_token: Option<String>,
    pub discord_guild_id: Option<u64>,
    pub admin_discord_ids: Vec<String>,
    pub dev_login: bool,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let editorial_root =
            PathBuf::from(var("ASTRA_EDITORIAL_ROOT").unwrap_or_else(|| "../astraJLPT-Editorial".into()));
        if !editorial_root.join("editorial-json").is_dir() {
            bail!(
                "ASTRA_EDITORIAL_ROOT={} does not contain editorial-json/. \
                 Point it at your astraJLPT-Editorial checkout.",
                editorial_root.display()
            );
        }
        let data_dir = PathBuf::from(var("ASTRA_DATA_DIR").unwrap_or_else(|| "./data".into()));
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("creating data dir {}", data_dir.display()))?;
        let database_url = var("DATABASE_URL")
            .unwrap_or_else(|| format!("sqlite://{}", data_dir.join("astra.db").display()));

        let discord_oauth = match (var("DISCORD_CLIENT_ID"), var("DISCORD_CLIENT_SECRET")) {
            (Some(client_id), Some(client_secret)) => Some(DiscordOAuth { client_id, client_secret }),
            _ => None,
        };
        let discord_guild_id = match var("DISCORD_GUILD_ID") {
            Some(v) => Some(v.parse().context("DISCORD_GUILD_ID must be a number")?),
            None => None,
        };

        Ok(Self {
            bind: var("ASTRA_BIND").unwrap_or_else(|| "127.0.0.1:8787".into()),
            public_url: var("ASTRA_PUBLIC_URL")
                .unwrap_or_else(|| "http://127.0.0.1:8787".into())
                .trim_end_matches('/')
                .to_owned(),
            editorial_root,
            data_dir,
            database_url,
            secret: var("ASTRA_SECRET"),
            discord_oauth,
            discord_webhook_url: var("DISCORD_WEBHOOK_URL"),
            discord_bot_token: var("DISCORD_BOT_TOKEN"),
            discord_guild_id,
            admin_discord_ids: var("ASTRA_ADMIN_DISCORD_IDS")
                .map(|v| v.split(',').map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).collect())
                .unwrap_or_default(),
            dev_login: matches!(var("ASTRA_DEV_LOGIN").as_deref(), Some("1" | "true" | "yes")),
        })
    }

    pub fn is_admin(&self, discord_id: &str) -> bool {
        self.admin_discord_ids.iter().any(|id| id == discord_id)
    }

    pub fn secure_cookies(&self) -> bool {
        self.public_url.starts_with("https://")
    }
}
