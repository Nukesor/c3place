use std::{fs::create_dir_all, sync::Arc, time::Duration};

use api_types::{Palette, Pixel};
use axum::body::Bytes;
use c3place_db::{ActiveValue::Set, DatabaseConnection, DbClient, models::pixel};
use shared::{Config, config::CanvasConfig, eyre_prelude::*, log_prelude::*};
use tokio::{
    fs,
    sync::{broadcast, mpsc::Receiver},
    time::{Instant, sleep, sleep_until, timeout_at},
};

use crate::{
    image::Canvas,
    state::{CanvasCache, RenderedImages},
};

/// A render worker that sets pixels on the canvas, and renders the canvas every few minutes.
pub struct Renderer {
    /// The canvas config
    config: CanvasConfig,
    /// The floor this renderer renders for.
    floor: usize,
    /// Database handle that's required to persist pixels and rendered image entries.
    db: DatabaseConnection,
    /// The shared image state that's updated after each render.
    rendered_images: RenderedImages,
    /// The id of the last pixel that has been written to the database.
    last_pixel_id: Option<i32>,
    /// The canvas to draw on and render from
    pub canvas: Canvas,
    /// The canvas cache
    pub canvas_cache: CanvasCache,
    /// When the canvas was last rendered
    last_render: Instant,
    /// The mpsc receiver for pixels that were set by users.
    receiver: Receiver<(i32, Pixel)>,
    /// The sender to broadcast persisted pixels to the update websockets of this floor.
    update_sender: broadcast::Sender<Pixel>,
    /// At which interval the canvas should be redrawn in seconds.
    redraw_interval: u64,
}

impl Renderer {
    pub fn new(
        config: &Config,
        floor: usize,
        db: DatabaseConnection,
        rx: Receiver<(i32, Pixel)>,
        canvas_cache: CanvasCache,
        update_sender: broadcast::Sender<Pixel>,
        rendered_images: RenderedImages,
    ) -> Self {
        let canvas = &config.canvas;
        Self {
            config: config.canvas.clone(),
            floor,
            db,
            rendered_images,
            last_pixel_id: None,
            canvas: Canvas::new(
                canvas.tile_size,
                canvas.tiles_amount_x,
                canvas.tiles_amount_y,
                canvas.quality,
                canvas.method,
            ),
            canvas_cache,
            last_render: Instant::now() - Duration::from_hours(1),
            receiver: rx,
            update_sender,
            redraw_interval: canvas.redraw_interval,
        }
    }

    /// The entry point for the renderer worker.
    pub async fn run(&mut self) {
        let Err(error) = self.run_internal().await;

        error!(
            "Got critical error in canvas render worker {}. Killing server:\n{error:?}",
            self.floor
        );
        // Kill the whole process, as nothing works without the renderer
        std::process::exit(1);
    }

