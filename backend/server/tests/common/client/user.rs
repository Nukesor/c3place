use axum_test::TestResponse;
use uuid::Uuid;

use crate::common::context::TestContext;

impl TestContext {
    /// Create a new user
    pub async fn create_user(
        &self,
        auth_token: &str,
        request: &c3place::api::CreateUser,
    ) -> TestResponse {
        self.server
            .post("/api/v1/users")
            .add_header("Authorization", auth_token)
            .json(request)
            .await
    }

    /// List all users
    pub async fn list_users(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/v1/users")
            .add_header("Authorization", auth_token)
            .await
    }

    /// Get a specific user by ID
    pub async fn get_user(&self, auth_token: &str, id: Uuid) -> TestResponse {
        self.server
            .get(&format!("/api/v1/users/{id}"))
            .add_header("Authorization", auth_token)
            .await
    }

    /// Get the currently logged in user
    pub async fn get_me(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/v1/users/me")
            .add_header("Authorization", auth_token)
            .await
    }
}
