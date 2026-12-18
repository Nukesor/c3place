use api_client::{ApiClient, ApiResult};
use shared::identity::{Signature, create_identity, signature_to_base64};
use uuid::Uuid;

use crate::common::context::TestContext;

/// A signed identity, which acts as its own auth token once it's registered.
pub struct TestIdentity {
    pub uuid: Uuid,
    pub signature: Signature,
    /// A client that authenticates all of its requests as this identity.
    pub client: ApiClient,
}

impl TestIdentity {
    /// Create a new signed identity that isn't registered yet.
    pub fn new(ctx: &TestContext) -> Self {
        let (uuid, signature) = create_identity(&ctx.signer).expect("Failed to create signature");
        let client = ctx.client_with_token(&uuid.to_string());

        Self {
            uuid,
            signature,
            client,
        }
    }

    /// Return the base64 encoded signature of this identity.
    pub fn signature_base64(&self) -> String {
        signature_to_base64(&self.signature)
    }

    /// Register this identity on the server.
    pub async fn register(&self) -> ApiResult<()> {
        self.client
            .register_identity(self.uuid, &self.signature_base64())
            .await
    }
}
