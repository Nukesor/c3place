#![allow(dead_code)]

use std::{sync::Arc, time::Duration};

use api_types::Palette;
use axum::body::Bytes;
use shared::{Config, eyre_prelude::*, log_prelude::*};
use tokio::{
    sync::mpsc::Receiver,
    time::{Instant, sleep_until, timeout_at},
};

use crate::{image::Canvas, state::RenderedImages};

pub type Pixel = (u16, u16, Palette);

/// A render worker that sets pixels on the canvas, and renders the canvas every few minutes.
pub struct Renderer {
    /// The floor this renderer renders for.
    floor: usize,
    /// The floor this renderer renders for.
    rendered_images: Arc<RenderedImages>,
    /// The canvas to draw on and render from
    pub canvas: Canvas,
    /// When the canvas was las rendered
    last_render: Instant,
    /// The mpsc receiver for pixels that were set by users..
    receiver: Receiver<Pixel>,
    /// At which interval the canvas should be redrawn in seconds.
    redraw_interval: u64,
}

impl Renderer {
    pub fn new(
        config: &Config,
        floor: usize,
        rx: Receiver<Pixel>,
        rendered_images: Arc<RenderedImages>,
    ) -> Self {
        let canvas = &config.canvas;
        Self {
            floor,
            rendered_images,
            canvas: Canvas::new(
                canvas.tile_size,
                canvas.tiles_amount_x,
                canvas.tiles_amount_y,
                canvas.quality,
                canvas.method,
            ),
            last_render: Instant::now() - Duration::from_hours(1),
            receiver: rx,
            redraw_interval: canvas.redraw_interval,
        }
    }

    /// The entry point for the renderer worker.
    pub async fn run(&mut self) {
        let Err(error) = self.run_internal().await;

        error!(
            "Got critical error in canvas render worker {}. Killing server:\n{error}",
            self.floor
        );
        panic!("Critical error, shutting down server.")
    }

    pub async fn run_internal(&mut self) -> Result<!> {
        // Query for pixels every few milliseconds.
        let mut longest_sleep = Instant::now() + Duration::from_millis(50);
        let mut updates = Vec::new();
        let redraw_interval = Duration::from_secs(self.redraw_interval);
        loop {
            // Bulk get the items from the receiver.
            // For the case that no new pixels are set for a long time, stop waiting if the next
            // redraw is due, so that updated render always shows.
            let next_render = self.last_render + redraw_interval;
            let _ = timeout_at(next_render, self.receiver.recv_many(&mut updates, 5000)).await;
            for pixel in updates.drain(..) {
                if let Err(error) =
                    self.canvas
                        .set_pixel(pixel.0 as usize, pixel.1 as usize, pixel.2.to_color())
                {
                    error!("Got error while setting pixel {pixel:?}:\n{error}");
                }
            }

            // Render the canvas every few seconds and update writer
            if self.last_render.elapsed() >= redraw_interval {
                self.full_render()?;
                self.last_render = Instant::now();
            }

            // Sleep and set the next sleep deadline.
            sleep_until(longest_sleep).await;
            longest_sleep = Instant::now() + Duration::from_millis(50);
        }
    }

    // Render the whole canvas and update the global image state.
    pub fn full_render(&mut self) -> Result<()> {
        let image_bytes = self.canvas.encode().wrap_err(
            "Failed to render image. This should always work and we consider this critical.",
        )?;

        self.rendered_images
            .as_ref()
            .set_floor_image(self.floor, Bytes::from(image_bytes))?;

        Ok(())
    }
}
