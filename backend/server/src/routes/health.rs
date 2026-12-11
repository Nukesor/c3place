use sea_orm::ConnectionTrait;

use crate::route_prelude::*;

/// A health route that ensures that the backend and database is reachable.
#[utoipa::path(
    post,
    path = "/health",
    tag = "meta",
    responses(
        (status = 200, description = "Server is healthy"),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn health(State(app): State<AppState>) -> Result<StatusCode, ApiError> {
    // Run a dummy query against the database to ensure that it's up.
    app.db.execute_unprepared("SELECT 1").await?;
    Ok(StatusCode::OK)
}
