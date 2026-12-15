use sea_orm::DatabaseConnection;
use shared::{config::ServerConfig, identity::VerifyingKey};
use tokio::sync::mpsc::Sender;

use crate::workers::render::Pixel;

/// Shared application state stored on the Axum router.
#[derive(Debug, Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: ServerConfig,
    /// The public key that's used to verify the authenticity of signed identity UUIDs.
    pub verifier: VerifyingKey,

    /// All mpsc senders for the various workers.
    pub pixel_senders: PixelSenders,
}

impl AppState {
    /// Create a new application state bundle.
    pub fn new(
        db: DatabaseConnection,
        config: ServerConfig,
        verifier: VerifyingKey,
        pixel_senders: PixelSenders,
    ) -> Self {
        AppState {
            db,
            config,
            verifier,
            pixel_senders,
        }
    }
}

/// State accessor for the pixel mpsc channels to the renderers
#[derive(Debug, Clone)]
pub struct PixelSenders {
    /// The mpsc Senders to the image renderer.
    ///
    /// Each story/canvas has its own channel
    pub render_senders: Vec<Sender<Pixel>>,

    /// The mpsc Senders to the update bulker.
    pub bulker_sender: Sender<Pixel>,
}
