use chrono::{DateTime, Utc};
use sea_orm::entity::prelude::*;

/// A rendered canvas image of a floor.
///
/// The rendered images table holds information on the last pixel that was included in each
/// rendered image. This allows us to restore the last valid canvas state when restarting the
/// server.
#[sea_orm::model]
#[derive(Clone, Debug, DeriveEntityModel, PartialEq)]
#[sea_orm(table_name = "rendered_images")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub floor: i16,
    pub last_pixel_id: i32,
    pub created_at: DateTime<Utc>,
}

impl ActiveModelBehavior for ActiveModel {}