    pub async fn run_internal(&mut self) -> Result<!> {
        // For warmup, create the directory for the rendered floor images.
        let path = self.config.image_location(self.floor, 0)?;
        let parent = path.parent().expect("Path has a parent");
        create_dir_all(parent).expect("Failed to create rendered image directory");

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
            let mut pixel_models = Vec::with_capacity(updates.len());
            let mut set_pixels = Vec::with_capacity(updates.len());
            for (identity_id, pixel) in updates.drain(..) {
                if let Err(error) = self.canvas.set_pixel(
                    pixel.x as usize,
                    pixel.y as usize,
                    pixel.color.to_color(),
                ) {
                    error!("Got error while setting pixel {pixel:?}:\n{error}");
                    continue;
                }

                pixel_models.push(pixel::ActiveModel {
                    floor: Set(self.floor as i16),
                    x: Set(pixel.x as i16),
                    y: Set(pixel.y as i16),
                    color: Set(pixel.color as i16),
                    identity_id: Set(identity_id),
                    ..Default::default()
                });
                set_pixels.push(pixel);
            }
            // Bulk-insert pixels into the DB.
            // This should happen first, in case something went wrong with the render logic.
            self.persist_pixels(pixel_models).await?;

            // Broadcast the pixels to all update websockets of this floor.
            // This must happens after the pixels are persisted, so that a websocket that subscribes
            // during its initial sync finds every pixel that's either in the database or in the
            // broadcast.
            for pixel in set_pixels {
                let _ = self.update_sender.send(pixel);
            }

            self.canvas_cache[self.floor].store(Arc::new(self.canvas.clone()));

            // Render the canvas every few seconds and update writer
            if self.last_render.elapsed() >= redraw_interval {
                // Only render if at least one pixel has been set since the last render.
                if let Some(last_pixel_id) = self.last_pixel_id {
                    self.full_render(last_pixel_id).await?;
                    self.last_render = Instant::now();
                    // Clear the last pixel id after the render
                    self.last_pixel_id = None;
                }
            }

            // Sleep and set the next sleep deadline.
            sleep_until(longest_sleep).await;
            longest_sleep = Instant::now() + Duration::from_millis(50);
        }
    }

    /// Restore canvas from database entries and the rendered images folder.
    ///
    /// The last rendered image is decoded onto the canvas and all pixels that were persisted
    /// after that render are replayed on top of it.
    ///
    /// If no render exists yet, an empty canvas is published.
    pub async fn restore_canvas(&mut self) -> Result<()> {
        let db = DbClient::from_db(&self.db)
            .await
            .wrap_err("Failed to start transaction for canvas restoration")?;

        let last_render = db
            .last_rendered_image(self.floor as i16)
            .await
            .wrap_err("Failed to read last rendered image from DB")?;

        // If there doesn't exist a render yet, serve an empty empty canvas.
        let Some(last_render) = last_render else {
            let image_bytes = self
                .canvas
                .encode()
                .wrap_err("Failed to encode the empty canvas")?;

            self.rendered_images
                .set_floor_image(self.floor, 0, Bytes::from(image_bytes))?;

            return Ok(());
        };

        // Get all pixels that were set after the render.
        let pixels = db
            .pixels_for_floor_after(last_render.last_pixel_id, self.floor as i16)
            .await
            .wrap_err("Failed to read last updated pixels from DB")?;

        // Get the path to the last image
        let image_path = self.config.image_location(self.floor, last_render.id)?;
        let image_bytes = fs::read(&image_path).await.wrap_err_with(|| {
            format!("Failed to read image for canvas restoration at path: {image_path:?}")
        })?;

        // Decode the image onto the canvas
        self.canvas
            .load_webp(&image_bytes)
            .wrap_err_with(|| format!("Failed to restore canvas from image: {image_path:?}"))?;

        // Replay all pixels that aren't part of the image yet.
        for pixel in &pixels {
            let color = u8::try_from(pixel.color)
                .ok()
                .and_then(|color| Palette::try_from(color).ok());
            let Some(color) = color else {
                error!("Skipping pixel with unknown color: {pixel:?}");
                continue;
            };

            if let Err(error) =
                self.canvas
                    .set_pixel(pixel.x as usize, pixel.y as usize, color.to_color())
            {
                error!("Got error while replaying pixel {pixel:?}:\n{error}");
            }
        }

        // Do a full redraw if any additional pixels existed
        if let Some(pixel) = pixels.last() {
            self.full_render(pixel.id).await?;
        } else {
            // If no additional pixel exist, just serve the full restored image.
            self.rendered_images.set_floor_image(
                self.floor,
                last_render.id,
                Bytes::from(image_bytes),
            )?;
        }

        info!(
            "Restored canvas for floor {} from render {} and replayed {} pixels",
            self.floor,
            last_render.id,
            pixels.len()
        );

        Ok(())
    }

    /// Bulk-insert a chunk of pixels into the pixel history and remember the last inserted id.
    async fn persist_pixels(&mut self, pixels: Vec<pixel::ActiveModel>) -> Result<()> {
        if pixels.is_empty() {
            return Ok(());
        }

        // Retry inserts a few times in case we're connection starved.
        let mut attempt = 1;
        let attempts = 3;
        let last_pixel_id = loop {
            match self.insert_pixels(pixels.clone()).await {
                Ok(last_pixel_id) => break last_pixel_id,
                Err(error) if attempt < attempts => {
                    warn!(
                        "Attempt {attempt}/{attempts} to persist pixels of floor {} failed, retrying:\n{error:?}",
                        self.floor
                    );
                    attempt += 1;
                    sleep(Duration::from_millis(500)).await;
                }
                Err(error) => return Err(error),
            }
        };

        if last_pixel_id.is_some() {
            self.last_pixel_id = last_pixel_id;
        }

        Ok(())
    }

    /// Insert the pixels in a single transaction and return the id of the last inserted pixel.
    async fn insert_pixels(&self, pixels: Vec<pixel::ActiveModel>) -> Result<Option<i32>> {
        let db = DbClient::from_db(&self.db)
            .await
            .wrap_err("Failed to start transaction for pixel insert")?;
        let last_pixel_id = db
            .insert_pixels(pixels)
            .await
            .wrap_err("Failed to bulk-insert pixels")?;
        db.commit()
            .await
            .wrap_err("Failed to commit pixel insert")?;

        Ok(last_pixel_id)
    }

    /// Rendering logic.
    ///
    /// - Render the whole canvas
    /// - Update the global image state
    /// - Record the render in the database together with the last pixel that's part of the image
    pub async fn full_render(&mut self, last_pixel_id: i32) -> Result<()> {
        let image_bytes = self.canvas.encode().wrap_err(
            "Failed to render image. This should always work and we consider this critical.",
        )?;

        // Retry inserts a few times in case we're connection starved.
        let mut attempt = 1;
        let attempts = 3;
        let render_id = loop {
            match self.store_render(last_pixel_id, &image_bytes).await {
                Ok(render_id) => break render_id,
                Err(error) if attempt < attempts => {
                    warn!(
                        "Attempt {attempt}/{attempts} to store the render of floor {} failed, retrying:\n{error:?}",
                        self.floor
                    );
                    attempt += 1;
                    sleep(Duration::from_millis(500)).await;
                }
                Err(error) => return Err(error),
            }
        };

        self.rendered_images
            .set_floor_image(self.floor, render_id, Bytes::from(image_bytes))?;

        Ok(())
    }

    /// Record a render in the database, write its image to disk and return the id of the render.
    async fn store_render(&mut self, last_pixel_id: i32, image_bytes: &[u8]) -> Result<i32> {
        let db = DbClient::from_db(&self.db)
            .await
            .wrap_err("Failed to start transaction for rendered image entry")?;

        // Get the rendered image ID and use it for the filename.
        let rendered_image = db
            .create_rendered_image(self.floor as i16, last_pixel_id)
            .await
            .wrap_err("Failed to create rendered image entry")?;

        let render_id = rendered_image.id;

        // Write the image to disk.
        // We can safely unwrap here, as the location was set when the worker was started.
        let path = self.config.image_location(self.floor, render_id).unwrap();
        fs::write(path, image_bytes)
            .await
            .wrap_err("Failed to write rendered image to disk.")?;

        db.commit()
            .await
            .wrap_err("Failed to commit rendered image entry")?;

        Ok(render_id)
    }
}
