use api_types::Group;
use color_eyre::Result;

use crate::common::prelude::*;

/// Helper function to create a registered identity.
pub async fn create_identity(ctx: &TestContext) -> Result<TestIdentity> {
    let identity = TestIdentity::new(ctx);
    identity.register().await?;
    Ok(identity)
}

/// Helper function to create a group, which the given identity becomes a member of.
pub async fn create_test_group(identity: &TestIdentity) -> Result<Group> {
    let group = identity.client.create_group(&random_group_name()).await?;
    Ok(group)
}
