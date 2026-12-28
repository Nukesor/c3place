use std::time::Duration;

use api_types::Palette;
use color_eyre::{Result, eyre::Context};
use rstest::*;
use tokio::time::timeout;

use crate::common::prelude::*;

mod get {
    use super::*;

    /// Request the global rate limit config
    #[rstest]
    #[tokio::test]
    async fn test_limits(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let limits = ctx.client.limits().await?;

        assert_eq!(
            limits.seconds_per_pixel,
            ctx.config.rate_limit.seconds_per_pixel
        );

        ctx.cleanup().await
    }

    /// Test that the stats count registered identities and persisted pixels.
    #[rstest]
    #[tokio::test]
    async fn test_stats(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let stats = ctx.client.stats().await?;
        assert_eq!(stats.users, 0);
        assert_eq!(stats.pixels, 0);

        let identity = create_identity(&ctx).await?;
        create_identity(&ctx).await?;

        // The pixel is pushed to the update socket once it has been persisted.
        let mut update_socket = ctx.client.connect_pixel_update_socket(0).await?;
        timeout(Duration::from_secs(5), update_socket.initial_image())
            .await
            .wrap_err("Timed out while waiting for the initial image")??;

        let mut pixel_socket = identity.client.connect_pixel_socket().await?;
        pixel_socket.set_pixel(0, 3, 7, Palette::Red).await?;

        timeout(Duration::from_secs(5), update_socket.next_update())
            .await
            .wrap_err("Timed out while waiting for the pixel update")??;

        let stats = ctx.client.stats().await?;
        assert_eq!(stats.users, 2);
        assert_eq!(stats.users_in_last_hour, 2);
        assert_eq!(stats.pixels, 1);
        assert_eq!(stats.pixel_rate, 1);

        ctx.cleanup().await
    }
}
