use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use api_types::{Palette, Pixel};
use arc_swap::ArcSwap;
use axum::body::Bytes;
use c3place_db::models;
use moka::future::Cache;
use sea_orm::DatabaseConnection;
use shared::{
    Config,
    config::{CanvasConfig, RateLimitConfig, ServerConfig},
    eyre_prelude::*,
    identity::VerifyingKey,
};
use tokio::sync::{broadcast, mpsc};
use uuid::Uuid;

use crate::{image::Canvas, routes::RateLimitEntry};

/// The rate limit cache for pixel setting.
///
/// Maps the id of an identity to its rate limit state.
pub type RateLimitCache = Cache<Uuid, RateLimitEntry>;

/// Registered identity cache for fast route lookup.
pub type IdentityCache = Cache<Uuid, models::identity::Model>;

/// Latest pixel state from the renderer
pub type CanvasCache = Arc<[ArcSwap<Canvas>]>;

/// Shared application state stored on the Axum router.
#[derive(Clone, Debug)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: ServerConfig,
    pub rate_limit_config: RateLimitConfig,
    /// The public key that's used to verify the authenticity of signed identity UUIDs.
    pub verifier: VerifyingKey,

    /// All mpsc senders for the various workers.
    pub pixel_senders: PixelSenders,

    /// Regularly pre-rendered images for full-syncs on client connect.
    /// This is updated by the render worker.
    pub rendered_images: RenderedImages,

    /// Pixel cache that's set by every floor renderer.
    /// Used to prevent duplicate pixel setting.
    pub canvas_cache: CanvasCache,

    /// The per identity rate limit cache for pixel setting.
    pub rate_limits: RateLimitCache,

    /// A identity lookup cache.
    pub identity_cache: IdentityCache,
}

impl AppState {
    /// Create a new application state bundle.
    pub fn new(
        db: DatabaseConnection,
        config: &Config,
        verifier: VerifyingKey,
        pixel_senders: PixelSenders,
        rendered_images: RenderedImages,
    ) -> Self {
        let mut canvas_cache = Vec::new();

        for _ in 0..config.canvas.floor_count {
            canvas_cache.push(ArcSwap::new(Arc::new(Canvas::new(
                config.canvas.tile_size,
                config.canvas.tiles_amount_x,
                config.canvas.tiles_amount_y,
                config.canvas.quality,
                config.canvas.method,
            ))));
        }

        AppState {
            db,
            config: config.server.clone(),
            rate_limit_config: config.rate_limit.clone(),
            verifier,
            pixel_senders,
            canvas_cache: canvas_cache.into(),
            rendered_images,
            rate_limits: Cache::builder()
                // Drop the entry after X minutes of last write
                .time_to_live(Duration::from_mins(30))
                // Drop the entry after X minutes of last write **or** read.
                .time_to_idle(Duration::from_mins(30))
                .build(),
            // Let the identity cache live a bit longer.
            identity_cache: Cache::builder()
                .time_to_live(Duration::from_mins(60))
                .time_to_idle(Duration::from_mins(60))
                .build(),
        }
    }
}

/// A statically initialized slice that holds all image data
///
/// The image of each floor lives in an [`ArcSwap`] for serving.
/// `ArcSwap` allows us to always get a successful read, while the background worker may write the
/// image data. `ArcSwap` then atomically swaps to the new state once the writer is done.
///
/// The slice is shared via an [`Arc`], which makes this struct cheap to clone.
#[derive(Clone, Debug)]
pub struct RenderedImages {
    images: Arc<[ArcSwap<RenderedImage>]>,
}

impl RenderedImages {
    /// Create a new [`RenderedImages`] instance with empty images for all floors.
    pub fn new(floors: usize) -> Self {
        let mut images = Vec::new();
        for _ in 0..floors {
            images.push(ArcSwap::from_pointee(RenderedImage::new_empty()));
        }

        Self {
            images: images.into(),
        }
    }

    // Return the image for a specific floor.
    //
    // Returns `None` if the requested floor doesn't exist.
    pub fn get_floor_image(&self, floor: usize) -> Option<RenderedImage> {
        let floor = self.images.get(floor)?;
        Some(RenderedImage::clone(&floor.load()))
    }

