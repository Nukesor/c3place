use api_types::{ChangePassword, CreateGroup, Group, UpdateGroupProfile};

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// List all groups.
    pub async fn list_groups(&self) -> ApiResult<Vec<Group>> {
        self.execute_json(self.get("/api/groups")).await
    }

    /// Create a new group.
    pub async fn create_group(&self, name: &str, password: &str) -> ApiResult<Group> {
        self.execute_json(self.post("/api/groups").json(&CreateGroup {
            name: name.to_string(),
            password: password.to_string(),
        }))
        .await
    }

    /// Change the current group's password.
    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> ApiResult<()> {
        self.execute_empty(self.post("/api/groups/password").json(&ChangePassword {
            current_password: current_password.to_string(),
            new_password: new_password.to_string(),
        }))
        .await
    }

    /// Update the current group's profile.
    pub async fn update_profile(&self, name: Option<&str>) -> ApiResult<Group> {
        self.execute_json(self.patch("/api/groups/me").json(&UpdateGroupProfile {
            name: name.map(str::to_string),
        }))
        .await
    }
}
