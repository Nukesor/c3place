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

use color_eyre::eyre::{ContextCompat, Result, WrapErr};
use sea_orm::ConnectionTrait;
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
pub async fn connect_and_migrate(db_url: &str) -> Result<DatabaseConnection> {
    let db = Database::connect(db_url).await?;

    // Migrate
    let tx = db.begin().await?;
    Migrator::up(&tx, None).await?;
    tx.commit().await?;

    Ok(db)
}

/// Drop the database at the given URL and recreate it from scratch.
pub async fn recreate_database(db_url: &str) -> Result<()> {
    let (base_url, db_name) = db_url
        .rsplit_once('/')
        .wrap_err("Database url doesn't contain a database name")?;

    let maintenance_url = format!("{base_url}/postgres");
    let maintenance_db = Database::connect(&maintenance_url)
        .await
        .wrap_err_with(|| format!("Couldn't connect to PostgreSQL at '{maintenance_url}'"))?;

    // Force drop the db in case there're still open connections.
    maintenance_db
        .execute_unprepared(&format!(
            r#"DROP DATABASE IF EXISTS "{db_name}" WITH (FORCE)"#
        ))
        .await
        .wrap_err_with(|| format!("Failed to drop database '{db_name}'"))?;

    maintenance_db
        .execute_unprepared(&format!(r#"CREATE DATABASE "{db_name}""#))
        .await
        .wrap_err_with(|| format!("Failed to create database '{db_name}'"))?;

    Ok(())
}
