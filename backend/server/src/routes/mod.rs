use axum::{
    Router,
    routing::{get, post},
};
use http::header::{AUTHORIZATION, CONTENT_TYPE};
use include_dir::{Dir, include_dir};
use tower_http::cors::{Any, CorsLayer};

use crate::state::AppState;

// Only include the frontend in release builds.
pub mod frontend;
pub mod health;
pub mod login_session;
pub mod user;

pub mod all {
    pub use super::{frontend::*, health::*, login_session::*, user::*};
}

pub use all::*;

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
        .route("/api/users", post(user_create))
        .route("/api/users", get(user_list))
        .route(
            "/api/users/me",
            get(user_current).patch(user_update_profile),
        )
        .route("/api/users/me/password", post(user_change_password))
        .route("/api/users/identity", post(register_identity))
        .route("/api/users/{id}", get(user_get))
        .route("/api/login", post(login))
        // Disable the swagger ui for now.
        //.merge(SwaggerUi::new("/swagger-ui").url("/api-doc/openapi.json", ApiDoc::openapi()))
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
