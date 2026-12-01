use std::sync::Arc;

use astra_core::config::Config;
use astra_core::content::Catalog;
use astra_core::reader::ReaderIndex;
use astra_db::Db;
use astra_llm::crypto::SecretBox;
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    /// Question data from `editorial-json/`, for progress (Fase 1) and AI (Fase 3).
    #[allow(dead_code)]
    pub catalog: Arc<Catalog>,
    pub db: Db,
    pub http: reqwest::Client,
    pub secret: Arc<SecretBox>,
    /// The astraJLPT reader files (`<editorial root>/astraJLPT/`).
    pub site: ServeDir,
    /// Units, storage keys and answer keys as the reader uses them (progress).
    pub reader: Arc<ReaderIndex>,
    /// The reader's page furniture for JLPT mode pages.
    pub reader_chrome: Arc<crate::reader_chrome::ReaderChrome>,
    /// Practice deck media (`<data dir>/deck/`).
    pub deck_media: ServeDir,
    /// JLPT mode media (`<data dir>/bank/`).
    pub bank_media: ServeDir,
    /// Superadmin console sessions and login throttling (in memory).
    pub superadmin: Arc<crate::superadmin::Guard>,
    /// Public API cache and per-client limit (in memory).
    pub public_api: Arc<crate::public_api::PublicApi>,
}
