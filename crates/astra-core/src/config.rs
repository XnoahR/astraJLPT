use std::path::PathBuf;

use anyhow::{bail, Context};

#[derive(Clone, Debug)]
pub struct DiscordOAuth {
    pub client_id: String,
    pub client_secret: String,
}

/// S3 bucket for media (`astra-import media-sync`). AWS S3 by default; any
/// S3-compatible storage with `ASTRA_S3_ENDPOINT`.
#[derive(Debug, Clone)]
pub struct S3 {
    pub bucket: String,
    pub region: String,
    /// Custom endpoint (S3-compatible services); `None` for AWS.
    pub endpoint: Option<String>,
    /// `https://endpoint/bucket/key` instead of `https://bucket.endpoint/key`.
    pub path_style: bool,
    pub access_key_id: String,
    pub secret_access_key: String,
}

impl S3 {
    pub fn endpoint(&self) -> String {
        self.endpoint.clone().unwrap_or_else(|| format!("https://s3.{}.amazonaws.com", self.region))
    }

    /// Public URL of the bucket (with public read allowed): AWS
    /// `https://bucket.s3.region.amazonaws.com`, or for a custom endpoint
    /// `endpoint/bucket` (path style) / `https://bucket.host` (virtual host).
    pub fn public_url(&self) -> Option<String> {
        match &self.endpoint {
            None => Some(format!("https://{}.s3.{}.amazonaws.com", self.bucket, self.region)),
            Some(e) if self.path_style => Some(format!("{e}/{}", self.bucket)),
            Some(e) => {
                let (scheme, host) = e.split_once("://")?;
                Some(format!("{scheme}://{}.{host}", self.bucket))
            }
        }
    }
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
    /// Argon2id PHC hash of the superadmin password (`ASTRA_SUPERADMIN_PASSWORD_HASH`).
    /// `None` (unset or not a valid Argon2id hash) disables the superadmin console.
    pub superadmin_password_hash: Option<String>,
    /// Shared secret for the community bot's endpoints (`ASTRA_BOT_TOKEN`,
    /// at least 32 characters); `None` turns them off.
    pub bot_token: Option<String>,
    pub dev_login: bool,
    /// Public URL of the media bucket (`ASTRA_MEDIA_URL`, or the AWS bucket URL
    /// when only `ASTRA_S3_*` is set). When set, pages load deck and bank media
    /// from it (`deck/…`, `bank/…`) instead of `data/`.
    pub media_url: Option<String>,
    pub s3: Option<S3>,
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

        let s3 = match (var("ASTRA_S3_BUCKET"), var("ASTRA_S3_ACCESS_KEY_ID"), var("ASTRA_S3_SECRET_ACCESS_KEY")) {
            (Some(bucket), Some(access_key_id), Some(secret_access_key)) => {
                let endpoint = var("ASTRA_S3_ENDPOINT").map(|e| e.trim_end_matches('/').to_owned());
                let path_style = match var("ASTRA_S3_PATH_STYLE").as_deref() {
                    Some(v) => matches!(v, "1" | "true" | "yes"),
                    None => endpoint.is_some(),
                };
                Some(S3 {
                    bucket,
                    region: var("ASTRA_S3_REGION").unwrap_or_else(|| "us-east-1".into()),
                    endpoint,
                    path_style,
                    access_key_id,
                    secret_access_key,
                })
            }
            _ => None,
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
            superadmin_password_hash: match var("ASTRA_SUPERADMIN_PASSWORD_HASH") {
                Some(h) if crate::password::is_valid_hash(&h) => Some(h),
                Some(_) => {
                    tracing::warn!("ASTRA_SUPERADMIN_PASSWORD_HASH is not an Argon2id hash (make one with `astra-import admin-hash`); the superadmin console stays off");
                    None
                }
                None => None,
            },
            bot_token: match var("ASTRA_BOT_TOKEN") {
                Some(t) if t.len() >= 32 => Some(t),
                Some(_) => {
                    tracing::warn!("ASTRA_BOT_TOKEN is shorter than 32 characters; the bot endpoints stay off");
                    None
                }
                None => None,
            },
            dev_login: matches!(var("ASTRA_DEV_LOGIN").as_deref(), Some("1" | "true" | "yes")),
            media_url: var("ASTRA_MEDIA_URL")
                .or_else(|| s3.as_ref().and_then(S3::public_url))
                .map(|u| u.trim_end_matches('/').to_owned()),
            s3,
        })
    }

    pub fn is_admin(&self, discord_id: &str) -> bool {
        self.admin_discord_ids.iter().any(|id| id == discord_id)
    }

    pub fn secure_cookies(&self) -> bool {
        self.public_url.starts_with("https://")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s3(endpoint: Option<&str>) -> S3 {
        S3 {
            bucket: "astra-media".into(),
            region: "ap-southeast-1".into(),
            endpoint: endpoint.map(str::to_owned),
            path_style: endpoint.is_some(),
            access_key_id: "k".into(),
            secret_access_key: "s".into(),
        }
    }

    #[test]
    fn s3_urls() {
        assert_eq!(s3(None).endpoint(), "https://s3.ap-southeast-1.amazonaws.com");
        assert_eq!(s3(None).public_url().as_deref(), Some("https://astra-media.s3.ap-southeast-1.amazonaws.com"));
        assert_eq!(s3(Some("https://nos.wjv-1.neo.id")).public_url().as_deref(), Some("https://nos.wjv-1.neo.id/astra-media"));
        let mut vhost = s3(Some("https://obj.example.id"));
        vhost.path_style = false;
        assert_eq!(vhost.public_url().as_deref(), Some("https://astra-media.obj.example.id"));
    }
}
