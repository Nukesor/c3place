use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Payload used to register a new identity.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RegisterIdentity {
    /// The UUID of the identity.
    pub uuid: Uuid,
    /// The base64 encoded signature over the UUID.
    pub signature: String,
}
