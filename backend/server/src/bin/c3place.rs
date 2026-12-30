use c3place::{
    cli::{Cli, Commands},
    image::history::render_history,
    openapi::generate_openapi_schema,
    serve,
};
use c3place_db::{DbClient, connect_and_migrate, models, recreate_database};
use clap::Parser;
use color_eyre::Result;
use sea_orm::{ActiveValue, Database};
use shared::{config::Config, eyre_prelude::*, log_prelude::*, tracing::install_tracing};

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
        Commands::ResetDb {} => {
            info!("Dropping and recreating the database");
            recreate_database(&config.database_url)
                .await
                .wrap_err("Failed to recreate database")?;
            let _ = connect_and_migrate(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            Ok(())
        }
        Commands::Ban { number_ids } => {
            let db = Database::connect(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            let client = DbClient::from_db(&db).await?;

            let requested = number_ids.len();
            let banned = client.ban_identities(number_ids).await?;
            client.commit().await?;

            info!("Banned {banned} of {requested} requested identities");

            Ok(())
        }
        Commands::IdentitiesInRect {
            x,
            y,
            width,
            height,
            floor,
        } => {
            let db = Database::connect(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            let client = DbClient::from_db(&db).await?;

            let number_ids = client
                .identities_in_rectangle(floor, x, y, width, height)
                .await?;
            for number_id in number_ids {
                println!("{number_id}");
            }

            Ok(())
        }
        Commands::CreateGroup { name } => {
            let db = Database::connect(&config.database_url)
                .await
                .wrap_err("Failed to connect to database")?;
            let client = DbClient::from_db(&db).await?;

            let group = models::group::ActiveModel {
                name: ActiveValue::Set(name),
                ..Default::default()
            };

            client.create_group(group).await?;
            client.commit().await?;

            Ok(())
        }
        Commands::RenderHistory {
            floor,
            start,
            end,
            output,
            secs_per_frame,
        } => render_history(&config, floor, start, end, output, secs_per_frame).await,
    }
}
