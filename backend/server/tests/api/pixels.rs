use std::time::Duration;

use api_client::pixel::PixelSocket;
use api_types::{Palette, Pixel, SetPixelResponse};
use color_eyre::{
    Result,
    eyre::{Context, OptionExt},
};
use rstest::*;
use tokio::time::{sleep, timeout};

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

        // The first message is the rendered image of the floor.
        let image = timeout(Duration::from_secs(5), update_socket.initial_image())
            .await
            .wrap_err("Timed out while waiting for the initial image")??;
        assert!(!image.is_empty(), "Expected a rendered image");

        let mut pixel_socket = identity.client.connect_pixel_socket().await?;
        pixel_socket.set_pixel(0, 3, 7, Palette::Red).await?;

        let update = timeout(Duration::from_secs(5), update_socket.next_update())
            .await
            .wrap_err("Timed out while waiting for the pixel update")??;
        assert_eq!(update, Some(vec![Pixel::new(3, 7, Palette::Red)]));

        ctx.cleanup().await
    }

    /// Test that setting a pixel on a place where the same color is already set, doesn't use up
    /// contingent.
    #[rstest]
    #[tokio::test]
    async fn test_duplicate_pixel_keeps_contingent(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;

        let mut update_socket = ctx.client.connect_pixel_update_socket(0).await?;
        timeout(Duration::from_secs(5), update_socket.initial_image())
            .await
            .wrap_err("Timed out while waiting for the initial image")??;

        let mut pixel_socket = identity.client.connect_pixel_socket().await?;
        let mut contingents = Vec::new();
        for _ in 0..2 {
            pixel_socket.set_pixel(0, 3, 7, Palette::Red).await?;
            let response = timeout(Duration::from_secs(5), pixel_socket.next_response())
                .await
                .wrap_err("Timed out while waiting for the pixel response")??;
            let Some(SetPixelResponse::Success { contingent, .. }) = response else {
                panic!("Expected the pixel to be set, got {response:?}");
            };
            contingents.push(contingent);

            // Give the renderer some time to set the pixel.
            sleep(Duration::from_millis(200)).await;
        }
        assert_eq!(contingents[0], contingents[1]);

        ctx.cleanup().await
    }
}

mod pixel_info {
    use super::*;

    /// Set a pixel and wait until it has been persisted and pushed to the update socket.
    async fn set_pixel_and_wait(
        ctx: &TestContext,
        identity: &TestIdentity,
        color: Palette,
    ) -> Result<()> {
        let mut update_socket = ctx.client.connect_pixel_update_socket(0).await?;
        timeout(Duration::from_secs(5), update_socket.initial_image())
            .await
            .wrap_err("Timed out while waiting for the initial image")??;

        let mut pixel_socket = identity.client.connect_pixel_socket().await?;
        pixel_socket.set_pixel(0, 3, 7, color).await?;

        timeout(Duration::from_secs(5), update_socket.next_update())
            .await
            .wrap_err("Timed out while waiting for the pixel update")??;

        Ok(())
    }

    /// Test that the pixel info always points to the identity that painted a position last.
    #[rstest]
    #[tokio::test]
    async fn test_pixel_info_returns_latest_painter(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let first_identity = create_identity(&ctx).await?;
        let second_identity = create_identity(&ctx).await?;

        // Nobody painted the pixel yet.
        let info = ctx.client.pixel_info(0, 3, 7).await?;
        assert_eq!(info.number_id, None);

        set_pixel_and_wait(&ctx, &first_identity, Palette::Red).await?;
        let first_painter = ctx.client.pixel_info(0, 3, 7).await?.number_id;
        assert!(
            first_painter.is_some(),
            "Expected the pixel to have a painter"
        );

        // Overpainting the pixel changes the painter.
        set_pixel_and_wait(&ctx, &second_identity, Palette::Blue).await?;
        let second_painter = ctx.client.pixel_info(0, 3, 7).await?.number_id;
        assert!(
            second_painter.is_some(),
            "Expected the pixel to have a painter"
        );
        assert_ne!(first_painter, second_painter);

        ctx.cleanup().await
    }
}

