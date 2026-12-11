use api_types::User;
use color_eyre::Result;
use rstest::*;

use crate::common::prelude::*;

mod users_create {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_create_user(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_admin, admin_token) = ctx.create_authenticated_admin().await;

        let request = make_create_user_request();
        let user = success!(ctx.create_user(&admin_token, &request).await).json::<User>();

        assert_eq!(user.username, request.username);
        assert!(!user.id.is_nil());

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_create_user_requires_admin(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, login_token) = ctx.create_authenticated_user().await;

        let request = make_create_user_request();
        failure!(ctx.create_user(&login_token, &request).await);

        ctx.cleanup().await
    }
}

mod users_list {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_list_users(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_admin, admin_token) = ctx.create_authenticated_admin().await;

        let users = success!(ctx.list_users(&admin_token).await).json::<Vec<User>>();
        assert!(users.len() == 1);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_list_user_requires_admin(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, login_token) = ctx.create_authenticated_user().await;

        failure!(ctx.list_users(&login_token).await);

        ctx.cleanup().await
    }
}

mod users_get {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_list_users(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_admin, admin_token) = ctx.create_authenticated_admin().await;
        let (user, _) = ctx.create_authenticated_user().await;

        let response_user = success!(ctx.get_user(&admin_token, user.id).await).json::<User>();

        assert_eq!(user.username, response_user.username);
        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_list_users_requires_admin(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let (_user, login_token) = ctx.create_authenticated_user().await;
        let (user2, _) = ctx.create_authenticated_user().await;

        failure!(ctx.get_user(&login_token, user2.id).await);

        ctx.cleanup().await
    }
}
