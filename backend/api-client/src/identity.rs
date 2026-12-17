use api_types::RegisterIdentity;
use uuid::Uuid;

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Register a signed identity.
    ///
    /// The signature must be base64 encoded.
    pub async fn register_identity(&self, uuid: Uuid, signature: &str) -> ApiResult<()> {
        self.execute_empty(self.post("/api/identity").json(&RegisterIdentity {
            uuid,
            signature: signature.to_string(),
        }))
        .await
    }
}