mod identities_in_rectangle {
    use c3place_db::{DbClient, models::pixel};
    use sea_orm::ActiveValue::Set;

    use super::*;

    fn pixel(floor: i16, x: i16, y: i16, identity_id: i32) -> pixel::ActiveModel {
        pixel::ActiveModel {
            floor: Set(floor),
            x: Set(x),
            y: Set(y),
            color: Set(0),
            identity_id: Set(identity_id),
            ..Default::default()
        }
    }

    /// Test that only the latest painters of the positions inside of the rectangle are returned.
    #[rstest]
    #[tokio::test]
    async fn test_returns_unique_latest_painters(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let db = DbClient::from_db(&ctx.db).await?;
        let mut ids = Vec::new();
        for _ in 0..5 {
            let identity = create_identity(&ctx).await?;
            ids.push(db.get_identity(identity.uuid).await?.number_id);
        }
        let [overpainted, inside, edge, outside, other_floor] = ids[..] else {
            unreachable!()
        };

        db.insert_pixels(vec![
            // This identity only owns a pixel that's overpainted later on.
            pixel(0, 10, 10, overpainted),
            pixel(0, 10, 10, inside),
            pixel(0, 11, 12, inside),
            // The last position that's still part of the rectangle.
            pixel(0, 14, 13, edge),
            // The positions right behind and in front of the rectangle's borders.
            pixel(0, 15, 13, outside),
            pixel(0, 14, 14, outside),
            pixel(0, 9, 10, outside),
            pixel(1, 10, 10, other_floor),
        ])
        .await?;

        let mut expected = vec![inside, edge];
        expected.sort_unstable();
        assert_eq!(db.identities_in_rectangle(0, 10, 10, 5, 4).await?, expected);

        ctx.cleanup().await
    }
}

mod spam_prevention {
    use super::*;

    /// Send a pixel request and wait for the response of the server.
    async fn request_pixel(socket: &mut PixelSocket, x: u16) -> Result<SetPixelResponse> {
        socket.set_pixel(0, x, 7, Palette::Red).await?;

        timeout(Duration::from_secs(5), socket.next_response())
            .await
            .wrap_err("Timed out while waiting for the pixel response")??
            .ok_or_eyre("Pixel socket closed unexpectedly")
    }

    /// Test that message spamming results in an accumulating timeout.
    #[rstest]
    #[tokio::test]
    async fn test_timeout_increases_with_repeated_spam(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;
        let limit = &ctx.config.rate_limit;

        let identity = create_identity(&ctx).await?;
        let mut socket = identity.client.connect_pixel_socket().await?;

        // Use up the available contingent.
        for x in 0..limit.contingent {
            let response = request_pixel(&mut socket, x as u16).await?;
            assert!(
                matches!(response, SetPixelResponse::Success { .. }),
                "Expected the pixel to be set, got {response:?}"
            );
        }

        // Requests without contingent should be tolerated up to the threshold.
        for _ in 0..limit.requests_per_interval {
            let response = request_pixel(&mut socket, 0).await?;
            assert!(
                matches!(response, SetPixelResponse::TooEarly(_)),
                "Expected a too early response, got {response:?}"
            );
        }

        // Every further request results in an accumulating timeout.
        let SetPixelResponse::TooManyRequests(first_timeout) =
            request_pixel(&mut socket, 0).await?
        else {
            panic!("Expected a timeout for the first request above the threshold");
        };
        let SetPixelResponse::TooManyRequests(second_timeout) =
            request_pixel(&mut socket, 0).await?
        else {
            panic!("Expected a timeout for the second request above the threshold");
        };

        // The second timeout is stacked on top of the first one.
        let timeout_millis = limit.timeout_seconds * 1000;
        // We add a bit of a range to it, since the result seems to flake around +-1ms
        assert!(
            second_timeout > first_timeout + timeout_millis - 10
                && second_timeout < first_timeout + timeout_millis + 10
        );

        ctx.cleanup().await
    }
}
