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

        let name = random_group_name();
        let group = identity.client.create_group(&name).await?;

        assert_eq!(group.name, name);
        assert!(!group.id.is_nil());

        // The identity is now part of the group.
        let current_group = identity.client.get_current_group().await?;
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

        let result = identity.client.create_group(&random_group_name()).await;
        expect_code(result, 401);

        // No group has been created.
        let groups = ctx.client.list_groups().await?;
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
        let group = create_test_group(&identity).await?;

        // Try to create another group.
        let result = identity.client.create_group(&random_group_name()).await;
        expect_code(result, 409);

        // The identity is still part of its first group and no second group exists.
        let current_group = identity.client.get_current_group().await?;
        assert_eq!(current_group, group);
        let groups = ctx.client.list_groups().await?;
        assert_eq!(groups, vec![group]);

        identity.client.leave_current_group().await?;

        // Now try to create another group, again, which should now work
        identity.client.create_group(&random_group_name()).await?;

        ctx.cleanup().await
    }

    /// Group names are unique, case insensitive and trimmed.
    #[rstest]
    #[tokio::test]
    async fn test_create_group_with_taken_name(#[future] test_context: TestContext) -> Result<()> {
        let ctx = test_context.await;

        let identity = create_identity(&ctx).await?;
        let group = create_test_group(&identity).await?;

        let other_identity = create_identity(&ctx).await?;
        let name = format!("  {}  ", group.name.to_uppercase());
        expect_code(other_identity.client.create_group(&name).await, 409);

        // The second identity is still in no group.
        expect_code(other_identity.client.get_current_group().await, 404);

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
        let group = create_test_group(&identity).await?;

        let groups = ctx.client.list_groups().await?;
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
        let group = create_test_group(&identity).await?;
        let other_identity = create_identity(&ctx).await?;
        let other_group = create_test_group(&other_identity).await?;

        let fetched = ctx.client.get_group(other_group.id).await?;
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
        let group = create_test_group(&identity).await?;

        let new_name = random_group_name();
        let updated = identity
            .client
            .update_profile(Some(&format!("  {new_name} ")))
            .await?;
        assert_eq!(updated.id, group.id);
        assert_eq!(updated.name, new_name);

        let fetched = ctx.client.get_group(group.id).await?;
        assert_eq!(fetched, updated);

        ctx.cleanup().await
    }
}
