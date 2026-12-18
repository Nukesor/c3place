use std::time::Duration;

use api_types::{Palette, Pixel};
use color_eyre::{Result, eyre::Context};
use rstest::*;
use tokio::time::timeout;

use crate::common::prelude::*;

mod pixel_updates {
    use super::*;

    /// Test that a pixel can be set via the pixel socket is then pushed to an update websocket of
    /// the same floor.
    #[rstest]
    #[tokio::test]
    async fn test_set_pixel_is_pushed_to_update_socket(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;

        // Subscribe first, as only pixels that are set afterwards are received.
        let mut update_socket = ctx.client.connect_pixel_update_socket(0).await?;

        let mut pixel_socket = identity.client.connect_pixel_socket().await?;
        pixel_socket.set_pixel(0, 3, 7, Palette::Red).await?;

        let update = timeout(Duration::from_secs(5), update_socket.next_update())
            .await
            .wrap_err("Timed out while waiting for the pixel update")??;
        assert_eq!(update, Some(vec![Pixel::new(3, 7, Palette::Red)]));

        ctx.cleanup().await
    }
}
