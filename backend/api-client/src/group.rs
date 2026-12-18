use api_types::{CreateGroup, Group, UpdateGroupProfile};
use uuid::Uuid;

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Get the currently associated group.
    pub async fn get_current_group(&self) -> ApiResult<Group> {
        self.execute_json(self.get("/api/groups/mine")).await
    }

    /// Leave the currently associated group.
    pub async fn leave_current_group(&self) -> ApiResult<()> {
        self.execute_empty(self.delete("/api/groups/mine")).await
    }

    /// List all groups.
    pub async fn list_groups(&self) -> ApiResult<Vec<Group>> {
        self.execute_json(self.get("/api/groups")).await
    }

    /// Get a specific group by its id.
    pub async fn get_group(&self, id: Uuid) -> ApiResult<Group> {
        self.execute_json(self.get(&format!("/api/groups/{id}")))
            .await
    }

    /// Create a new group.
    pub async fn create_group(&self, name: &str) -> ApiResult<Group> {
        self.execute_json(self.post("/api/groups").json(&CreateGroup {
            name: name.to_string(),
        }))
        .await
    }

    /// Update the currently associated group's profile.
    pub async fn update_profile(&self, name: Option<&str>) -> ApiResult<Group> {
        self.execute_json(self.patch("/api/groups/mine").json(&UpdateGroupProfile {
            name: name.map(str::to_string),
        }))
        .await
    }
}
