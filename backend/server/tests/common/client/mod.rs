pub mod auth;
pub mod group;
pub mod identity;
pub mod image;

use api_types::CreateGroup;
use uuid::Uuid;

/// Factory function for creating a request for a group with a random name.
pub fn make_create_group_request() -> CreateGroup {
    CreateGroup {
        name: random_group_name(),
        password: "hunter2".into(),
    }
}

/// Generate a random group name for testing
pub fn random_group_name() -> String {
    format!("group_{}", Uuid::new_v4().simple())
}
