use api_types::Group;
use color_eyre::Result;
use rstest::*;

use crate::common::prelude::*;

mod groups_create {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_create_group(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;

        let request = make_create_group_request();
        let group = success!(ctx.create_group(&identity, &request).await).json::<Group>();

        assert_eq!(group.name, request.name);
        assert!(!group.id.is_nil());

        // The identity is now part of the group.
        let current_group = success!(ctx.get_me(&identity.token()).await).json::<Group>();
        assert_eq!(current_group, group);

        ctx.cleanup().await
    }

    /// An identity that was never registered must not be able to create a group.
    #[rstest]
    #[tokio::test]
    async fn test_create_group_with_unregistered_identity(
        #[future] test_context: TestContext,
    ) -> Result<()> {
        let ctx = test_context.await;

        let identity = TestIdentity::new(&ctx);

        let request = make_create_group_request();
        expect_code!(ctx.create_group(&identity, &request).await, 401);

        // No group has been created.
        let groups = success!(ctx.list_groups().await).json::<Vec<Group>>();
        assert!(groups.is_empty());

        ctx.cleanup().await
    }
}

mod groups_list {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_list_groups(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (group, _) = create_test_group(&ctx, &identity).await?;

        let groups = success!(ctx.list_groups().await).json::<Vec<Group>>();
        assert_eq!(groups, vec![group]);

        ctx.cleanup().await
    }
}

mod groups_get {
    use super::*;

    #[rstest]
    #[tokio::test]
    async fn test_get_group(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let (group, create_group_request) = create_test_group(&ctx, &identity).await?;
        let (other_group, _) = create_test_group(&ctx, &identity).await?;
        let session_cookie = login_test_group(&ctx, &create_group_request).await?;

        let fetched =
            success!(ctx.get_group(&session_cookie, other_group.id).await).json::<Group>();
        assert_eq!(fetched, other_group);
        assert_ne!(fetched, group);

        ctx.cleanup().await
    }
}
