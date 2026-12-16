use api_types::CreateGroup;
use axum_test::TestResponse;
use uuid::Uuid;

use crate::common::{client::identity::TestIdentity, context::TestContext};

impl TestContext {
    /// Create a new group
    pub async fn create_group(
        &self,
        identity: &TestIdentity,
        request: &CreateGroup,
    ) -> TestResponse {
        self.server
            .post("/api/groups")
            .add_header("Authorization", identity.token())
            .json(request)
            .await
    }

    /// List all groups
    pub async fn list_groups(&self) -> TestResponse {
        self.server.get("/api/groups").await
    }

    /// Get a specific group by ID
    pub async fn get_group(&self, session_cookie: &str, id: Uuid) -> TestResponse {
        self.server
            .get(&format!("/api/groups/{id}"))
            .add_header("Cookie", session_cookie)
            .await
    }

    /// Get the group of the given identity
    pub async fn get_me(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/groups/me")
            .add_header("Authorization", auth_token)
            .await
    }
}
