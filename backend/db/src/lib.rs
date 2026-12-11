pub mod client;
pub mod migrations;
pub mod models;
pub mod storage;

pub use client::DbClient;

pub(crate) mod storage_prelude {
    pub use sea_orm::{
        ActiveValue::*,
        Condition,
        EntityLoaderTrait,
        ExprTrait,
        JoinType,
        QueryOrder,
        QuerySelect,
        QueryTrait,
        TryInsertResult,
        entity::prelude::*,
        prelude::*,
        sea_query::{Func, SimpleExpr},
    };
    pub use uuid::Uuid;

    pub use crate::client::DbClient;
}

use color_eyre::eyre::Result;
pub use sea_orm::{
    ActiveValue,
    Database,
    DatabaseConnection,
    DatabaseTransaction,
    TransactionTrait,
};
use sea_orm_migration::MigratorTrait;

use crate::migrations::Migrator;

/// Create the database at the given URL if it doesn't exist,
/// run any migrations that have not run yet, and return a connection to the
/// database.
pub async fn connect_and_migrate(db_url: String) -> Result<DatabaseConnection> {
    let db = Database::connect(db_url).await?;

    // Migrate
    let tx = db.begin().await?;
    Migrator::up(&tx, None).await?;
    tx.commit().await?;

    Ok(db)
}
