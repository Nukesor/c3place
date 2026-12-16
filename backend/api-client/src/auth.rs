use api_types::{CreateGroupSession, Group, GroupSession};

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Log in with the given credentials.
    pub async fn login(&self, identifier: String, password: String) -> ApiResult<GroupSession> {
        let payload = CreateGroupSession {
            identifier,
            password,
        };
        self.execute_json(self.post("/api/group/login").json(&payload))
            .await
    }

    /// Get the currently authenticated group.
    pub async fn get_current_group(&self) -> ApiResult<Group> {
        self.execute_json(self.get("/api/groups/me")).await
    }
}
