use c3place::image::Canvas;
use criterion::{Criterion, criterion_group, criterion_main};
use image::ImageFormat;
use shared::config::CanvasConfig;

const TEST_IMAGE: &[u8] = include_bytes!("test.png");

/// Decode the test image into the `Vec<u32>` representation we need for libwebp-sys.
fn test_image_pixels() -> Vec<u32> {
    let image = image::load_from_memory_with_format(TEST_IMAGE, ImageFormat::Png)
        .expect("test image should be valid png")
        .into_rgb8();

    image
        .pixels()
        .map(|pixel| {
            let [red, green, blue] = pixel.0;
            u32::from_be_bytes([0xFF, red, green, blue])
        })
        .collect()
}

/// Create a canvas with the given amount of tiles, where every tile is filled with the test image.
fn test_canvas(tiles_amount_x: usize, tiles_amount_y: usize) -> Canvas {
    // Use the default [`CanvasConfig`] encoding parameters.
    let config = CanvasConfig::default();
    let mut canvas = Canvas::new(
        config.tile_size,
        tiles_amount_x,
        tiles_amount_y,
        config.quality,
        config.method,
    );

    let pixels = test_image_pixels();
    for x in 0..tiles_amount_x {
        for y in 0..tiles_amount_y {
            canvas.load_tile(x, y, pixels.clone()).unwrap();
        }
    }

    canvas
}

/// Benchmark the encode of a single tile on the canvas.
///
/// We use a beautiful test image to test against some somewhat realistic data.
fn encode_tile(c: &mut Criterion) {
    let mut canvas = test_canvas(3, 3);

    c.bench_function("encode_tile", |b| {
        b.iter(|| canvas.encode_chunk(0, 0).unwrap())
    });
}

/// Benchmark the encode of a whole canvas as a single image.
fn encode_canvas(c: &mut Criterion) {
    let config = CanvasConfig::default();
    let mut canvas = test_canvas(config.tiles_amount_x, config.tiles_amount_y);

    c.bench_function("encode_canvas", |b| b.iter(|| canvas.encode().unwrap()));
}

criterion_group!(benches, encode_tile, encode_canvas);
criterion_main!(benches);
