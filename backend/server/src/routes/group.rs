//! This module contains various group-related routes.
//!
//! These routes take care of creating, getting and manipulating the group entity.

use api_types::{ChangePassword, CreateGroup, Group, UpdateGroupProfile};
use c3place_db::{DbClient, models};
use sea_orm::{
    ActiveValue::{self, Set},
    IntoActiveModel,
};

use crate::{
    log_prelude::*,
    password::{hash_password, verify_password},
    route_prelude::*,
};

/// Create a new group
///
/// Requires a registered identity to be sent as authentication.
#[utoipa::path(
    post,
    path = "/api/groups",
    tag = "groups",
    request_body = CreateGroup,
    responses(
        (status = 201, description = "Group created successfully", body = Group),
        (status = 409, description = "Name already taken", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_create(
    db: DbClient,
    identity: models::identity::Model,
    Json(payload): Json<CreateGroup>,
) -> Result<(StatusCode, Json<Group>), ApiError> {
    let password_hash = hash_password(&payload.password)?;

    let group = models::group::ActiveModel {
        name: ActiveValue::Set(payload.name),
        password_hash: ActiveValue::Set(password_hash),
        ..Default::default()
    };
    let inserted_group = db.create_group(group).await?;

    // Associated the identity with the newly created id.
    let mut identity = identity.into_active_model();
    identity.group_id = Set(Some(inserted_group.id));
    db.update_identity(identity).await?;

    db.commit().await?;

    info!("Created new group: {:?}", inserted_group.name);
    Ok((StatusCode::CREATED, Json(inserted_group.into())))
}

/// Get a list of all groups.
#[utoipa::path(
    get,
    path = "/api/groups",
    tag = "groups",
    responses(
        (status = 200, description = "List of groups retrieved successfully", body = [Group]),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_list(db: DbClient) -> Result<Json<Vec<Group>>, ApiError> {
    let groups = db.list_groups().await?;

    info!("Listed all group items");
    let group_responses: Vec<Group> = groups.into_iter().map(Group::from).collect();
    Ok(Json(group_responses))
}

/// Get a given group by ID.
#[utoipa::path(
    get,
    path = "/api/groups/{id}",
    tag = "groups",
    params(
        ("id" = Uuid, Path, description = "Group ID to retrieve")
    ),
    responses(
        (status = 200, description = "Group retrieved successfully", body = Group),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "Group not found", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_get(
    _group: models::group::Model,
    db: DbClient,
    Path(id): Path<Uuid>,
) -> Result<Json<Group>, ApiError> {
    let group = db.get_group(id).await?;

    Ok(Json(group.into()))
}

/// Get the group for the currently registered identity.
#[utoipa::path(
    get,
    path = "/api/groups/me",
    tag = "groups",
    responses(
        (status = 200, description = "Current group retrieved successfully", body = Group),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "No group found", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_current(
    identity: models::identity::Model,
    db: DbClient,
) -> Result<Json<Group>, ApiError> {
    let Some(group_id) = identity.group_id else {
        return Err(ApiError::EntityNotFound {
            name: "group".into(),
        });
    };

    let group = db.get_group(group_id).await?;

    Ok(Json(group.into()))
}

/// Update the current group's profile.
#[utoipa::path(
    patch,
    path = "/api/groups/me",
    tag = "groups",
    request_body = UpdateGroupProfile,
    responses(
        (status = 200, description = "Profile updated successfully", body = Group),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Name already taken", body = ErrorResponse),
    )
)]
pub async fn group_update_profile(
    group: models::group::Model,
    db: DbClient,
    Json(payload): Json<UpdateGroupProfile>,
) -> Result<Json<Group>, ApiError> {
    if payload.name.is_none() {
        return Err(ApiError::BadRequest {
            message: "A name must be provided".to_string(),
        });
    }

    let mut update = group.into_active_model();

    if let Some(name) = &payload.name {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ApiError::BadRequest {
                message: "Name must not be empty".to_string(),
            });
        }
        update.name = Set(trimmed);
    }

    let updated = db.update_group(update).await.map_err(|e| {
        // Unique constraint violation -> 409
        if let ApiError::Conflict { .. } = ApiError::from(e.clone()) {
            return ApiError::Conflict {
                message: "Name is already taken".to_string(),
            };
        }
        ApiError::from(e)
    })?;

    db.commit().await?;

    info!("Group '{}' updated their profile", updated.name);
    Ok(Json(updated.into()))
}

/// Change the current group's password.
#[utoipa::path(
    post,
    path = "/api/groups/password",
    tag = "groups",
    request_body = ChangePassword,
    responses(
        (status = 200, description = "Password changed successfully"),
        (status = 401, description = "Current password is incorrect", body = ErrorResponse),
        (status = 400, description = "Invalid new password", body = ErrorResponse)
    )
)]
pub async fn group_change_password(
    group: models::group::Model,
    db: DbClient,
    Json(payload): Json<ChangePassword>,
) -> Result<StatusCode, ApiError> {
    verify_password(&payload.current_password, &group.password_hash)?;

    let trimmed = payload.new_password.trim();
    if trimmed.len() < 8 {
        return Err(ApiError::BadRequest {
            message: "New password must be at least 8 characters".to_string(),
        });
    }

    let new_hash = hash_password(trimmed)?;
    let mut update = group.into_active_model();
    update.password_hash = Set(new_hash);

    let updated = db.update_group(update).await?;
    db.commit().await?;

    info!("Group '{}' changed their password", updated.name);
    Ok(StatusCode::OK)
}
