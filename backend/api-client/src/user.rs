use api_types::{ChangePassword, CreateUser, UpdateUserProfile, User};
use uuid::Uuid;

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// List all users.
    ///
    /// # Note
    ///
    /// Requires admin permissions
    pub async fn list_users(&self) -> ApiResult<Vec<User>> {
        self.execute_json(self.get("/api/users")).await
    }

    /// Create a new user
    ///
    /// The uuid must be HEX encoded, the signature must be base64 encoded.
    pub async fn create_user(
        &self,
        username: &str,
        password: &str,
        uuid: Uuid,
        signature: &str,
    ) -> ApiResult<User> {
        self.execute_json(self.post("/api/users").json(&CreateUser {
            username: username.to_string(),
            password: password.to_string(),
            uuid,
            signature: signature.to_string(),
        }))
        .await
    }

    /// Change the current user's password.
    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> ApiResult<()> {
        self.execute_empty(self.post("/api/users/me/password").json(&ChangePassword {
            current_password: current_password.to_string(),
            new_password: new_password.to_string(),
        }))
        .await
    }

    /// Update the current user's profile.
    pub async fn update_profile(&self, username: Option<&str>) -> ApiResult<User> {
        self.execute_json(self.patch("/api/users/me").json(&UpdateUserProfile {
            username: username.map(str::to_string),
        }))
        .await
    }
}
