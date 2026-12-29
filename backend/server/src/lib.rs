use std::net::SocketAddr;

use api_types::Pixel;
use c3place_db::{DbClient, connect_and_migrate};
use color_eyre::Result;
use sea_orm::TransactionTrait;
use shared::{
    config::{CanvasConfig, Config},
    eyre_prelude::*,
    identity::read_verifying_key,
    log_prelude::*,
};
use tokio::{
    sync::{broadcast, mpsc},
    time::Instant,
};

use crate::{
    routes::RateLimitEntry,
    state::{AppState, PixelSenders, RenderedImages},
    workers::render::Renderer,
};

pub mod api;
pub mod cli;
pub mod extractors;
pub mod image;
pub mod openapi;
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
    let Channels {
        render_receivers,
        render_senders,
        // The first receivers are simply dropped.
        // Further receivers are created on-demand whenever a new pixel update websocket is opened.
        update_receivers: _update_receivers,
        update_senders,
    } = init_channels(config.canvas.floor_count);

    let app_state = init_app_state(&config, render_senders, update_senders).await?;

    restore_rate_limit_cache(&app_state, &config.canvas).await?;

    // Start the workers
    init_workers(&config, &app_state, render_receivers)
        .await
        .wrap_err("Failed to start workers")?;

    let router = routes::create_router(app_state);

    // Apply CLI configs first, then config and if none is set, fallback to localhost:3000
    let host = host.unwrap_or(config.server.host.unwrap_or("127.0.0.1".to_string()));
    let port = port.unwrap_or(config.server.port.unwrap_or(3000));

    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .wrap_err("Failed to bind to TCP address")?;
    info!("Listening on {addr}");

    // The websocket routes need the address of the connecting client.
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
    .wrap_err("Serving axum failed")
}

/// Very temporary struct to clean up the channel initialization handling a bit.
pub struct Channels {
    pub render_senders: Vec<mpsc::Sender<(i32, Pixel)>>,
    pub render_receivers: Vec<mpsc::Receiver<(i32, Pixel)>>,

    pub update_senders: Vec<broadcast::Sender<Pixel>>,
    pub update_receivers: Vec<broadcast::Receiver<Pixel>>,
}

pub fn init_channels(floor_count: usize) -> Channels {
    // Channels for the render worker
    let mut render_senders = Vec::new();
    let mut render_receivers = Vec::new();

    // Broadcast channels for the pixel websocket workers.
    let mut update_senders = Vec::new();
    let mut update_receivers = Vec::new();

    for _ in 0..floor_count {
        // Create a new channel per floor for the renderer
        let (sx, rx) = mpsc::channel(10000);
        render_senders.push(sx);
        render_receivers.push(rx);

        // Create a new broadcast channel per floor for the pixel update websockets
        let (sx, rx) = broadcast::channel(5000);
        update_senders.push(sx);
        update_receivers.push(rx);
    }

    Channels {
        render_receivers,
        render_senders,
        update_receivers,
        update_senders,
    }
}

pub async fn init_app_state(
    config: &Config,
    render_senders: Vec<mpsc::Sender<(i32, Pixel)>>,
    update_senders: Vec<broadcast::Sender<Pixel>>,
) -> Result<AppState> {
    let db = connect_and_migrate(&config.database_url)
        .await
        .wrap_err("Failed to connect to database")?;

    let verifier = read_verifying_key(&config.verifying_key)
        .wrap_err("Failed to read public signature verification key")?;

    // Initialize the global image state
    let rendered_images = RenderedImages::new(config.canvas.floor_count);

    let pixel_senders = PixelSenders {
        render_senders,
        update_senders,
        canvas_config: config.canvas.clone(),
    };

    Ok(AppState::new(
        db,
        config,
        verifier,
        pixel_senders,
        rendered_images,
    ))
}

/// Initialize the workers and start them.
pub async fn init_workers(
    config: &Config,
    app_state: &AppState,
    render_receivers: Vec<mpsc::Receiver<(i32, Pixel)>>,
) -> Result<()> {
    // Initialize all canvas logic
    for (floor, receiver) in render_receivers.into_iter().enumerate() {
        // Initialize the render worker and let it render an empty canvas once.
        let mut render_worker = Renderer::new(
            config,
            floor,
            app_state.db.clone(),
            receiver,
            app_state.canvas_cache.clone(),
            app_state.pixel_senders.update_senders[floor].clone(),
            app_state.rendered_images.clone(),
        );

        // Debug logic. Remove before prod :D
        //if true {
        //    use ::image::ImageFormat;
        //    const TEST_IMAGE: &[u8] = include_bytes!("../benches/test.png");
        //    let image = ::image::load_from_memory_with_format(TEST_IMAGE, ImageFormat::Png)
        //        .expect("test image should be valid png")
        //        .into_rgb8();

        //    let pixels: Vec<u32> = image
        //        .pixels()
        //        .map(|pixel| {
        //            let [red, green, blue] = pixel.0;
        //            u32::from_be_bytes([0xFF, red, green, blue])
        //        })
        //        .collect();

        //    for y in 0..config.canvas.tiles_amount_y {
        //        for x in 0..config.canvas.tiles_amount_x {
        //            render_worker
        //                .canvas
        //                .load_tile(x, y, pixels.clone())
        //                .expect("Just works");
        //        }
        //    }
        //}

        // Restore the canvas before we start to serve any requests.
        render_worker
            .restore_canvas()
            .await
            .wrap_err_with(|| format!("Failed to restore canvas for floor {floor}"))?;

        // Start the worker.
        tokio::spawn(async move { render_worker.run().await });
    }

    Ok(())
}

/// Restore the rate limiting to at least some degree.
///
/// It's a rough estimation and clients will be loose a bit of time, but it's better than nothing.
async fn restore_rate_limit_cache(app_state: &AppState, config: &CanvasConfig) -> Result<()> {
    let tx = app_state.db.begin().await?;
    let db = DbClient { tx };

    for floor in 0..config.floor_count {
        let identities = db.pixel_identities_in_last_minutes(floor as i16).await?;

        for identity in identities {
            let limit = RateLimitEntry {
                contingent_timer: Instant::now(),
                requests_since_last_pixel: 0,
            };
            app_state.rate_limits.insert(identity.id, limit).await;
        }
    }

    Ok(())
}
