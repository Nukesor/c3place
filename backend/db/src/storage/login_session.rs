use sea_orm::entity::prelude::*;

use crate::{models::login_session, storage_prelude::*};

impl DbClient {
    /// Create a new login session for a given group.
    pub async fn create_login_session(
        &self,
        login_session: login_session::ActiveModel,
    ) -> Result<login_session::Model, DbErr> {
        login_session.insert(&self.tx).await
    }

    /// Get a login session by its primary key id.
    pub async fn get_login_session(&self, id: Uuid) -> Result<login_session::Model, DbErr> {
        login_session::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Login session not found".to_string()))
    }

    /// Delete a login session by its primary key id.
    pub async fn delete_login_session(&self, id: Uuid) -> Result<u64, DbErr> {
        let result = login_session::Entity::delete_by_id(id)
            .exec(&self.tx)
            .await?;
        Ok(result.rows_affected)
    }
}
