use chrono::{TimeDelta, Utc};
use sea_orm::entity::prelude::*;

use crate::{
    models::{identity, pixel},
    storage_prelude::*,
};

impl DbClient {
    /// Return some global stats.
    pub async fn get_stats(&self) -> Result<(u64, u64, u64, u64), DbErr> {
        let pixels = pixel::Entity::find().count(&self.tx).await?;
        let pixel_rate = pixel::Entity::find()
            .filter(
                pixel::Entity::COLUMN
                    .created_at
                    .gt(Utc::now() - TimeDelta::try_minutes(5).unwrap()),
            )
            .count(&self.tx)
            .await?;

        let users = identity::Entity::find().count(&self.tx).await?;
        let users_in_last_hour = identity::Entity::find()
            .filter(
                identity::Entity::COLUMN
                    .created_at
                    .gt(Utc::now() - TimeDelta::try_minutes(60).unwrap()),
            )
            .count(&self.tx)
            .await?;

        Ok((users, users_in_last_hour, pixels, pixel_rate))
    }
}
