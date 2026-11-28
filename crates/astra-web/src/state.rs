use std::sync::Arc;

use astra_core::config::Config;
use astra_core::content::Catalog;
use astra_db::Db;
use astra_llm::crypto::SecretBox;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub catalog: Arc<Catalog>,
    pub db: Db,
    pub http: reqwest::Client,
    pub secret: Arc<SecretBox>,
}
