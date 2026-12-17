use api_types::{CreateGroup, UpdateGroupProfile};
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
    pub async fn get_group(&self, id: Uuid) -> TestResponse {
        self.server.get(&format!("/api/groups/{id}")).await
    }

    /// Get the group of the given identity
    pub async fn get_my_group(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/groups/mine")
            .add_header("Authorization", auth_token)
            .await
    }

    /// Leave the currently associated group
    pub async fn leave_group(&self, auth_token: &str) -> TestResponse {
        self.server
            .delete("/api/groups/mine")
            .add_header("Authorization", auth_token)
            .await
    }

    /// Update the profile of the given identity's group
    pub async fn update_my_group(
        &self,
        identity: &TestIdentity,
        request: &UpdateGroupProfile,
    ) -> TestResponse {
        self.server
            .patch("/api/groups/mine")
            .add_header("Authorization", identity.token())
            .json(request)
            .await
    }
}
