use axum_test::TestResponse;

use crate::common::context::TestContext;

impl TestContext {
    /// Get the rendered image of a whole floor.
    pub async fn get_floor_image(&self, floor: usize) -> TestResponse {
        self.server.get(&format!("/api/floor/{floor}")).await
    }
}
