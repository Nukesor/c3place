use api_types::{Limits, Stats};
use c3place_db::{DbClient, models};
use shared::config::RateLimitConfig;

use crate::{extractors::IDENTITY_COOKIE, route_prelude::*, state::RateLimitCache};

/// Serve the limits for clients
#[utoipa::path(
    get,
    path = "/api/info/limits",
    tag = "meta",
    responses(
        (status = 200, description = "Success", headers(
            ("Set-Cookie" = String, description = "Refreshed the identity cookie when a valid identity exists."),
        )),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn serve_rate_limits(
    config: RateLimitConfig,
    identity: Option<models::identity::Model>,
    rate_limits: RateLimitCache,
) -> Result<(Option<[(String, String); 1]>, Json<Limits>), ApiError> {
    let mut current_contingent = None;
    let mut next_pixel = None;
    let mut header = None;

    if let Some(identity) = identity {
        let limit = rate_limits.get(&identity.id).await;
        // Refresh identity cookie in case it went stale.
        header = Some([(
            "Set-Cookie".to_string(),
            format!(
                "{IDENTITY_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict",
                identity.id
            ),
        )]);

        if let Some(limit) = limit {
            current_contingent = Some(limit.get_contingent(&config));
            next_pixel = Some(limit.next_pixel_in(&config));
        } else {
            // If there's no entry, the user can set the max available contingent.
            current_contingent = Some(config.contingent)
        }
    }

    let limits = Limits {
        seconds_per_pixel: config.seconds_per_pixel,
        contingent: config.contingent,
        current_contingent,
        next_pixel,
    };

    Ok((header, Json(limits)))
}

/// Show some global stats
#[utoipa::path(
    get,
    path = "/api/info/stats",
    tag = "meta",
    responses(
        (status = 200, description = "Success", body = Stats),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn serve_stats(db: DbClient) -> Result<Json<Stats>, ApiError> {
    let (users, users_in_last_hour, pixels, pixel_rate) = db.get_stats().await?;

    let stats = Stats {
        users,
        users_in_last_hour,
        pixels,
        pixel_rate,
    };

    Ok(Json(stats))
}
