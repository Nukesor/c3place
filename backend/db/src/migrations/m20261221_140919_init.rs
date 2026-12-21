use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        // Create a smaller, internal index per identity
        db.execute_unprepared(
            r#"
            ALTER TABLE identities
              ADD COLUMN number_id SERIAL UNIQUE;
            "#,
        )
        .await?;

        // Create a pixel -> identity map
        db.execute_unprepared(
            r#"
            ALTER TABLE pixels
              ADD COLUMN identity_id INTEGER NOT NULL REFERENCES identities (number_id);
            "#,
        )
        .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        db.execute_unprepared("ALTER TABLE pixels DROP identity_id;")
            .await?;

        db.execute_unprepared("ALTER TABLE identities DROP number_id;")
            .await?;

        Ok(())
    }
}
