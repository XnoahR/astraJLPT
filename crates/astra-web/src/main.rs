use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use astra_core::config::Config;
use astra_core::content::Catalog;
use astra_core::reader::ReaderIndex;
use astra_llm::crypto::SecretBox;
use tower_http::services::ServeDir;
use tracing_subscriber::EnvFilter;

mod card;
mod error;
mod i18n;
mod labels;
mod public_api;
mod reader_chrome;
pub mod routes;
mod session;
mod site;
mod state;
mod superadmin;
mod track;
mod views;

use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| "astra_web=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;

    let started = Instant::now();
    let catalog = Catalog::load(&config.editorial_root)?;
    tracing::info!(
        "loaded {} units / {} scored questions from {} in {:.1?}",
        catalog.units().len(),
        catalog.question_count(),
        config.editorial_root.display(),
        started.elapsed()
    );

    let db = astra_db::connect(&config.database_url).await?;
    let secret = SecretBox::load_or_create(config.secret.as_deref(), &config.data_dir)?;
    let http = reqwest::Client::builder()
        .user_agent(concat!("astra-rust/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        // LLM answers with thinking can take a while.
        .timeout(Duration::from_secs(300))
        .build()?;

    if config.discord_oauth.is_none() && !config.dev_login {
        tracing::warn!("no login method: set DISCORD_CLIENT_ID/SECRET or ASTRA_DEV_LOGIN=1");
    }
    if config.admin_discord_ids.is_empty() {
        tracing::warn!("ASTRA_ADMIN_DISCORD_IDS is empty: nobody can open /admin");
    }

    let site_dir = config.editorial_root.join("astraJLPT");
    anyhow::ensure!(site_dir.join("index.html").is_file(), "no astraJLPT reader at {}", site_dir.display());
    let reader = ReaderIndex::load(&site_dir)?;
    tracing::info!("reader index: {} papers", reader.units().len());
    let reader_chrome = reader_chrome::ReaderChrome::load(&site_dir, &reader)?;
    site::set_media_base(config.media_url.clone());
    match &config.media_url {
        Some(url) => tracing::info!("media from {url}"),
        None => tracing::warn!("ASTRA_MEDIA_URL is not set: media is served from {}", config.data_dir.display()),
    }
    let state = AppState {
        reader_chrome: Arc::new(reader_chrome),
        site: ServeDir::new(site_dir),
        bank_media: ServeDir::new(config.data_dir.join("bank")),
        deck_media: ServeDir::new(config.data_dir.join("deck")),
        reader: Arc::new(reader),
        config: Arc::new(config),
        catalog: Arc::new(catalog),
        db,
        http,
        secret: Arc::new(secret),
        superadmin: Arc::new(superadmin::Guard::default()),
        public_api: Arc::new(public_api::PublicApi::default()),
    };
    let bind = state.config.bind.clone();
    let public_url = state.config.public_url.clone();
    let app = routes::router(state);

    let listener = tokio::net::TcpListener::bind(&bind).await.with_context(|| format!("binding {bind}"))?;
    tracing::info!("listening on {bind}; open {public_url}");
    axum::serve(listener, app).await?;
    Ok(())
}