    // Set the image for a specific floor.
    //
    // Returns an error if the floor doesn't exist.
    pub fn set_floor_image(&self, floor: usize, render_id: i32, image: Bytes) -> Result<()> {
        let Some(floor) = self.images.get(floor) else {
            bail!("Tried to set image for floor {floor} that doesn't exist.")
        };

        // Store the new image
        floor.store(Arc::new(RenderedImage { image, render_id }));

        Ok(())
    }

    // Return a copy of the image bytes for a specific floor.
    //
    // Returns `None` if the requested floor doesn't exist.
    pub fn get_floor_image_bytes(&self, floor: usize) -> Option<Bytes> {
        let floor = self.images.get(floor)?;
        Some(floor.load().image.clone())
    }
}

/// The rendered image for a single floor.
///
/// The image bytes live in a [`Bytes`] struct, which is a reference counter and allows us to pass
/// the bytes around without having to copy it.
#[derive(Clone, Debug)]
pub struct RenderedImage {
    /// The bytes of the last rendered image.
    pub image: Bytes,

    /// The id of the `rendered_image` database model that's associated with this image.
    ///
    /// We need this to serve users any pixels they missed during the initial sync.
    pub render_id: i32,
}

impl RenderedImage {
    /// Create a new rendered Image with an empty byte vector.
    pub fn new_empty() -> Self {
        Self {
            image: Bytes::new(),
            render_id: 0,
        }
    }
}

/// App state that holds sender the pixel receivers for the various
#[derive(Debug)]
pub struct UpdatedPixels {
    /// All broadcast channel receivers, one for each floor.
    ///
    /// These are used in the websocket pixel updaters, where each websocket instance creates its
    /// own subscription.
    receivers: Vec<broadcast::Receiver<Pixel>>,

    /// The UNIX timestamp of the last full render per floor.
    last_renders: Vec<Arc<AtomicU64>>,
}

impl UpdatedPixels {
    /// Create a new [`RenderedImages`] instance with empty images for all floors.
    pub fn new(
        receivers: Vec<broadcast::Receiver<Pixel>>,
        last_renders: Vec<Arc<AtomicU64>>,
    ) -> Self {
        Self {
            receivers,
            last_renders,
        }
    }

    // Return the broadcast receiver for a specific floor to subscribe to it.
    pub fn get_floor_receiver(&self, floor: usize) -> Option<&broadcast::Receiver<Pixel>> {
        self.receivers.get(floor)
    }

    // Return the image for a specific floor.
    //
    // Returns `None` if the requested floor doesn't exist.
    pub fn get_last_floor_render(&self, floor: usize) -> Option<u64> {
        self.last_renders
            .get(floor)
            .map(|v| (*v).load(Ordering::SeqCst))
    }
}

/// State accessor for the pixel mpsc channels to the renderers
#[derive(Clone, Debug)]
pub struct PixelSenders {
    /// The mpsc Senders to the image renderer.
    ///
    /// Each floor has its own channel
    pub render_senders: Vec<mpsc::Sender<(i32, Pixel)>>,

    /// The broadcast Senders for the pixel update websockets.
    ///
    /// Each floor has its own channel.
    pub update_senders: Vec<broadcast::Sender<Pixel>>,

    /// A copy of the canvas config for early validation of pixel setting validity.
    pub canvas_config: CanvasConfig,
}

impl PixelSenders {
    pub async fn set_pixel(
        &self,
        floor: u8,
        x: u16,
        y: u16,
        color: Palette,
        identity: i32,
    ) -> Result<()> {
        // Check for valid floor.
        if floor as usize >= self.canvas_config.floor_count {
            bail!(
                "Got invalid floor {floor}, max allowed floor is {}",
                self.canvas_config.floor_count - 1
            );
        }

        // Ensure for correct dimensions.
        let dimensions = self.canvas_config.dimensions();
        if x as usize >= dimensions.0 {
            bail!(
                "Got invalid x-coordinate {x}, max allowed x-coordinate is {}",
                dimensions.0 - 1
            );
        }
        if y as usize >= dimensions.1 {
            bail!(
                "Got invalid y-coordinate {y}, max allowed y-coordinate is {}",
                dimensions.1 - 1
            );
        }

        let render_sender = self
            .render_senders
            .get(floor as usize)
            .wrap_err("Got invalid floor. This error is unexpected")?;

        let pixel = Pixel::new(x, y, color);

        // Send the pixel. This may block due to backpressure.
        render_sender
            .send((identity, pixel))
            .await
            .expect("Failed to send pixel to render sender. Render thread must've died.");

        Ok(())
    }
}
