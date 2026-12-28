//! This module contains various group-related routes.
//!
//! These routes take care of creating, getting and manipulating the group entity.

use api_types::{CreateGroup, Group, UpdateGroupProfile};
use c3place_db::{DbClient, models};
use sea_orm::{
    ActiveValue::{self, Set},
    IntoActiveModel,
};

use crate::{log_prelude::*, route_prelude::*, state::IdentityCache};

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
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 409, description = "Name already taken or identity already in a group", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_create(
    db: DbClient,
    identity: models::identity::Model,
    identity_cache: IdentityCache,
    Json(payload): Json<CreateGroup>,
) -> Result<(StatusCode, Json<Group>), ApiError> {
    if identity.group_id.is_some() {
        return Err(ApiError::Conflict {
            message: "This identity is already part of a group".to_string(),
        });
    }

    let name = payload.name.trim().to_string();
    if name.is_empty() {
        return Err(ApiError::BadRequest {
            message: "Name must not be empty".to_string(),
        });
    }

    let group = models::group::ActiveModel {
        name: ActiveValue::Set(name),
        ..Default::default()
    };
    let inserted_group = db.create_group(group).await.map_err(|e| {
        if let ApiError::Conflict { .. } = ApiError::from(e.clone()) {
            return ApiError::Conflict {
                message: "Name is already taken".to_string(),
            };
        }
        ApiError::from(e)
    })?;

    // Associated the identity with the newly created id.
    let mut active_identity = identity.into_active_model();
    active_identity.group_id = Set(Some(inserted_group.id));
    let identity = db.update_identity(active_identity).await?;

    db.commit().await?;

    // Replace the cached identity, as it still has the old group membership.
    identity_cache.insert(identity.id, identity).await;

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
        (status = 404, description = "Group not found", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_get(db: DbClient, Path(id): Path<Uuid>) -> Result<Json<Group>, ApiError> {
    let group = db.get_group(id).await?;

    Ok(Json(group.into()))
}

/// Get the group for the currently registered identity.
#[utoipa::path(
    get,
    path = "/api/groups/mine",
    tag = "groups",
    responses(
        (status = 200, description = "Current group retrieved successfully", body = Group),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "The identity isn't part of a group", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_current(
    db: DbClient,
    identity: models::identity::Model,
) -> Result<Json<Group>, ApiError> {
    let Some(group_id) = identity.group_id else {
        return Err(ApiError::EntityNotFound {
            name: "group".into(),
        });
    };

    let group = db.get_group(group_id).await?;

    Ok(Json(group.into()))
}

/// Leave the group for the currently registered identity.
#[utoipa::path(
    delete,
    path = "/api/groups/mine",
    tag = "groups",
    responses(
        (status = 200, description = "Group left successfully"),
        (status = 400, description = "The identity isn't part of a group", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 500, description = "Internal server error", body = ErrorResponse)
    )
)]
pub async fn group_leave(
    db: DbClient,
    identity: models::identity::Model,
    identity_cache: IdentityCache,
) -> Result<(), ApiError> {
    if identity.group_id.is_none() {
        return Err(ApiError::BadRequest {
            message: "Identity is not part of a group".into(),
        });
    }

    // Remove the group association for this identity.
    let mut active_identity = identity.into_active_model();
    active_identity.group_id = Set(None);
    let identity = db.update_identity(active_identity).await?;
    db.commit().await?;

    // Replace the cached identity, as it still has the old group membership.
    identity_cache.insert(identity.id, identity).await;

    Ok(())
}

/// Update the current group's profile.
#[utoipa::path(
    patch,
    path = "/api/groups/mine",
    tag = "groups",
    request_body = UpdateGroupProfile,
    responses(
        (status = 200, description = "Profile updated successfully", body = Group),
        (status = 400, description = "Invalid input", body = ErrorResponse),
        (status = 401, description = "Unauthorized", body = ErrorResponse),
        (status = 404, description = "The identity isn't part of a group", body = ErrorResponse),
        (status = 409, description = "Name already taken", body = ErrorResponse),
    )
)]
pub async fn group_update_profile(
    db: DbClient,
    identity: models::identity::Model,
    Json(payload): Json<UpdateGroupProfile>,
) -> Result<Json<Group>, ApiError> {
    if payload.name.is_none() {
        return Err(ApiError::BadRequest {
            message: "A name must be provided".to_string(),
        });
    }

    let Some(group_id) = identity.group_id else {
        return Err(ApiError::EntityNotFound {
            name: "group".into(),
        });
    };

    let group = db.get_group(group_id).await?;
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
