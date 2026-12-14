//! Database seeding binary
//!
//! Seeds the database with a test user.

use c3place::password::hash_password;
use c3place_db::{DbClient, models};
use clap::Parser;
use sea_orm::ActiveValue;
use shared::{
    Config,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key},
    install_tracing,
    log_prelude::*,
};

/// CLI arguments for the seed binary.
#[derive(Parser)]
#[command(name = "seed")]
#[command(about = "Seed the test database with data.")]
struct Cli {}

/// Entry point for the seed binary.
#[tokio::main]
async fn main() -> Result<()> {
    let _cli = Cli::parse();

    color_eyre::install()?;
    install_tracing("RUST_LOG").wrap_err("Failed to initialize logging")?;

    let config = Config::new(&None)?;

    seed(config).await
}

/// Seed the database with a test user.
async fn seed(config: Config) -> Result<()> {
    info!("Initializing DbClient for user creation");
    let db_client = DbClient::from_url(&config.database_url).await?;

    let Some(signing_key_path) = config.signing_key else {
        bail!("No signing key path is set");
    };
    let signer = read_signing_key(&signing_key_path)?;

    match db_client.get_user_by_username("admin").await {
        Ok(user) => {
            info!("Seed user 'admin' already exists (id={})", user.id);
        }
        Err(_) => {
            info!("Creating seed user 'admin'");
            let user_insert = models::user::ActiveModel {
                username: ActiveValue::Set("admin".into()),
                is_admin: ActiveValue::Set(true),
                password_hash: ActiveValue::Set(hash_password("hunter2").unwrap()),
                ..Default::default()
            };

            let user = db_client.create_user(user_insert).await?;

            // Create an identity for the admin
            let (identity, _signature) =
                create_identity(&signer).expect("Failed to create signature");
            let identity = models::identity::ActiveModel {
                id: ActiveValue::Set(identity),
                user_id: ActiveValue::Set(user.id),
            };
            let _identity = db_client
                .create_identity(identity)
                .await
                .expect("Failed to create identity for db user");
        }
    };
    db_client.commit().await?;

    info!("Seed script complete");

    Ok(())
}
