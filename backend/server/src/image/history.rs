use std::{
    fs::{create_dir_all, write},
    path::PathBuf,
};

use c3place_db::DbClient;
use chrono::{DateTime, TimeDelta, Utc};
use indicatif::{ProgressBar, ProgressStyle};
use sea_orm::Database;
use shared::{Config, eyre_prelude::*};

use crate::image::Canvas;

/// Create a history of images in a regular interval.
pub async fn render_history(
    config: &Config,
    floor: i16,
    start: DateTime<Utc>,
    end: DateTime<Utc>,
    output: PathBuf,
    secs_per_frame: usize,
) -> Result<()> {
    if !output.exists() || !output.is_dir() {
        bail!("Path {output:?} is not a directory");
    }

    let db = Database::connect(&config.database_url)
        .await
        .wrap_err("Failed to connect to database")?;
    let client = DbClient::from_db(&db).await?;

    println!("Replaying history for canvas till start for {floor}");
    let mut canvas = Canvas::new(
        config.canvas.tile_size,
        config.canvas.tiles_amount_x,
        config.canvas.tiles_amount_y,
        config.canvas.quality,
        config.canvas.method,
    );
    let initial_pixels = client.pixels_for_floor_until(floor, start).await?;
    for pixel in initial_pixels {
        canvas
            .set_pixel_from_model(&pixel)
            .wrap_err(format!("Failed to set pixel: {pixel:?}"))?;
    }

    println!("Rendering floor {floor}");
    let mut frame_start = start;
    let interval = TimeDelta::try_seconds(secs_per_frame as i64).wrap_err("Invalid time delta")?;

    // Init the progress bar
    let steps = (end - start).as_seconds_f64() / secs_per_frame as f64;
    let progress_bar = ProgressBar::new(steps as u64);
    progress_bar .set_style(
            ProgressStyle::with_template(
                "{spinner:.green} [{elapsed_precise}] [{bar:80.cyan/blue}] {pos}/{len} (ETA: {eta}) {msg}",
            )
            .unwrap()
            .progress_chars("█▉▊▋▌▍▎▏ "),
        );

    // Save the last frame in case nothing happened.
    // We don't need to re-render in that case;
    let last_frame: Option<Vec<u8>> = None;
    loop {
        let mut frame_end = frame_start + interval;
        // Check if we reached the end.
        // If we did, clamp the last interval to the specified end.
        if frame_end > end {
            frame_end = end;
        }

        // Get the new pixels for the current frame
        let pixels = client
            .pixels_for_floor_interval(floor, frame_start, frame_end)
            .await?;

        // Set all pixels on the canvas
        let mut pixels_set = false;
        for pixel in pixels {
            canvas
                .set_pixel_from_model(&pixel)
                .wrap_err(format!("Failed to set pixel: {pixel:?}"))?;
            pixels_set = true;
        }

        // If no pixel was set, re-use the previous frame
        let image = if !pixels_set && let Some(image) = &last_frame {
            image.clone()
        } else {
            // Otherwise render the canvas
            canvas.encode().wrap_err("Failed to encode image")?
        };

        // Make sure the target dirs exist.
        let output_dir = output.join(format!("floor_{floor}"));
        if !output_dir.exists() {
            create_dir_all(&output_dir).wrap_err("Failed to create output dir")?;
        }

        // Write the image to disk.
        let path = output_dir.join(format!("{}.webp", frame_start.format("%F_%T")));
        write(&path, image).wrap_err(format!("Failed writing image to path {path:?}"))?;

        // Our exit condition, stop when we reached the end.
        if frame_end == end {
            break;
        }

        // Set the begin of the next frame to the current end.
        frame_start = frame_end;
        progress_bar.inc(1);
    }
    progress_bar.finish();

    Ok(())
}
