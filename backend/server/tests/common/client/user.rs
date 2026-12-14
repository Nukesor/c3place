use api_types::{RegisterIdentity, User};
use axum_test::TestResponse;
use c3place::api::CreateUser;
use shared::identity::{Signature, signature_to_base64};
use uuid::Uuid;

use crate::common::context::TestContext;

impl TestContext {
    /// Create a new user
    pub async fn create_user(&self, request: &CreateUser) -> TestResponse {
        self.server.post("/api/users").json(request).await
    }

    /// Register a new identity to the user.
    pub async fn register_identity(
        &self,
        auth_token: &str,
        request: &RegisterIdentity,
    ) -> TestResponse {
        self.server
            .post("/api/users/identity")
            .add_header("Authorization", auth_token)
            .json(request)
            .await
    }

    /// List all users
    pub async fn list_users(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/users")
            .add_header("Authorization", auth_token)
            .await
    }

    /// Get a specific user by ID
    pub async fn get_user(&self, auth_token: &str, id: Uuid) -> TestResponse {
        self.server
            .get(&format!("/api/users/{id}"))
            .add_header("Authorization", auth_token)
            .await
    }

    /// Get the currently logged in user
    pub async fn get_me(&self, auth_token: &str) -> TestResponse {
        self.server
            .get("/api/users/me")
            .add_header("Authorization", auth_token)
            .await
    }
}

pub struct TestUser {
    pub user: User,
    pub token: String,
    pub identity: String,
    pub signature: Signature,
}

impl TestUser {
    /// Return the signature in base64 encoded form.
    pub fn base64_sig(&self) -> String {
        signature_to_base64(&self.signature)
    }
}
