use axum::{extract::FromRequestParts, http::request::Parts};
use shared::config::RateLimitConfig;

use crate::{
    route_prelude::ApiError,
    state::{AppState, CanvasCache, PixelSenders, RateLimitCache},
};

/// Extractor for getting the PixelSender state.
///
/// This contains the broadcast and mpsc senders for the pixel updates and the render worker.
impl FromRequestParts<AppState> for PixelSenders {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.pixel_senders.clone())
    }
}

/// Extractor for getting the shared rate limit cache for pixel setting.
impl FromRequestParts<AppState> for RateLimitCache {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.rate_limits.clone())
    }
}

impl FromRequestParts<AppState> for CanvasCache {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.canvas_cache.clone())
    }
}

/// Extractor for getting the shared rate limit config.
impl FromRequestParts<AppState> for RateLimitConfig {
    type Rejection = ApiError;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(state.rate_limit_config.clone())
    }
}
