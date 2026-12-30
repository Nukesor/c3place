use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;

/// A single placed pixel of a floor.
///
/// The pixel table is effectively a full history of all placed pixels.
#[sea_orm::model]
#[derive(Clone, Debug, DeriveEntityModel, PartialEq)]
#[sea_orm(table_name = "pixels")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub floor: i16,
    pub x: i16,
    pub y: i16,
    pub color: i16,
    pub created_at: DateTime<Utc>,
    pub identity_id: i32,
    #[sea_orm(belongs_to, from = "identity_id", to = "number_id")]
    pub identity: HasOne<super::identity::Entity>,
}

impl ActiveModelBehavior for ActiveModel {}
