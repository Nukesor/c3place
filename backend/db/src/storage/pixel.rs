use crate::{models::pixel, storage_prelude::*};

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
            .filter(pixel::Entity::COLUMN.id.gt(after_id))
            .filter(pixel::Entity::COLUMN.floor.eq(floor))
            .order_by_id_asc()
            .all(&self.tx)
            .await
    }
}
