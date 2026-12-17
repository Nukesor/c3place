use api_types::{CreateGroupSession, Group, GroupSession};
use c3place::extractors::GROUP_SESSION_COOKIE;
use color_eyre::Result;
use rstest::*;
use uuid::Uuid;

use crate::common::prelude::*;

mod group_sessions_create {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_login_success(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (_group, create_group_request) = create_test_group(&ctx, &identity).await?;
        let login_request = make_login_request(&create_group_request);

        let response = ctx.login(&login_request).await;

        expect_code!(response, 201);
        let group_session = response.json::<GroupSession>();

        // Verify session ID is a valid UUID
        assert!(!group_session.id.is_nil());

        // Verify the session cookie is present
        let cookie_header = response.headers().get("Set-Cookie");
        assert!(cookie_header.is_some());

        let cookie_value = cookie_header.unwrap().to_str().unwrap();
        assert!(cookie_value.starts_with(&format!("{GROUP_SESSION_COOKIE}={}", group_session.id)));

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn login_with_uppercase_name(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (_group, create_group_request) = create_test_group(&ctx, &identity).await?;
        let mut login_request = make_login_request(&create_group_request);
        login_request.identifier = create_group_request.name.to_uppercase();

        expect_code!(ctx.login(&login_request).await, 201);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_login_invalid_password(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (_group, create_group_request) = create_test_group(&ctx, &identity).await?;
        let mut login_request = make_login_request(&create_group_request);
        login_request.password = "wrong_password".to_string();

        expect_code!(ctx.login(&login_request).await, 401);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_login_nonexistent_group(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let login_request = CreateGroupSession {
            identifier: "nonexistent".to_string(),
            password: "password123".to_string(),
        };

        expect_code!(ctx.login(&login_request).await, 404);

        ctx.cleanup().await
    }
}

mod group_authentication {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_authenticated_request_success(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (group, create_group_request) = create_test_group(&ctx, &identity).await?;

        // Login to get the session cookie
        let session_cookie = login_test_group(&ctx, &create_group_request).await?;

        // Use the session cookie to make an authenticated request
        let response = ctx.get_group(&session_cookie, group.id).await;
        expect_code!(response, 200);
        assert_eq!(response.json::<Group>(), group);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_without_session_cookie(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (group, _) = create_test_group(&ctx, &identity).await?;

        let response = ctx.server.get(&format!("/api/groups/{}", group.id)).await;
        expect_code!(response, 401);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_with_unknown_session(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (group, _) = create_test_group(&ctx, &identity).await?;

        // Make request with a session that doesn't exist
        let session_cookie = format!("{GROUP_SESSION_COOKIE}={}", Uuid::new_v4());
        expect_code!(ctx.get_group(&session_cookie, group.id).await, 401);

        ctx.cleanup().await
    }
}
