use std::sync::Arc;

use axum::body::Bytes;

use crate::{route_prelude::*, state::RenderedImages};

/// Serve the image for a specific floor
#[utoipa::path(
    get,
    path = "/api/floor/{floor}",
    tag = "media",
    responses(
        (status = 200, description = "Image successfully returned", headers(
            ("Content-Type" = String, description = "The content type"),
            ("Content-Type" = String, description = "The content type"),
        )),
        (status = 404, description = "Floor not found"),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn serve_floor(
    images: Arc<RenderedImages>,
    Path(floor): Path<usize>,
) -> Result<(StatusCode, [(String, String); 1], Bytes), ApiError> {
    let Some(image_bytes) = (*images).get_floor_image_bytes(floor) else {
        return Err(ApiError::FloorNotFound { floor });
    };

    let content_header = ("Content-Type".to_string(), "image/webp".to_string());

    Ok((StatusCode::OK, [content_header], image_bytes))
}
