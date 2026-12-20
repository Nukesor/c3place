use std::{path::PathBuf, time::Duration};

use api_client::{ApiClient, types::SetPixelResponse};
use api_types::Palette;
use clap::{ArgAction, Parser, Subcommand};
use color_eyre::Result;
use rand::random_range;
use shared::{
    config::{CanvasConfig, Config},
    eyre_prelude::*,
    identity::{SigningKey, create_identity, read_signing_key, signature_to_base64},
    log_prelude::*,
    tracing::install_tracing,
};
use tokio::{
    task::JoinSet,
    time::{Instant, sleep, sleep_until},
};

#[derive(Parser)]
#[command(name = "chaos", about = "Chaos load tester")]
#[command(version = "1.0.0")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Path to configuration file
    ///
    /// Defaults to $XDG_CONFIG_HOME/.config/c3place.yaml
    #[arg(short, long, global = true)]
    pub config: Option<PathBuf>,

    /// Address to bind the server to
    #[arg(long)]
    host: Option<String>,

    /// Port to bind the server to
    #[arg(long)]
    port: Option<u16>,

    /// Verbose mode
    #[arg(short, long, action = ArgAction::Count)]
    pub verbose: u8,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Listeners
    Set {
        /// The amount of concurrent pixel setters
        #[arg(long, default_value = "5000")]
        count: usize,
    },
    Listen {
        /// The amount of concurrent pixel listeners
        #[arg(long, default_value = "5000")]
        count: usize,
    },
}

/// Simulate many clients that continuously set random pixels.
#[tokio::main(flavor = "multi_thread", worker_threads = 48)]
async fn main() -> Result<()> {
    install_tracing("RUST_LOG").wrap_err("Failed to initialize logging.")?;
    let cli = Cli::parse();

    let config = Config::new(cli.config.as_ref())?;
    let host = cli
        .host
        .unwrap_or(config.server.host.unwrap_or("127.0.0.1".to_string()));
    let port = cli.port.unwrap_or(config.server.port.unwrap_or(3000));
    let base_url = format!("http://{host}:{port}");

    let mut clients = JoinSet::new();
    match cli.command {
        Commands::Set { count } => {
            let signer = read_signing_key(&config.signing_key.wrap_err("Signing key must be set")?)
                .wrap_err("Failed to read public signature verification key")?;

            // Run all writer clients in parallel
            for _ in 0..count {
                clients.spawn(run_chaos_client(
                    base_url.clone(),
                    signer.clone(),
                    config.canvas.clone(),
                ));
            }
        }
        Commands::Listen { count } => {
            // Run all listener clients in parallel
            for _ in 0..count {
                clients.spawn(run_socket_client(base_url.clone(), config.canvas.clone()));
            }
        }
    }

    // Show any client errors
    while let Some(result) = clients.join_next().await {
        match result {
            Ok(Ok(())) => {}
            Ok(Err(err)) => error!("Client failed: {err:?}"),
            Err(err) => error!("Client failed: {err}"),
        }
    }

    Ok(())
}

// The initialization window in seconds.
const INIT_WINDOW: u64 = 20;

/// Set a random pixel on a random floor every few seconds as the given identity.
async fn run_chaos_client(
    base_url: String,
    signer: SigningKey,
    canvas: CanvasConfig,
) -> Result<()> {
    // Start at a random second, so that the clients don't all send at the same time.
    //
    // We give the clients some time to boot up and initialize themselves for a more even
    // traffic distribution.
    sleep(Duration::from_millis(random_range(
        0..INIT_WINDOW * 1000 * 5,
    )))
    .await;

    // Create and register a new identity
    let (identity, signature) =
        create_identity(&signer).wrap_err("Failed to create signed identity")?;
    let client = ApiClient::new(base_url.clone(), None);

    client
        .register_identity(identity, &signature_to_base64(&signature))
        .await
        .wrap_err("Failed to register signature")?;

    // Start sending pixels as the registered identity.
    let client = ApiClient::new(base_url, Some(identity.to_string()));
    let mut socket = client
        .connect_pixel_socket()
        .await
        .wrap_err_with(|| format!("Failed to open websocket for identity {identity}"))?;

    let (width, height) = canvas.dimensions();

    loop {
        let floor = random_range(0..canvas.floor_count) as u8;
        let x = random_range(0..width) as u16;
        let y = random_range(0..height) as u16;
        let color = Palette::try_from(random_range(0..10)).unwrap();

        socket
            .set_pixel(floor, x, y, color)
            .await
            .wrap_err_with(|| format!("Failed to send pixel for identity {identity}"))?;

        let response = socket.next_response().await;
        match response.wrap_err("Failed to read websocket response")? {
            Some(SetPixelResponse::Success {
                contingent,
                next_pixel,
            }) => {
                // We can still set some pixels, do so right away.
                if contingent > 0 {
                    continue;
                }

                // Wait until the next pixel can be set.
                if let Some(wait) = next_pixel {
                    sleep_until(Instant::now() + Duration::from_millis(wait)).await;
                }
            }
            // We were too fast, wait until the next pixel can be set.
            Some(SetPixelResponse::TooEarly(wait) | SetPixelResponse::TooManyRequests(wait)) => {
                sleep_until(Instant::now() + Duration::from_millis(wait)).await;
            }
            Some(response) => warn!("Identity {identity} got response: {response:?}"),
            None => bail!("Websocket was closed"),
        }
    }
}

/// Receive a stream of pixel updates.
async fn run_socket_client(base_url: String, canvas: CanvasConfig) -> Result<()> {
    let client = ApiClient::new(base_url, None);
    let mut socket = client
        .connect_pixel_update_socket(random_range(0..canvas.floor_count))
        .await
        .wrap_err("Failed to open pixel updater websocket")?;

    // Just receive updates.
    loop {
        #[allow(unused_variables)]
        let _update = socket
            .next_update()
            .await
            .wrap_err("Failed to get pixel update")?;

        //match update {
        //    Some(pixels) => trace!("Got pixel update with {} pixels", pixels.len()),
        //    None => bail!("Websocket was closed"),
        //}
    }
}
