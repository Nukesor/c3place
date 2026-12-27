use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;
use uuid::Uuid;

/// A single registered identity.
///
/// Each identity gives permission to set a pixel in a given timeframe.
/// An identity may optionally be part of a group.
#[sea_orm::model]
#[derive(Clone, Debug, DeriveEntityModel, PartialEq)]
#[sea_orm(table_name = "identities")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    /// Internal 32bit id that can be used in foreign keys without having to use 128bit UUIDs.
    pub number_id: i32,
    /// Whether identities are banned.
    pub banned: bool,
    pub group_id: Option<Uuid>,
    #[sea_orm(belongs_to, from = "group_id", to = "id")]
    pub group: HasOne<super::group::Entity>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ActiveModelBehavior for ActiveModel {}
