use crate::{models::rendered_image, storage_prelude::*};

impl DbClient {
    /// Get a image image by id.
    pub async fn get_rendered_image(&self, id: i32) -> Result<rendered_image::Model, DbErr> {
        rendered_image::Entity::find_by_id(id)
            .one(&self.tx)
            .await?
            .ok_or(DbErr::RecordNotFound(
                "Rendered image not found".to_string(),
            ))
    }

    /// Record that an image was rendered.
    ///
    /// `last_pixel_id` is the last pixel that was set on this image.
    pub async fn create_rendered_image(
        &self,
        floor: i16,
        last_pixel_id: i32,
    ) -> Result<rendered_image::Model, DbErr> {
        rendered_image::ActiveModel {
            floor: Set(floor),
            last_pixel_id: Set(last_pixel_id),
            ..Default::default()
        }
        .insert(&self.tx)
        .await
    }

    /// Get the last rendered image for a floor.
    ///
    /// If none exists yet, exit.
    pub async fn last_rendered_image(
        &self,
        floor: i16,
    ) -> Result<Option<rendered_image::Model>, DbErr> {
        rendered_image::Entity::find()
            .filter(rendered_image::Entity::COLUMN.floor.eq(floor))
            .order_by_desc(rendered_image::Entity::COLUMN.id)
            .one(&self.tx)
            .await
    }
}
