use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload used to log in as a group.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct CreateGroupSession {
    pub identifier: String,
    pub password: String,
}

/// Payload that's returned on login or when inspecting sessions.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct GroupSession {
    pub id: Uuid,
    pub last_used: DateTime<Utc>,
}
