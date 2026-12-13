use sea_orm::DatabaseConnection;
use shared::{config::ServerConfig, identity::VerifyingKey};

/// Shared application state stored on the Axum router.
#[derive(Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: ServerConfig,
    /// The public key that's used to verify the authenticity of signed identity UUIDs.
    pub verifier: VerifyingKey,
}

impl AppState {
    /// Create a new application state bundle.
    pub fn new(db: DatabaseConnection, config: ServerConfig, verifier: VerifyingKey) -> Self {
        AppState {
            db,
            config,
            verifier,
        }
    }
}
