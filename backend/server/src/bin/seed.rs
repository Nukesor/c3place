//! Database seeding binary
//!
//! Seeds the database with a test group and identity.

use c3place_db::{DbClient, models};
use clap::Parser;
use sea_orm::ActiveValue;
use shared::{
    Config,
    eyre_prelude::*,
    identity::{create_signature, read_signing_key, signature_to_base64},
    install_tracing,
    log_prelude::*,
};
use uuid::uuid;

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

    let config = Config::new(None)?;

    seed(config).await
}

/// Seed the database with a test group and an identity that belongs to it.
async fn seed(config: Config) -> Result<()> {
    info!("Initializing DbClient for group creation");
    let db_client = DbClient::from_url(&config.database_url).await?;

    let Some(signing_key_path) = config.signing_key else {
        bail!("No signing key path is set");
    };
    let signer = read_signing_key(&signing_key_path)?;

    match db_client.get_group_by_name("test").await {
        Ok(group) => {
            info!("Seed group 'test' already exists (id={})", group.id);
        }
        Err(_) => {
            info!("Creating seed group 'test'");
            let group_insert = models::group::ActiveModel {
                name: ActiveValue::Set("test".into()),
                ..Default::default()
            };

            let group = db_client.create_group(group_insert).await?;

            // Create a non-random test identity that belongs to a test group.
            let identity = uuid!("00000000-0000-4000-8000-000000000000");
            let signature = create_signature(&signer, identity.as_bytes());
            let base_64_sig = signature_to_base64(&signature);

            println!("==================SEED IDENTITY==================");
            println!("Test Identity: {identity}\nTest Signatur: {base_64_sig}\n",);
            println!(
                "Test URL: {}/register?id={identity}&signature={base_64_sig}",
                config.server.base_url,
            );
            println!("==================SEED IDENTITY==================");

            let identity = models::identity::ActiveModel {
                id: ActiveValue::Set(identity),
                group_id: ActiveValue::Set(Some(group.id)),
                ..Default::default()
            };
            let _identity = db_client
                .create_identity(identity)
                .await
                .expect("Failed to create identity for test group");
        }
    };
    db_client.commit().await?;

    info!("Seed script complete");

    Ok(())
}
