use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        // Allows to look up the latest pixel of a position without scanning the whole history.
        db.execute_unprepared(
            r#"
            CREATE INDEX pixels_position_idx ON pixels (floor, x, y, id DESC);
            "#,
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        db.execute_unprepared("DROP INDEX IF EXISTS pixels_position_idx;")
            .await?;

        Ok(())
    }
}
