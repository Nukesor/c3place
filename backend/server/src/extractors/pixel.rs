use axum::{extract::FromRequestParts, http::request::Parts};

use crate::{
    route_prelude::ApiError,
    state::{AppState, PixelSenders},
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
