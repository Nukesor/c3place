use color_eyre::Result;
use rstest::*;

use crate::common::prelude::*;

mod identities_register {
    use super::*;

    /// Registering the same identity a second time must succeed as well.
    #[rstest]
    #[tokio::test]
    async fn test_register_identity_twice(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);
        success!(ctx.register_identity(&identity.register_request()).await);
        success!(ctx.register_identity(&identity.register_request()).await);

        ctx.cleanup().await
    }

    /// A signature that belongs to another identity must be rejected.
    #[rstest]
    #[tokio::test]
    async fn test_register_with_foreign_signature(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);
        let mut request = TestIdentity::new(&ctx).register_request();
        request.uuid = identity.uuid;

        expect_code!(ctx.register_identity(&request).await, 403);

        ctx.cleanup().await
    }
}

mod identity_authentication {
    use super::*;

    /// A registered identity is authenticated without any further login.
    #[rstest]
    #[tokio::test]
    async fn test_registered_identity_is_authenticated(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;

        // The identity is accepted, but it isn't part of any group.
        expect_code!(ctx.get_me(&identity.token()).await, 404);

        ctx.cleanup().await
    }

    /// A correctly signed identity that was never registered must be rejected.
    #[rstest]
    #[tokio::test]
    async fn test_unregistered_identity(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);

        expect_code!(ctx.get_me(&identity.token()).await, 401);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_without_auth_header(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        failure!(ctx.server.get("/api/groups/me").await);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_with_invalid_token(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        failure!(ctx.get_me("Bearer invalid-token").await);

        ctx.cleanup().await
    }
}
