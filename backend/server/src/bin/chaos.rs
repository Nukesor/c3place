use std::time::Duration;

use api_client::ApiClient;
use c3place::cli::Cli;
use clap::Parser;
use color_eyre::Result;
use shared::{
    config::Config,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key, signature_to_base64},
    tracing::install_tracing,
};
use tokio::time::sleep;

/// Send random bytes
#[tokio::main(flavor = "multi_thread", worker_threads = 16)]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    install_tracing("RUST_LOG").wrap_err("Failed to initialize logging.")?;

    let config = Config::new(cli.config.as_ref())?;
    let host = config.server.host.unwrap_or("127.0.0.1".to_string());
    let port = config.server.port.unwrap_or(3000);
    let signer = read_signing_key(&config.signing_key.wrap_err("Signing key must be set")?)
        .wrap_err("Failed to read public signature verification key")?;

    let mut identities = Vec::new();
    for _ in 0..500 {
        let (uuid, signature) =
            create_identity(&signer).wrap_err("Failed to create signed identity")?;
        let client = ApiClient::new(format!("{host}:{port}"), None);

        client
            .register_identity(uuid, &signature_to_base64(&signature))
            .await
            .wrap_err("Failed to register signature")?;

        identities.push(uuid);
    }

    loop {
        for identity in identities.iter() {
            let client = ApiClient::new(format!("{host}:{port}"), Some(identity.to_string()));
        }

        sleep(Duration::from_secs(20)).await;
    }
}
