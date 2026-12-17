use sea_orm::entity::prelude::*;

use crate::{models::identity, storage_prelude::*};

impl DbClient {
    /// Create a new identity.
    pub async fn create_identity(
        &self,
        identity: identity::ActiveModel,
    ) -> Result<identity::Model, DbErr> {
        identity.insert(&self.tx).await
    }

    /// Get an identity by its id.
    pub async fn get_identity(&self, id: Uuid) -> Result<identity::Model, DbErr> {
        identity::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Identity not found".to_string()))
    }

    /// Find an identity by its id.
    pub async fn find_identity(&self, id: Uuid) -> Result<Option<identity::Model>, DbErr> {
        identity::Entity::find_by_id(id).one(&self.tx).await
    }

    /// Update an identity.
    pub async fn update_identity(
        &self,
        identity: identity::ActiveModel,
    ) -> Result<identity::Model, DbErr> {
        identity.update(&self.tx).await
    }
}
