use sea_orm::sea_query::Alias;

use crate::{
    models::{login_session, user},
    storage_prelude::*,
};

impl DbClient {
    /// Create a new user.
    pub async fn create_user(&self, user: user::ActiveModel) -> Result<user::Model, DbErr> {
        user.insert(&self.tx).await
    }

    /// Get the list of all users.
    pub async fn list_users(&self) -> Result<Vec<user::Model>, DbErr> {
        user::Entity::find().all(&self.tx).await
    }

    /// Update a user.
    pub async fn update_user(&self, user: user::ActiveModel) -> Result<user::Model, DbErr> {
        user.update(&self.tx).await
    }

    /// Get a user by its primary key id.
    pub async fn get_user(&self, id: Uuid) -> Result<user::Model, DbErr> {
        user::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("User not found".to_string()))
    }

    /// Get a user via username.
    pub async fn get_user_by_username(&self, username: &str) -> Result<user::Model, DbErr> {
        user::Entity::find()
            .filter(
                /// The username is explicitly cast to `citext` to force the database to use the
                /// case-insensitive `citext` operator.
                Expr::col(user::Column::Username)
                    .eq(Expr::val(username).cast_as(Alias::new("citext"))),
            )
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("User not found".to_string()))
    }

    /// Get a user by login session id.
    pub async fn get_user_by_session(&self, session_id: Uuid) -> Result<user::Model, DbErr> {
        let session = login_session::Entity::find_by_id(session_id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("Login session not found".to_string()))?;

        user::Entity::find_by_id(session.user_id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound("User not found".to_string()))
    }

    /// Delete a user by its primary key id.
    pub async fn delete_user(&self, id: Uuid) -> Result<u64, DbErr> {
        let result = user::Entity::delete_by_id(id).exec(&self.tx).await?;
        Ok(result.rows_affected)
    }
}
