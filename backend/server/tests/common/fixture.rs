use c3place::api::{CreateLoginSession, CreateUser, User};
use color_eyre::Result;

use crate::common::prelude::*;

/// Helper function to create a user and return both the user and the create request.
pub async fn create_test_user(ctx: &TestContext) -> Result<(User, CreateUser)> {
    let (_admin, admin_token) = ctx.create_authenticated_admin().await;
    let request = make_create_user_request();
    let user = success!(ctx.create_user(&admin_token, &request).await).json::<User>();
    Ok((user, request))
}

/// Helper function to create a login session request from a create user request.
pub fn make_login_request(create_user_request: &CreateUser) -> CreateLoginSession {
    CreateLoginSession {
        identifier: create_user_request.username.clone(),
        password: create_user_request.password.clone(),
    }
}
