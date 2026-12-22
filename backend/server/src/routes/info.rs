use api_types::Limits;
use shared::config::RateLimitConfig;

use crate::route_prelude::*;

/// Serve the limits for clients
#[utoipa::path(
    get,
    path = "/api/info/limits",
    tag = "meta",
    responses(
        (status = 200, description = "Success"),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn serve_rate_limits(config: RateLimitConfig) -> Result<Json<Limits>, ApiError> {
    let limits = Limits {
        seconds_per_pixel: config.seconds_per_pixel,
        contingent: config.contingent,
    };

    Ok(Json(limits))
}
