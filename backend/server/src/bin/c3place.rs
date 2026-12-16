use c3place::{
    cli::{Cli, Commands},
    openapi::generate_openapi_schema,
    password::hash_password,
    serve,
};
use c3place_db::{DbClient, connect_and_migrate, models};
use clap::Parser;
use color_eyre::Result;
use sea_orm::{ActiveValue, Database};
use shared::{config::Config, eyre_prelude::*, tracing::install_tracing};

/// Entry point for the server binary.
#[tokio::main(flavor = "multi_thread", worker_threads = 16)]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    install_tracing("RUST_LOG").wrap_err("Failed to initialize logging.")?;

    let config = Config::new(cli.config.as_ref())?;

    match cli.command {
        Commands::Serve { host, port } => serve(host, port, config).await,
        Commands::Openapi { format, output } => generate_openapi_schema(format, output),

        Commands::Migrate {} => {
            let _ = connect_and_migrate(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            Ok(())
        }
        Commands::CreateUser {
            username,
            password,
            admin,
        } => {
            let db = Database::connect(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            let client = DbClient::from_db(&db).await?;

            let user = models::user::ActiveModel {
                username: ActiveValue::Set(username),
                password_hash: ActiveValue::Set(hash_password(&password).unwrap()),
                is_admin: ActiveValue::Set(admin),
                ..Default::default()
            };

            client.create_user(user).await?;
            client.commit().await?;

            Ok(())
        }
    }
}
