use api_types::{CreateGroup, CreateGroupSession, Group, GroupSession};
use c3place::extractors::GROUP_SESSION_COOKIE;
use color_eyre::Result;

use crate::common::prelude::*;

/// Helper function to create a registered identity.
pub async fn create_identity(ctx: &TestContext) -> Result<TestIdentity> {
    let identity = TestIdentity::new(ctx);
    success!(ctx.register_identity(&identity.register_request()).await);
    Ok(identity)
}

/// Helper function to create a group and return both the group and the create request.
pub async fn create_test_group(
    ctx: &TestContext,
    identity: &TestIdentity,
) -> Result<(Group, CreateGroup)> {
    let request = make_create_group_request();
    let group = success!(ctx.create_group(identity, &request).await).json::<Group>();
    Ok((group, request))
}

/// Helper function to create a login session request from a create group request.
pub fn make_login_request(create_group_request: &CreateGroup) -> CreateGroupSession {
    CreateGroupSession {
        identifier: create_group_request.name.clone(),
        password: create_group_request.password.clone(),
    }
}

/// Helper function to log in as a group and return the value of the session `Cookie` header.
pub async fn login_test_group(ctx: &TestContext, request: &CreateGroup) -> Result<String> {
    let response = success!(ctx.login(&make_login_request(request)).await);
    let session = response.json::<GroupSession>();
    Ok(format!("{GROUP_SESSION_COOKIE}={}", session.id))
}
