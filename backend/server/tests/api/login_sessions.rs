use c3place::api::{CreateLoginSession, LoginSession, User};
use color_eyre::Result;
use rstest::*;

use crate::common::prelude::*;

mod login_sessions_create {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_login_success(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, create_user_request) = create_test_user(&ctx).await?;
        let login_request = make_login_request(&create_user_request);

        let response = ctx.login(&login_request).await;

        expect_code!(response, 201);
        let login_session = response.json::<LoginSession>();

        // Verify session ID is a valid UUID
        assert!(!login_session.id.is_nil());

        // Verify Authorization header is present
        let auth_header = response.headers().get("Authorization");
        assert!(auth_header.is_some());

        let auth_value = auth_header.unwrap().to_str().unwrap();
        assert!(auth_value.starts_with("Bearer "));
        assert!(auth_value.contains(&login_session.id.to_string()));

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn login_with_uppercase_username(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, create_user_request) = create_test_user(&ctx).await?;
        let mut login_request = make_login_request(&create_user_request);
        login_request.identifier = create_user_request.username.to_uppercase();

        expect_code!(ctx.login(&login_request).await, 201);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_login_invalid_password(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, create_user_request) = create_test_user(&ctx).await?;
        let mut login_request = make_login_request(&create_user_request);
        login_request.password = "wrong_password".to_string();

        let response = ctx.server.post("/api/v1/login").json(&login_request).await;

        expect_code!(response, 401);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_login_nonexistent_user(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let login_request = CreateLoginSession {
            identifier: "nonexistent@example.com".to_string(),
            password: "password123".to_string(),
        };

        let response = ctx.server.post("/api/v1/login").json(&login_request).await;

        expect_code!(response, 404);

        ctx.cleanup().await
    }
}

mod user_authentication {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_authenticated_request_success(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (user, create_user_request) = create_test_user(&ctx).await?;
        let login_request = make_login_request(&create_user_request);

        // Login to get session token
        let login_response = ctx.login(&login_request).await;
        let auth_header = login_response
            .headers()
            .get("Authorization")
            .unwrap()
            .to_str()
            .unwrap();

        // Use session token to make authenticated request
        let response = ctx.get_me(auth_header).await;
        expect_code!(response, 200);
        let authenticated_user = response.json::<User>();
        assert_eq!(authenticated_user.id, user.id);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_without_auth_header(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        failure!(ctx.server.get("/api/v1/users/me").await);
        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_request_with_invalid_token(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, _) = create_test_user(&ctx).await?;

        // Make request with invalid Authorization header
        failure!(ctx.get_me("Bearer invalid-token").await);

        ctx.cleanup().await
    }
}
