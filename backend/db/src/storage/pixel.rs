use chrono::{DateTime, TimeDelta, Utc};

use crate::{
    models::{identity, pixel},
    storage_prelude::*,
};

impl DbClient {
    /// Insert a batch of pixels.
    ///
    /// Returns the id of the last inserted pixel, or `None` if the batch was empty.
    pub async fn insert_pixels(
        &self,
        pixels: Vec<pixel::ActiveModel>,
    ) -> Result<Option<i32>, DbErr> {
        let result = pixel::Entity::insert_many(pixels).exec(&self.tx).await?;
        Ok(result.last_insert_id)
    }

    /// Get the bulk of all pixel updates after a specific id.
    pub async fn pixels_for_floor_after(
        &self,
        after_id: i32,
        floor: i16,
    ) -> Result<Vec<pixel::Model>, DbErr> {
        pixel::Entity::find()
            .inner_join(identity::Entity)
            .filter(identity::Column::Banned.eq(false))
            .filter(pixel::Entity::COLUMN.id.gt(after_id))
            .filter(pixel::Entity::COLUMN.floor.eq(floor))
            .order_by_id_asc()
            .all(&self.tx)
            .await
    }

    /// Get the bulk of all pixel updates in an interval for a given floor.
    ///
    /// `after` is inclusive (>=), `before` is exclusive (<).
    pub async fn pixels_for_floor_interval(
        &self,
        floor: i16,
        after: DateTime<Utc>,
        before: DateTime<Utc>,
    ) -> Result<Vec<pixel::Model>, DbErr> {
        pixel::Entity::find()
            .inner_join(identity::Entity)
            .filter(identity::Column::Banned.eq(false))
            .filter(pixel::Entity::COLUMN.floor.eq(floor))
            .filter(pixel::Entity::COLUMN.created_at.gte(after))
            .filter(pixel::Entity::COLUMN.created_at.lt(before))
            .order_by_id_asc()
            .all(&self.tx)
            .await
    }

    /// Get the bulk of all pixel updates until a certain point in time for a given floor.
    ///
    /// `before` is exclusive (<).
    pub async fn pixels_for_floor_until(
        &self,
        floor: i16,
        before: DateTime<Utc>,
    ) -> Result<Vec<pixel::Model>, DbErr> {
        pixel::Entity::find()
            .inner_join(identity::Entity)
            .filter(identity::Column::Banned.eq(false))
            .filter(pixel::Entity::COLUMN.floor.eq(floor))
            .filter(pixel::Entity::COLUMN.created_at.lt(before))
            .order_by_id_asc()
            .all(&self.tx)
            .await
    }

    /// Get the pixel that was last placed at the given position.
    pub async fn latest_pixel_at(
        &self,
        floor: i16,
        x: i16,
        y: i16,
    ) -> Result<Option<pixel::Model>, DbErr> {
        pixel::Entity::find()
            .filter(pixel::Entity::COLUMN.floor.eq(floor))
            .filter(pixel::Entity::COLUMN.x.eq(x))
            .filter(pixel::Entity::COLUMN.y.eq(y))
            .order_by_id_desc()
            .one(&self.tx)
            .await
    }

    /// Get the number ids of all identities that own a currently visible pixel in a rectangle.
    ///
    /// Only the pixel that was last placed at each position is taken into account.
    /// The returned ids are unique and sorted in ascending order.
    pub async fn identities_in_rectangle(
        &self,
        floor: i16,
        x: i16,
        y: i16,
        width: u16,
        height: u16,
    ) -> Result<Vec<i32>, DbErr> {
        // Calculate the exclusive end in i32, as it may exceed the range of the i16 columns.
        let x_end = i32::from(x) + i32::from(width);
        let y_end = i32::from(y) + i32::from(height);

        let mut ids: Vec<i32> = pixel::Entity::find()
            .select_only()
            .column(pixel::Column::IdentityId)
            .distinct_on([pixel::Column::X, pixel::Column::Y])
            .filter(pixel::Column::Floor.eq(floor))
            .filter(pixel::Column::X.gte(i32::from(x)))
            .filter(pixel::Column::X.lt(x_end))
            .filter(pixel::Column::Y.gte(i32::from(y)))
            .filter(pixel::Column::Y.lt(y_end))
            .order_by_asc(pixel::Column::X)
            .order_by_asc(pixel::Column::Y)
            .order_by_desc(pixel::Column::Id)
            .into_tuple()
            .all(&self.tx)
            .await?;

        ids.sort_unstable();
        ids.dedup();

        Ok(ids)
    }

    /// Get all identities that set pixel in the last few minutes.
    ///
    /// We need this to restore the caching state when restarting the server.
    pub async fn pixel_identities_in_last_minutes(
        &self,
        floor: i16,
    ) -> Result<Vec<identity::Model>, DbErr> {
        let recent_identity_ids = pixel::Entity::find()
            .select_only()
            .column(pixel::Column::IdentityId)
            .filter(pixel::Column::CreatedAt.gt(Utc::now() - TimeDelta::try_minutes(2).unwrap()))
            .filter(pixel::Column::Floor.eq(floor))
            .into_query();

        identity::Entity::find()
            .filter(identity::Column::NumberId.in_subquery(recent_identity_ids))
            .order_by_asc(identity::Column::NumberId)
            .all(&self.tx)
            .await
    }
}
