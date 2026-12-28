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

use std::time::Duration;

use color_eyre::eyre::{ContextCompat, Result, WrapErr};
pub use sea_orm::{
    ActiveValue,
    Database,
    DatabaseConnection,
    DatabaseTransaction,
    TransactionTrait,
};
use sea_orm::{ConnectOptions, ConnectionTrait, sqlx::postgres::PgConnectOptions};
use sea_orm_migration::MigratorTrait;

use crate::migrations::Migrator;

/// The maximum number of connections in the server's database pool.
const MAX_CONNECTIONS: u32 = 800;

/// How long a caller waits for a free connection before the acquire fails.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(2);

/// Create the database at the given URL if it doesn't exist,
/// run any migrations that have not run yet, and return a connection to the
/// database.
pub async fn connect_and_migrate(db_url: &str) -> Result<DatabaseConnection> {
    let mut options = ConnectOptions::new(db_url);
    options
        .max_connections(MAX_CONNECTIONS)
        .acquire_timeout(ACQUIRE_TIMEOUT);
    let db = Database::connect(options).await?;

    // Migrate
    let tx = db.begin().await?;
    Migrator::up(&tx, None).await?;
    tx.commit().await?;

    Ok(db)
}

/// Drop the database at the given URL and recreate it from scratch.
pub async fn recreate_database(db_url: &str) -> Result<()> {
    // Parse the database URL to get the target database name.
    let db_name = db_url
        .parse::<PgConnectOptions>()
        .wrap_err("Failed to parse database url")?
        .get_database()
        .wrap_err("Database url doesn't contain a database name")?
        .to_string();

    // Connect to the maintenance db
    let mut options = ConnectOptions::new(db_url);
    options.map_sqlx_postgres_opts(|options| options.database("postgres"));
    let maintenance_db = Database::connect(options)
        .await
        .wrap_err("Couldn't connect to the 'postgres' maintenance database")?;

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
