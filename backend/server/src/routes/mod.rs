use axum::{
    Router,
    routing::{any, get, post},
};
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use include_dir::{Dir, include_dir};
use tower_http::cors::{Any, CorsLayer};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{openapi::ApiDoc, state::AppState};

mod frontend;
mod group;
mod health;
mod identity;
mod image;
mod info;
mod pixel_info;
mod set_pixel;
mod update_pixels;

pub use frontend::*;
pub use group::*;
pub use health::*;
pub use identity::*;
pub use image::*;
pub use info::*;
pub use pixel_info::*;
pub use set_pixel::*;
pub use update_pixels::*;

/// Static files that may be used by various routes.
pub static STATIC_DIR: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/static/files");

/// Build the full application router.
pub fn create_router(app_state: AppState) -> Router {
    let mut router: Router<AppState> = Router::new().route("/health", get(health));

    // Only add frontend routes in release mode.
    router = add_frontend_routes(router);

    // Allow CORS from various domains
    let cors_layer = CorsLayer::new()
        .allow_methods(Any)
        .allow_origin(Any)
        .allow_headers([AUTHORIZATION, CONTENT_TYPE]);

    router = router.layer(cors_layer);

    router
        .route("/api/groups", post(group_create))
        .route("/api/groups", get(group_list))
        .route(
            "/api/groups/mine",
            get(group_current)
                .patch(group_update_profile)
                .delete(group_leave),
        )
        .route("/api/identity", post(register_identity))
        .route("/api/groups/{id}", get(group_get))
        .route("/api/floor/{floor}", get(serve_floor))
        .route("/api/floor/{floor}/pixel/{x}/{y}", get(pixel_info))
        .route("/api/info/limits", get(serve_rate_limits))
        .route("/api/info/stats", get(serve_stats))
        .route("/api/pixel/send", any(pixel_setting_ws_handler))
        .route("/api/update/floor/{floor}", any(pixel_update_ws_handler))
        .merge(SwaggerUi::new("/swagger-ui").url("/api-doc/openapi.json", ApiDoc::openapi()))
        .with_state(app_state)
}

/// Add frontend routes to the Router.
///
/// This is only build in release mode.
#[cfg(feature = "release")]
pub fn add_frontend_routes<T: Clone + Send + Sync + 'static>(router: Router<T>) -> Router<T> {
    router
        .route("/static/{*path}", get(backend_static_files))
        .route("/", get(frontend_files))
        .route("/{*path}", get(frontend_files))
}

/// Add frontend routes to the Router.
///
/// This is only build in release mode.
#[cfg(not(feature = "release"))]
pub fn add_frontend_routes<T: Clone + Send + Sync + 'static>(router: Router<T>) -> Router<T> {
    router.route("/static/{*path}", get(backend_static_files))
}
