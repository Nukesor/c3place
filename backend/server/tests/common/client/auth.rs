use api_types::CreateGroupSession;
use axum_test::TestResponse;

use crate::common::context::TestContext;

impl TestContext {
    /// Login with credentials
    pub async fn login(&self, request: &CreateGroupSession) -> TestResponse {
        self.server.post("/api/group/login").json(request).await
    }
}
