use api_types::{Limits, Stats};

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Get the pixel setting limits for clients.
    pub async fn limits(&self) -> ApiResult<Limits> {
        self.execute_json(self.get("/api/info/limits")).await
    }

    /// Get some global stats.
    pub async fn stats(&self) -> ApiResult<Stats> {
        self.execute_json(self.get("/api/info/stats")).await
    }
}
