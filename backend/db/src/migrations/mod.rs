use sea_orm_migration::prelude::*;

mod m20250723_091722_init;

/// SeaORM database migration helper.
pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![Box::new(m20250723_091722_init::Migration)]
    }
}
