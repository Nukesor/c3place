use c3place_db::connect_and_migrate;
use color_eyre::Result;
use shared::{config::Config, eyre_prelude::*, identity::read_verifying_key, log_prelude::*};
use tokio::sync::mpsc;

use crate::state::{AppState, PixelSenders};

pub mod api;
pub mod cli;
pub mod extractors;
pub mod image;
pub mod openapi;
pub mod password;
pub mod routes;
pub mod state;
pub mod workers;

pub(crate) use shared::log_prelude;

pub(crate) mod route_prelude {
    pub use axum::{
        Json,
        extract::{Path, State},
        http::StatusCode,
    };
    pub use uuid::Uuid;

    pub use crate::{
        api::error::{ApiError, ErrorResponse},
        state::AppState,
    };
}

/// Start the HTTP server with the given config and optional bind overrides.
pub async fn serve(host: Option<String>, port: Option<u16>, config: Config) -> Result<()> {
    let db = connect_and_migrate(config.database_url)
        .await
        .wrap_err("Failed to connect to database")?;

    let verifying_key = read_verifying_key(&config.verifying_key)
        .wrap_err("Failed to read public signature verification key")?;

    // Initialize all canvas logic
    let mut render_senders = Vec::new();
    let mut render_receivers = Vec::new();
    for _ in 0..config.canvas.canvas_count {
        // Create a new channel per canvas for the renderer
        let (sx, rx) = mpsc::channel(10000);

        render_receivers.push(rx);
        render_senders.push(sx);
    }

    // Create a new mpsc channel for the pixel bulker, which bulks updates of pixels for sending
    // them to clients.
    let (bulker_sender, _bulker_receiver) = mpsc::channel(10000);

    let pixel_sender = PixelSenders {
        render_senders,
        bulker_sender,
    };
    let app_state = AppState::new(db, config.server.clone(), verifying_key, pixel_sender);

    let router = routes::create_router(app_state);

    // CLI first, then config, then fallback to localhost:3000
    let host = host.unwrap_or(config.server.host.unwrap_or("127.0.0.1".to_string()));
    let port = port.unwrap_or(config.server.port.unwrap_or(3000));

    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .wrap_err("Failed to bind to TCP address")?;
    info!("Listening on {addr}");

    axum::serve(listener, router)
        .await
        .wrap_err("Serving axum failed")
}
