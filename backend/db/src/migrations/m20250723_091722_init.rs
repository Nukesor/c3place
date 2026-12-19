use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        // Enable extensions
        db.execute_unprepared(
            r#"
            -- UUID support
            CREATE EXTENSION IF NOT EXISTS "uuid-ossp";
            CREATE EXTENSION IF NOT EXISTS "citext";
            "#,
        )
        .await?;

        // Create function to manage updated_at column
        db.execute_unprepared(
            r#"
            CREATE OR REPLACE FUNCTION manage_updated_at(_tbl regclass) RETURNS VOID AS $$
            BEGIN
                EXECUTE format('CREATE TRIGGER set_updated_at BEFORE UPDATE ON %s
                                FOR EACH ROW EXECUTE PROCEDURE set_updated_at()', _tbl);
            END;
            $$ LANGUAGE plpgsql;

            CREATE OR REPLACE FUNCTION set_updated_at() RETURNS trigger AS $$
            BEGIN
                IF (
                    NEW IS DISTINCT FROM OLD AND
                    NEW.updated_at IS NOT DISTINCT FROM OLD.updated_at
                ) THEN
                    NEW.updated_at := current_timestamp;
                END IF;
                RETURN NEW;
            END;
            $$ LANGUAGE plpgsql;
            "#,
        )
        .await?;

        // Create groups table
        db.execute_unprepared(
            r#"
            CREATE TABLE groups (
              id UUID PRIMARY KEY DEFAULT uuid_generate_v4() NOT NULL,
              name CITEXT UNIQUE NOT NULL,

              created_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL,
              updated_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
            );
            "#,
        )
        .await?;

        // Setup updated_at trigger
        db.execute_unprepared("SELECT manage_updated_at('groups');")
            .await?;

        // Create identities table
        db.execute_unprepared(
            r#"
            CREATE TABLE identities (
              id UUID PRIMARY KEY DEFAULT uuid_generate_v4() NOT NULL,
              group_id UUID REFERENCES groups (id),
              created_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL,
              updated_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
            );
            "#,
        )
        .await?;

        // Create pixel history table
        // If we ever were to run this for a longer time, we would have to switch to BigSerial.
        // Right now we're calculating with a max of:
        // 40k identities * 3pixels/minute * 60 minutes * 24 hours * 4 days = ~700 million pixels
        db.execute_unprepared(
            r#"
            CREATE TABLE pixels (
              id SERIAL PRIMARY KEY,
              floor SMALLINT NOT NULL,
              x SMALLINT NOT NULL,
              y SMALLINT NOT NULL,
              color SMALLINT NOT NULL,
              created_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
            );
            "#,
        )
        .await?;

        // Rendered images table that holds information on the last pixel that was included in each
        // rendered image. This allows us to restore the last valid canvas state when restarting the
        // server.
        db.execute_unprepared(
            r#"
            CREATE TABLE rendered_images (
              id SERIAL PRIMARY KEY,
              floor SMALLINT NOT NULL,
              last_pixel_id integer,
              created_at timestamp with time zone DEFAULT CURRENT_TIMESTAMP NOT NULL
            );
            "#,
        )
        .await?;

        // Setup updated_at trigger
        db.execute_unprepared("SELECT manage_updated_at('identities');")
            .await?;

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let db = manager.get_connection();

        db.execute_unprepared("DROP TABLE IF EXISTS identities CASCADE;")
            .await?;
        db.execute_unprepared("DROP TABLE IF EXISTS groups CASCADE;")
            .await?;
        db.execute_unprepared("DROP TABLE IF EXISTS pixels CASCADE;")
            .await?;
        db.execute_unprepared("DROP TABLE IF EXISTS rendered_images CASCADE;")
            .await?;
        db.execute_unprepared("DROP FUNCTION IF EXISTS manage_updated_at(regclass) CASCADE;")
            .await?;
        db.execute_unprepared("DROP FUNCTION IF EXISTS set_updated_at() CASCADE;")
            .await?;

        Ok(())
    }
}
