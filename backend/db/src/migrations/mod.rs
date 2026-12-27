use sea_orm_migration::prelude::*;

mod m20250723_091722_init;
mod m20261221_140919_init;
mod m20261227_120000_pixel_position_index;

/// SeaORM database migration helper.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20250723_091722_init::Migration),
            Box::new(m20261221_140919_init::Migration),
            Box::new(m20261227_120000_pixel_position_index::Migration),
        ]
    }
}
