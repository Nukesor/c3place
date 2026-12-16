pub mod auth;
pub mod image;
pub mod user;

use api_types::CreateUser;
use shared::identity::{create_identity, signature_to_base64};
use uuid::Uuid;

use crate::common::context::TestContext;

/// Factory functions for creating random users with a random valid identity.
pub fn make_create_user_request(ctx: &TestContext) -> CreateUser {
    let username = random_username();
    let (identity, signature) = create_identity(&ctx.signer).unwrap();

    CreateUser {
        username: username.clone(),
        password: "hunter2".into(),
        uuid: identity,
        signature: signature_to_base64(&signature),
    }
}

/// Generate a random username for testing
pub fn random_username() -> String {
    format!("user_{}", Uuid::new_v4().simple())
}
