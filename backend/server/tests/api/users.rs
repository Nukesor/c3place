use api_types::User;
use color_eyre::Result;
use rstest::*;

use crate::common::prelude::*;

mod users_create {
    use api_types::RegisterIdentity;
    use shared::identity::{create_identity, signature_to_base64};

    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_create_user(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let request = make_create_user_request(&ctx);
        let user = success!(ctx.create_user(&request).await).json::<User>();

        assert_eq!(user.username, request.username);
        assert!(!user.id.is_nil());

        ctx.cleanup().await
    }

    /// Add a second identity to an existing user.
    #[rstest]
    #[tokio::test]
    async fn test_add_identity(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let test_user = ctx.create_authenticated_user().await;

        let (identity, signature) = create_identity(&ctx.signer).unwrap();
        let request = RegisterIdentity {
            uuid: identity,
            signature: signature_to_base64(&signature),
        };
        success!(ctx.register_identity(&test_user.token, &request).await);

        ctx.cleanup().await
    }
}

mod users_list {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_list_users(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let test_admin = ctx.create_authenticated_admin().await;

        let users = success!(ctx.list_users(&test_admin.token).await).json::<Vec<User>>();
        assert!(users.len() == 1);

        ctx.cleanup().await
    }

    #[rstest]
    #[tokio::test]
    async fn test_list_user_requires_admin(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let test_user = ctx.create_authenticated_user().await;

        failure!(ctx.list_users(&test_user.token).await);

        ctx.cleanup().await
    }
}

mod users_get {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn get_me(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let test_user = ctx.create_authenticated_user().await;

        let user = success!(ctx.get_me(&test_user.token).await).json::<User>();

        assert_eq!(user.username, user.username);
        ctx.cleanup().await
    }
}
