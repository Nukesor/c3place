use api_types::{Group, RegisterIdentity};
use c3place::extractors::IDENTITY_COOKIE;
use c3place_db::DbClient;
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
        identity.register().await?;
        identity.register().await?;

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
        let foreign_signature = TestIdentity::new(&ctx).signature_base64();

        let result = ctx
            .client
            .register_identity(identity.uuid, &foreign_signature)
            .await;
        expect_code(result, 403);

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
        expect_code(identity.client.get_current_group().await, 404);

        ctx.cleanup().await
    }

    /// A banned identity is rejected, even when it registers again.
    #[rstest]
    #[tokio::test]
    async fn test_banned_identity(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let db = DbClient::from_db(&ctx.db).await?;
        let number_id = db.get_identity(identity.uuid).await?.number_id;
        assert_eq!(db.ban_identities(vec![number_id]).await?, 1);
        db.commit().await?;

        expect_code(identity.client.get_current_group().await, 401);
        expect_code(identity.client.limits().await, 401);
        expect_code(identity.register().await, 401);

        ctx.cleanup().await
    }

    /// A correctly signed identity that was never registered must be rejected.
    #[rstest]
    #[tokio::test]
    async fn test_unregistered_identity(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);

        expect_code(identity.client.get_current_group().await, 401);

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
        // Register via a raw request, as the response headers are needed.
        let request = RegisterIdentity {
            uuid: identity.uuid,
            signature: identity.signature_base64(),
        };
        let response = ctx
            .client
            .post("/api/identity")
            .json(&request)
            .send()
            .await?
            .error_for_status()?;

        let set_cookie = response
            .headers()
            .get("Set-Cookie")
            .expect("Registration should set a cookie")
            .to_str()?;
        let cookie = format!("{IDENTITY_COOKIE}={}", identity.uuid);
        assert!(
            set_cookie.starts_with(&cookie),
            "Unexpected Set-Cookie header: {set_cookie}"
        );

        // The identity is accepted, but it isn't part of any group.
        let request = ctx.client.get("/api/groups/mine").header("Cookie", cookie);
        expect_code(ctx.client.execute_json::<Group>(request).await, 404);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_without_auth_header(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        expect_failure(ctx.client.get_current_group().await);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_with_invalid_token(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let client = ctx.client_with_token("invalid-token");
        expect_failure(client.get_current_group().await);

        ctx.cleanup().await
    }
}
