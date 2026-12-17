use api_types::Group;
use color_eyre::Result;

use crate::common::prelude::*;

/// Helper function to create a registered identity.
pub async fn create_identity(ctx: &TestContext) -> Result<TestIdentity> {
    let identity = TestIdentity::new(ctx);
    success!(ctx.register_identity(&identity.register_request()).await);
    Ok(identity)
}

/// Helper function to create a group, which the given identity becomes a member of.
pub async fn create_test_group(ctx: &TestContext, identity: &TestIdentity) -> Result<Group> {
    let request = make_create_group_request();
    let group = success!(ctx.create_group(identity, &request).await).json::<Group>();
    Ok(group)
}
