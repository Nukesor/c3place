pub mod identity;

use uuid::Uuid;

/// Generate a random group name for testing
pub fn random_group_name() -> String {
    format!("group_{}", Uuid::new_v4().simple())
}
