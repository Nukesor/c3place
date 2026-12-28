use serde::{Deserialize, Serialize};

/// Information about pixel setting rate limits.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Limits {
    /// How long clients have to wait to set another pixel in seconds.
    pub seconds_per_pixel: u64,
    /// The max amount of accumulated pixels a user may set at once.
    pub contingent: u64,
    /// If the client uses an identity, send the current available contingent.
    #[serde(default)]
    pub current_contingent: Option<u64>,
    /// If the client uses an identity, when the next pixel may be set in milliseconds
    #[serde(default)]
    pub next_pixel: Option<u64>,
}

/// Global stats
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Stats {
    /// Total registered identities
    pub users: u64,
    /// Users registered in last hour
    pub users_in_last_hour: u64,
    /// Total amount of pixels.
    pub pixels: u64,
    /// Pixels in last 5 minutes
    pub pixel_rate: u64,
}
