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

    /// Ban all identities with the given number ids.
    ///
    /// Returns the amount of identities that were found.
    pub async fn ban_identities(&self, number_ids: Vec<i32>) -> Result<u64, DbErr> {
        let result = identity::Entity::update_many()
            .col_expr(identity::Column::Banned, Expr::value(true))
            .filter(identity::Entity::COLUMN.number_id.is_in(number_ids))
            .exec(&self.tx)
            .await?;

        Ok(result.rows_affected)
    }
}
