use c3place_db::Database;
use color_eyre::{Result, eyre::Context};
use sea_orm::ConnectionTrait;
use tokio_retry::{Retry, strategy::FixedInterval};

/// Clone a database from a `template` into a new database called `db_name`.
///
/// # Note
///
/// The database name part of `database_url` is not used.
pub async fn clone_db_from_template(
    base_url: &str,
    template_db: &str,
    db_name: &str,
) -> Result<String> {
    // Retry here because of a race condition that might sometimes result in errors if the
    // database is being accessed by, for example, another test thread doing a clone while creating
    // this thread's clone.
    let retry_strategy = FixedInterval::from_millis(100).take(100);
    Retry::start(retry_strategy, || async {
        clone_db_from_template_inner(base_url, template_db, db_name).await
    })
    .await
}

/// Separate function from [`clone_db_from_template`] for easy retries.
async fn clone_db_from_template_inner(
    base_url: &str,
    template_db: &str,
    db_name: &str,
) -> Result<String> {
    // Get DB Connection
    let maintenance_url = format!("{base_url}/postgres");
    let maintenance_db = Database::connect(&maintenance_url).await.wrap_err(format!(
        "Couldn't connect to PostgreSQL at '{maintenance_url}'"
    ))?;

    // Terminate any other active processes on the template database
    let db_name_owned = db_name.to_string();
    let template_db_owned = template_db.to_string();
    maintenance_db
        .execute_unprepared(&format!(
            r#"SELECT pg_terminate_backend(pg_stat_activity.pid)
        FROM pg_stat_activity WHERE pg_stat_activity.datname = '{template_db_owned}'
        AND pid <> pg_backend_pid();"#
        ))
        .await
        .wrap_err(format!(
            "Couldn't terminate connections on template database '{template_db_owned}'"
        ))?;

    // Create the database
    maintenance_db
        .execute_unprepared(&format!(
            r#"CREATE DATABASE "{db_name_owned}" TEMPLATE = "{template_db_owned}""#
        ))
        .await
        .wrap_err(format!("Couldn't create database '{db_name_owned}'"))?;

    let cloned_database_url = format!("{base_url}/{db_name}");
    Ok(cloned_database_url)
}

/// Remove a test database
pub async fn teardown_test_db(database_url: &str, db_name: &str) -> Result<()> {
    let (base_url, _template_db) = database_url.rsplit_once('/').unwrap();

    // Get DB Connection
    let maintenance_url = format!("{base_url}/postgres");
    let maintenance_db = Database::connect(&maintenance_url).await.wrap_err(format!(
        "Couldn't connect to PostgreSQL at '{maintenance_url}'"
    ))?;

    // Delete the test database with force to terminate connections
    let db_name = db_name.to_string();
    maintenance_db
        .execute_unprepared(&format!(r#"DROP DATABASE "{db_name}" WITH (FORCE)"#))
        .await
        .wrap_err(format!("Couldn't delete database '{db_name}'"))?;

    Ok(())
}
