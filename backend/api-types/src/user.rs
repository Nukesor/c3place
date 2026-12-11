use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload used to create a new user.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateUser {
    /// The unique username associated with the user.
    pub username: String,
    /// The user's password.
    pub password: String,
    /// The initial public key this account is linked to.
    pub public_key: String,
}

/// Payload used when a user is queried.
///
/// Explicitly **does not** include password hash.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub is_admin: bool,
}

/// Payload for updating the current user's profile.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateUserProfile {
    pub username: Option<String>,
}

/// Payload for changing the current user's password.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ChangePassword {
    pub current_password: String,
    pub new_password: String,
}

/// Payload for completing a password reset flow.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ResetPassword {
    pub token: String,
    pub new_password: String,
}
