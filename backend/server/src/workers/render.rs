#![allow(dead_code)]

use std::time::Duration;

use shared::{Config, log_prelude::*};
use tokio::{
    sync::mpsc::Receiver,
    time::{Instant, sleep_until},
};

use crate::image::Canvas;

pub type Pixel = (u16, u16, u32);

/// A render worker that sets pixels on the canvas, and renders the canvas every few minutes.
pub struct Renderer {
    /// The canvas to draw on and render from
    canvas: Canvas,
    /// When the canvas was las rendered
    last_render: Instant,
    /// The mpsc receiver for pixels that were set by users..
    receiver: Receiver<Pixel>,
    /// At which interval the canvas should be redrawn in seconds.
    redraw_interval: u64,
}

impl Renderer {
    pub fn new(config: &Config, rx: Receiver<Pixel>) -> Self {
        let canvas = &config.canvas;
        Self {
            canvas: Canvas::new(
                canvas.tile_size,
                canvas.tiles_amount_x,
                canvas.tiles_amount_y,
                canvas.quality,
                canvas.method,
            ),
            last_render: Instant::now() - Duration::from_hours(1),
            receiver: rx,
            redraw_interval: 30,
        }
    }

    pub async fn run(&mut self) {
        // Query for pixels every few milliseconds.
        let mut longest_sleep = Instant::now() + Duration::from_millis(50);
        let mut updates = Vec::new();
        loop {
            // Bulk get the items from the receiver
            self.receiver.recv_many(&mut updates, 5000).await;
            for pixel in updates.drain(..) {
                if let Err(error) =
                    self.canvas
                        .set_pixel(pixel.0 as usize, pixel.1 as usize, pixel.2)
                {
                    error!("Got error while setting pixel {pixel:?}:\n{error}");
                }
            }

            if Instant::now() + Duration::from_secs(self.redraw_interval) > self.last_render {
                // Render logic here.
            }

            // Sleep and set the next sleep deadline.
            sleep_until(longest_sleep).await;
            longest_sleep = Instant::now() + Duration::from_millis(50);
        }
    }
}
