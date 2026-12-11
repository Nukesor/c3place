use sea_orm::DatabaseConnection;
use shared::config::ServerConfig;

/// Shared application state stored on the Axum router.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: ServerConfig,
}

impl AppState {
    /// Create a new application state bundle.
    pub fn new(db: DatabaseConnection, config: ServerConfig) -> Self {
        AppState { db, config }
    }
}
