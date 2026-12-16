use std::sync::Arc;

use c3place_db::connect_and_migrate;
use color_eyre::Result;
use shared::{config::Config, eyre_prelude::*, identity::read_verifying_key, log_prelude::*};
use tokio::sync::mpsc::{self, Receiver, Sender};

use crate::{
    state::{AppState, PixelSenders, RenderedImages},
    workers::render::{Pixel, Renderer},
};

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
    // Create a new mpsc channel for the pixel bulker, which bulks updates of pixels for sending
    // them to clients.
    let (bulker_sender, _bulker_receiver) = mpsc::channel(10000);

    // The receivers for the mpsc channels that will go to the [`Renderer`] workers.
    let mut render_receivers = Vec::new();
    let app_state = init_app_state(&config, &mut render_receivers, bulker_sender).await?;

    let router = routes::create_router(app_state);

    // Apply CLI configs first, then config and if none is set, fallback to localhost:3000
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

pub async fn init_app_state(
    config: &Config,
    render_receivers: &mut Vec<Receiver<Pixel>>,
    bulker_sender: Sender<Pixel>,
) -> Result<AppState> {
    let db = connect_and_migrate(&config.database_url)
        .await
        .wrap_err("Failed to connect to database")?;

    let verifying_key = read_verifying_key(&config.verifying_key)
        .wrap_err("Failed to read public signature verification key")?;

    // Initialize the global image state
    let rendered_images = Arc::new(RenderedImages::new(config.canvas.floor_count));

    // Initialize the mpsc channel for sending/receiving pixel updates.
    // The receivers are added to the passed vector, so that they may be used in the worker
    // initialization.
    let mut render_senders = Vec::new();
    for _ in 0..config.canvas.floor_count {
        // Create a new channel per canvas for the renderer
        let (sx, rx) = mpsc::channel(10000);
        render_senders.push(sx);
        render_receivers.push(rx);
    }

    let pixel_sender = PixelSenders {
        render_senders,
        bulker_sender,
    };

    Ok(AppState::new(
        db,
        config.server.clone(),
        verifying_key,
        pixel_sender,
        rendered_images,
    ))
}

/// Initialize the workers and start them.
pub async fn init_workers(
    config: &Config,
    app_state: &AppState,
    _bulker_receiver: Receiver<Pixel>,
    render_receivers: Vec<Receiver<Pixel>>,
) -> Result<()> {
    // Initialize all canvas logic
    for (floor, receiver) in render_receivers.into_iter().enumerate() {
        // Initialize the render worker and let it render an empty canvas once.
        let mut render_worker =
            Renderer::new(config, floor, receiver, app_state.rendered_images.clone());
        render_worker.full_render()?;

        // Start the worker.
        tokio::spawn(async move { render_worker.run().await });
    }

    Ok(())
}
