use api_types::Limits;
use c3place_db::models;
use shared::config::RateLimitConfig;

use crate::{route_prelude::*, state::RateLimitCache};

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
pub async fn serve_rate_limits(
    config: RateLimitConfig,
    identity: Option<models::identity::Model>,
    rate_limits: RateLimitCache,
) -> Result<Json<Limits>, ApiError> {
    let mut current_contingent = None;
    if let Some(identity) = identity {
        let limit = rate_limits.get(&identity.id).await;
        if let Some(limit) = limit {
            current_contingent = Some(limit.get_contingent(&config));
        } else {
            // If there's no entry, the user can set the max available contingent.
            current_contingent = Some(config.contingent)
        }
    }

    let limits = Limits {
        seconds_per_pixel: config.seconds_per_pixel,
        contingent: config.contingent,
        current_contingent,
    };

    Ok(Json(limits))
}
