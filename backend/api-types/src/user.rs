use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload used to register a new user.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateUser {
    /// The unique username associated with the user.
    pub username: String,
    /// The user's password.
    pub password: String,
    /// The initial UUID identity that's used to create this account.
    pub uuid: Uuid,
    /// The base64 encoded signature over the UUID.
    pub signature: String,
}

/// Payload used to link a new identity to a user.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RegisterIdentity {
    /// The initial UUID identity that's used to create this account.
    pub uuid: Uuid,
    /// The base64 encoded signature over the UUID.
    pub signature: String,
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
