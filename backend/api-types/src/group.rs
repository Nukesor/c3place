use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload used to register a new group.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateGroup {
    /// The unique name associated with the group.
    pub name: String,
}

/// Payload used when a group is queried.
///
/// Explicitly **does not** include password hash.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Group {
    pub id: Uuid,
    pub name: String,
}

/// Payload for updating the current group's profile.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct UpdateGroupProfile {
    pub name: Option<String>,
}
