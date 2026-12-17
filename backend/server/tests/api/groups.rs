use api_types::{Group, UpdateGroupProfile};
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
        let current_group = success!(ctx.get_my_group(&identity.token()).await).json::<Group>();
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

    /// An identity that's already part of a group must not be able to create another one, without
    /// leaving first
    #[rstest]
    #[tokio::test]
    async fn test_create_group_while_in_group(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        // Create an identity with an associated group.
        let identity = create_identity(&ctx).await?;
        let group = create_test_group(&ctx, &identity).await?;

        // Try to create another group.
        let request = make_create_group_request();
        expect_code!(ctx.create_group(&identity, &request).await, 409);

        // The identity is still part of its first group and no second group exists.
        let current_group = success!(ctx.get_my_group(&identity.token()).await).json::<Group>();
        assert_eq!(current_group, group);
        let groups = success!(ctx.list_groups().await).json::<Vec<Group>>();
        assert_eq!(groups, vec![group]);

        success!(ctx.leave_group(&identity.token()).await);

        // Now try to create another group, again, which should now work
        let request = make_create_group_request();
        expect_code!(ctx.create_group(&identity, &request).await, 201);

        ctx.cleanup().await
    }

    /// Group names are unique, case insensitive and trimmed.
    #[rstest]
    #[tokio::test]
    async fn test_create_group_with_taken_name(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let group = create_test_group(&ctx, &identity).await?;

        let other_identity = create_identity(&ctx).await?;
        let mut request = make_create_group_request();
        request.name = format!("  {}  ", group.name.to_uppercase());
        expect_code!(ctx.create_group(&other_identity, &request).await, 409);

        // The second identity is still in no group.
        expect_code!(ctx.get_my_group(&other_identity.token()).await, 404);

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
        let group = create_test_group(&ctx, &identity).await?;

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
        let group = create_test_group(&ctx, &identity).await?;
        let other_identity = create_identity(&ctx).await?;
        let other_group = create_test_group(&ctx, &other_identity).await?;

        let fetched = success!(ctx.get_group(other_group.id).await).json::<Group>();
        assert_eq!(fetched, other_group);
        assert_ne!(fetched, group);

        ctx.cleanup().await
    }
}

mod groups_update {
    use super::*;

    /// A member of a group can rename it.
    #[rstest]
    #[tokio::test]
    async fn test_rename_group(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let group = create_test_group(&ctx, &identity).await?;

        let new_name = random_group_name();
        let request = UpdateGroupProfile {
            name: Some(format!("  {new_name} ")),
        };
        let updated = success!(ctx.update_my_group(&identity, &request).await).json::<Group>();
        assert_eq!(updated.id, group.id);
        assert_eq!(updated.name, new_name);

        let fetched = success!(ctx.get_group(group.id).await).json::<Group>();
        assert_eq!(fetched, updated);

        ctx.cleanup().await
    }
}
