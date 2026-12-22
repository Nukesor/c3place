use color_eyre::Result;
use rstest::*;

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
}
