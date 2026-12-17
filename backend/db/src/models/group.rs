use api_types::Group as ApiGroup;
use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use uuid::Uuid;

/// Group entity model.
///
/// Contains all group information **including** the password and should never be leaked via API.
#[sea_orm::model]
#[derive(Clone, Debug, DeriveEntityModel, PartialEq)]
#[sea_orm(table_name = "groups")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub name: String,
    pub password_hash: String,
    #[sea_orm(has_many)]
    pub identities: HasMany<super::identity::Entity>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ActiveModelBehavior for ActiveModel {}

impl From<Model> for ApiGroup {
    fn from(group: Model) -> Self {
        Self {
            id: group.id,
            name: group.name,
        }
    }
}
