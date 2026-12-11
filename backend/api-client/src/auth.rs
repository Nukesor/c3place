use api_types::{CreateLoginSession, LoginSession, User};

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Log in with the given credentials.
    pub async fn login(&self, identifier: String, password: String) -> ApiResult<LoginSession> {
        let payload = CreateLoginSession {
            identifier,
            password,
        };
        self.execute(self.post("/api/v1/login").json(&payload))
            .await
    }

    /// Get the currently authenticated user.
    pub async fn get_current_user(&self) -> ApiResult<User> {
        self.execute(self.get("/api/v1/users/me")).await
    }
}
