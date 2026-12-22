use api_types::Limits;

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Get the pixel setting limits for clients.
    pub async fn limits(&self) -> ApiResult<Limits> {
        self.execute_json(self.get("/api/info/limits")).await
    }
}
