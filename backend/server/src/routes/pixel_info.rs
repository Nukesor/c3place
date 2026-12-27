use api_types::PixelInfo;
use c3place_db::DbClient;

use crate::route_prelude::*;

/// Get information about the pixel at a specific position
#[utoipa::path(
    get,
    path = "/api/floor/{floor}/pixel/{x}/{y}",
    tag = "pixels",
    params(
        ("floor" = i16, Path, description = "The floor the pixel is on"),
        ("x" = i16, Path, description = "The x-coordinate of the pixel"),
        ("y" = i16, Path, description = "The y-coordinate of the pixel")
    ),
    responses(
        (status = 200, description = "Pixel information retrieved successfully", body = PixelInfo),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn pixel_info(
    db: DbClient,
    Path((floor, x, y)): Path<(i16, i16, i16)>,
) -> Result<Json<PixelInfo>, ApiError> {
    let pixel = db.latest_pixel_at(floor, x, y).await?;

    Ok(Json(PixelInfo {
        number_id: pixel.map(|pixel| pixel.identity_id),
    }))
}
