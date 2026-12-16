use bytes::Bytes;

use super::{ApiClient, ApiResult};

impl ApiClient {
    /// Log in with the given credentials.
    pub async fn get_floor_image(&self, floor: usize) -> ApiResult<Bytes> {
        self.execute_bytes(self.get(&format!("/api/floor/{floor}")))
            .await
    }
}
