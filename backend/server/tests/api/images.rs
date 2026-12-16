use color_eyre::Result;
use image::{GenericImageView, ImageFormat};
use rstest::*;

use crate::common::prelude::*;

mod floor_image {
    use super::*;

    /// Make sure that every configured floor serves a decodable webp image with the dimensions of
    /// the canvas.
    #[rstest]
    #[tokio::test]
    async fn test_floor_image_dimensions(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (width, height) = ctx.config.canvas.dimensions();

        // Check every floor
        for floor in 0..ctx.config.canvas.floor_count {
            let response = success!(ctx.get_floor_image(floor).await);
            let bytes = response.as_bytes();

            // Make sure we got a WebP format with the correct dimensions
            assert_eq!(
                image::guess_format(bytes)?,
                ImageFormat::WebP,
                "Floor {floor} isn't served as webp"
            );
            let image = image::load_from_memory_with_format(bytes, ImageFormat::WebP)?;
            assert_eq!(
                image.dimensions(),
                (width as u32, height as u32),
                "Floor {floor} has the wrong dimensions"
            );
        }

        ctx.cleanup().await
    }

    /// Requesting a floor that doesn't exist must fail.
    #[rstest]
    #[tokio::test]
    async fn test_unknown_floor(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let response = ctx.get_floor_image(ctx.config.canvas.floor_count).await;
        expect_code!(response, 404);

        ctx.cleanup().await
    }
}
