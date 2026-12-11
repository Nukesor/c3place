use sea_orm_migration::prelude::*;

pub mod migrations;

#[tokio::main]
async fn main() {
    cli::run_cli(migrations::Migrator).await;
}
