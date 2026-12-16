use std::sync::Arc;

use arc_swap::ArcSwap;
use axum::body::Bytes;
use sea_orm::DatabaseConnection;
use shared::{config::ServerConfig, eyre_prelude::*, identity::VerifyingKey};
use tokio::sync::mpsc::Sender;

use crate::workers::render::Pixel;

/// A statically initialized vector that holds all image data
#[derive(Debug)]
pub struct RenderedImages {
    images: Box<[RenderedImage]>,
}

impl RenderedImages {
    /// Create a new [`RenderedImages`] instance with empty images for all floors.
    pub fn new(floors: usize) -> Self {
        let mut images = Vec::new();
        for _ in 0..floors {
            images.push(RenderedImage::new_empty());
        }

        Self {
            images: images.into_boxed_slice(),
        }
    }

    // Return the image for a specific floor.
    //
    // Returns `None` if the requested floor doesn't exist.
    pub fn get_floor_image(&self, floor: usize) -> Option<&RenderedImage> {
        self.images.get(floor)
    }

    // Set the image for a specific floor.
    //
    // Returns an error if the floor doesn't exist.
    pub fn set_floor_image(&self, floor: usize, image: Bytes) -> Result<()> {
        let Some(floor) = self.images.get(floor) else {
            bail!("Tried to set image for floor {floor} that doesn't exist.")
        };

        // Store the new image
        floor.image.store(Arc::new(image));

        Ok(())
    }

    // Return a copy of the image bytes RefCell for a specific floor.
    //
    // Returns `None` if the requested floor doesn't exist.
    pub fn get_floor_image_bytes(&self, floor: usize) -> Option<Bytes> {
        let floor = self.images.get(floor)?;
        Some((**floor.image.load()).clone())
    }
}

/// The rendered image for a single floor in an [`ArcSwap`] for serving.
///
/// ArcSwap allows us to always get a successful read, while the background worker may write the
/// image data. `ArcSwap` then atomically swaps to the new state once the writer is done.
///
/// The image bytes live in a [`Bytes`] struct, which is a reference counter and allows us to pass
/// the bytes around without having to copy it.
#[derive(Debug)]
pub struct RenderedImage {
    image: ArcSwap<Bytes>,
}

impl RenderedImage {
    /// Create a new rendered Image with an empty byte vector.
    pub fn new_empty() -> Self {
        Self {
            image: ArcSwap::new(Arc::new(Bytes::new())),
        }
    }
}

/// Shared application state stored on the Axum router.
#[derive(Debug, Clone)]
pub struct AppState {
    pub db: DatabaseConnection,
    pub config: ServerConfig,
    /// The public key that's used to verify the authenticity of signed identity UUIDs.
    pub verifier: VerifyingKey,

    /// All mpsc senders for the various workers.
    pub pixel_senders: PixelSenders,

    pub rendered_images: Arc<RenderedImages>,
}

impl AppState {
    /// Create a new application state bundle.
    pub fn new(
        db: DatabaseConnection,
        config: ServerConfig,
        verifier: VerifyingKey,
        pixel_senders: PixelSenders,
        rendered_images: Arc<RenderedImages>,
    ) -> Self {
        AppState {
            db,
            config,
            verifier,
            pixel_senders,
            rendered_images,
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
