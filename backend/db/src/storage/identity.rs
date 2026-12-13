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

    /// Get a identity by its id.
    pub async fn get_identity(&self, id: Uuid) -> Result<identity::Model, DbErr> {
        identity::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Identity not found".to_string()))
    }

    /// Delete a identity by its primary key id.
    pub async fn delete_identity(&self, id: Uuid) -> Result<u64, DbErr> {
        let result = identity::Entity::delete_by_id(id).exec(&self.tx).await?;
        Ok(result.rows_affected)
    }
}
