use c3place::image::Canvas;
use criterion::{Criterion, criterion_group, criterion_main};
use image::ImageFormat;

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

/// Used to benchmark the encode of a single tile on the canvas with custom quality/method
/// parameters.
///
/// We use a beautiful test image to test against some somewhat realistic data.
fn encode_tile(c: &mut Criterion) {
    let quality = 90.0;
    let method = 4;
    let mut canvas = Canvas::new(128, 3, 3, quality, method);
    canvas.load_tile(0, 0, test_image_pixels()).unwrap();

    c.bench_function("encode_tile", |b| {
        b.iter(|| canvas.encode_chunk(0, 0).unwrap())
    });
}

criterion_group!(benches, encode_tile);
criterion_main!(benches);
