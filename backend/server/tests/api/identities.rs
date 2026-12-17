use c3place::extractors::IDENTITY_COOKIE;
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
        expect_code!(ctx.get_my_group(&identity.token()).await, 404);

        ctx.cleanup().await
    }

    /// A correctly signed identity that was never registered must be rejected.
    #[rstest]
    #[tokio::test]
    async fn test_unregistered_identity(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);

        expect_code!(ctx.get_my_group(&identity.token()).await, 401);

        ctx.cleanup().await
    }

    /// The cookie that's set on registration authenticates the identity without an
    /// `Authorization` header.
    #[rstest]
    #[tokio::test]
    async fn test_registration_cookie_authenticates(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);
        let response = success!(ctx.register_identity(&identity.register_request()).await);

        let set_cookie = response.header("Set-Cookie");
        let set_cookie = set_cookie.to_str()?;
        let cookie = format!("{IDENTITY_COOKIE}={}", identity.uuid);
        assert!(
            set_cookie.starts_with(&cookie),
            "Unexpected Set-Cookie header: {set_cookie}"
        );

        // The identity is accepted, but it isn't part of any group.
        let response = ctx
            .server
            .get("/api/groups/mine")
            .add_header("Cookie", cookie)
            .await;
        expect_code!(response, 404);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_without_auth_header(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        failure!(ctx.server.get("/api/groups/mine").await);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_with_invalid_token(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        failure!(ctx.get_my_group("Bearer invalid-token").await);

        ctx.cleanup().await
    }
}
