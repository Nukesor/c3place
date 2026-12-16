use api_types::{CreateGroupSession, GroupSession};
use c3place_db::{DbClient, models};

use crate::{
    extractors::GROUP_SESSION_COOKIE,
    log_prelude::*,
    password::verify_password,
    route_prelude::*,
};

/// Attempt to login with a group name and password.
///
/// This endpoint responds with:
///
/// - A `Set-Cookie` header with an `HttpOnly` session cookie.
/// - A JSON body containing the session info.
#[utoipa::path(
    post,
    path = "/api/group/login",
    tag = "groups",
    request_body = CreateGroupSession,
    responses(
        (status = 201, description = "Login session created successfully", body = GroupSession, headers(
            ("Set-Cookie" = String, description = "Session cookie for requests"),
        )),
        (status = 401, description = "The credentials were invalid"),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn login(
    db: DbClient,
    Json(payload): Json<CreateGroupSession>,
) -> Result<(StatusCode, [(String, String); 1], Json<GroupSession>), ApiError> {
    let group = db.get_group_by_name(&payload.identifier).await?;
    verify_password(&payload.password, &group.password_hash)?;

    let login_session = models::login_session::ActiveModel {
        group_id: sea_orm::ActiveValue::Set(group.id),
        ..Default::default()
    };

    let inserted_login_session = db.create_login_session(login_session).await?;
    db.commit().await?;

    info!(
        "Created new login_session for group {}",
        inserted_login_session.group_id
    );

    let session_id = inserted_login_session.id;

    let cookie_header = (
        "Set-Cookie".to_string(),
        format!("{GROUP_SESSION_COOKIE}={session_id}; Path=/; HttpOnly; SameSite=Strict"),
    );

    Ok((
        StatusCode::CREATED,
        [cookie_header],
        Json(inserted_login_session.into()),
    ))
}
