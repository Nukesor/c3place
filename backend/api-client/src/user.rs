use api_types::{ChangePassword, CreateUser, UpdateUserProfile, User};

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// List all users.
    ///
    /// # Note
    ///
    /// Requires admin permissions
    pub async fn list_users(&self) -> ApiResult<Vec<User>> {
        self.execute(self.get("/api/v1/users")).await
    }

    /// Create a new user (admin only).
    pub async fn create_user(
        &self,
        username: &str,
        password: &str,
        public_key: &str,
    ) -> ApiResult<User> {
        self.execute(self.post("/api/v1/users").json(&CreateUser {
            username: username.to_string(),
            password: password.to_string(),
            public_key: public_key.to_string(),
        }))
        .await
    }

    /// Change the current user's password.
    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> ApiResult<()> {
        self.execute_empty(
            self.post("/api/v1/users/me/password")
                .json(&ChangePassword {
                    current_password: current_password.to_string(),
                    new_password: new_password.to_string(),
                }),
        )
        .await
    }

    /// Update the current user's profile.
    pub async fn update_profile(&self, username: Option<&str>) -> ApiResult<User> {
        self.execute(self.patch("/api/v1/users/me").json(&UpdateUserProfile {
            username: username.map(str::to_string),
        }))
        .await
    }
}
