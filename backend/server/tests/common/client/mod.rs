pub mod auth;
pub mod user;

use c3place::api::CreateUser;
use uuid::Uuid;

/// Factory functions for creating test data
pub fn make_create_user_request() -> CreateUser {
    let username = random_username();
    CreateUser {
        username: username.clone(),
        password: "hunter2".into(),
        public_key: "test_public_key".into(),
    }
}

/// Generate a random username for testing
pub fn random_username() -> String {
    format!("user_{}", Uuid::new_v4().simple())
}
