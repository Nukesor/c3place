use api_types::RegisterIdentity;
use axum_test::TestResponse;
use shared::identity::{Signature, create_identity, signature_to_base64};
use uuid::Uuid;

use crate::common::context::TestContext;

/// A signed identity, which acts as its own auth token once it's registered.
pub struct TestIdentity {
    pub uuid: Uuid,
    pub signature: Signature,
}

impl TestIdentity {
    /// Create a new signed identity that isn't registered yet.
    pub fn new(ctx: &TestContext) -> Self {
        let (uuid, signature) = create_identity(&ctx.signer).expect("Failed to create signature");

        Self { uuid, signature }
    }

    /// Return the value of the `Authorization` header for this identity.
    pub fn token(&self) -> String {
        format!("Bearer {}", self.uuid)
    }

    /// Return a payload to registers this identity.
    pub fn register_request(&self) -> RegisterIdentity {
        RegisterIdentity {
            uuid: self.uuid,
            signature: signature_to_base64(&self.signature),
        }
    }
}

impl TestContext {
    /// Register a new identity.
    pub async fn register_identity(&self, request: &RegisterIdentity) -> TestResponse {
        self.server.post("/api/identity").json(request).await
    }
}
