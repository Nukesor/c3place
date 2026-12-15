use c3place_db::connect_and_migrate;
use color_eyre::Result;
use shared::{config::Config, eyre_prelude::*, identity::read_verifying_key, log_prelude::*};

use crate::state::AppState;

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
    let app_state = AppState::new(db, config.server.clone(), verifying_key);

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
