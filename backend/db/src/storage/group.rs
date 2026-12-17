use sea_orm::sea_query::Alias;

use crate::{
    models::{group, login_session},
    storage_prelude::*,
};

impl DbClient {
    /// Create a new group.
    pub async fn create_group(&self, group: group::ActiveModel) -> Result<group::Model, DbErr> {
        group.insert(&self.tx).await
    }

    /// Get the list of all groups.
    pub async fn list_groups(&self) -> Result<Vec<group::Model>, DbErr> {
        group::Entity::find().all(&self.tx).await
    }

    /// Update a group.
    pub async fn update_group(&self, group: group::ActiveModel) -> Result<group::Model, DbErr> {
        group.update(&self.tx).await
    }

    /// Get a group by its primary key id.
    pub async fn get_group(&self, id: Uuid) -> Result<group::Model, DbErr> {
        group::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Group not found".to_string()))
    }

    /// Get a group via name.
    pub async fn get_group_by_name(&self, name: &str) -> Result<group::Model, DbErr> {
        group::Entity::find()
            .filter(
                /// The name is explicitly cast to `citext` to force the database to use the
                /// case-insensitive `citext` operator.
                Expr::col(group::Column::Name).eq(Expr::val(name).cast_as(Alias::new("citext"))),
            )
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Group not found".to_string()))
    }

    /// Get a group by login session id.
    pub async fn get_group_by_session(&self, session_id: Uuid) -> Result<group::Model, DbErr> {
        let session = login_session::Entity::find_by_id(session_id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Login session not found".to_string()))?;

        group::Entity::find_by_id(session.group_id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Group not found".to_string()))
    }

    /// Delete a group by its primary key id.
    pub async fn delete_group(&self, id: Uuid) -> Result<u64, DbErr> {
        let result = group::Entity::delete_by_id(id).exec(&self.tx).await?;
        Ok(result.rows_affected)
    }
}
