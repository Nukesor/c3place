use std::{
    io::BufRead,
    sync::mpsc,
    thread::{self, sleep},
    time::Duration,
};

use clap::Parser;
use shared::{
    Config,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key, signature_to_base64},
    log_prelude::*,
    tracing::*,
};

use crate::star_driver::TSP100II;

mod escpos;
mod star_driver;

#[derive(Parser)]
#[command(name = "test-db")]
#[command(about = "Manage test databases")]
struct Cli {
    // Print X items
    #[arg(short, long)]
    amount: Option<usize>,

    // Don't use the printer
    #[arg(short, long, default_value = "false")]
    no_print: bool,

    /// Override the base URL from the config
    #[arg(long)]
    base_url: Option<String>,
}

pub fn main() -> Result<()> {
    install_tracing("RUST_LOG")?;
    let cli = Cli::parse();

    // Read the config from the default path.
    let config = Config::new(None)?;

    // Read the signing key for creating new signed identities.
    let Some(signing_key_path) = config.signing_key else {
        bail!("Got no path for the signing key");
    };
    let signer = read_signing_key(&signing_key_path)?;

    // Read then newlines in a separate thread and send one event per newline.
    // That way, we can detect newlines that arrive during a print and ignore them.
    let (sender, receiver) = mpsc::channel::<()>();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if let Err(err) = &line {
                error!("Failed to read line from stdin: {err}");
                // If we break, the reader disappears, which then panics the main loop.
                break;
            }
            if sender.send(()).is_err() {
                break;
            }
        }
    });

    let mut counter = 0;
    loop {
        if let Some(amount) = cli.amount {
            if counter >= amount {
                return Ok(());
            }
            info!("Printing QR Code Nr. {counter}");
        } else {
            // Wait until we get a newline.
            info!("Waiting for next newline");
            if receiver.recv().is_err() {
                info!("Stdin has been closed, shutting down");
                return Ok(());
            }
        }

        let (id, signature) = create_identity(&signer)?;
        let base_64_sig = signature_to_base64(&signature);

        let url = format!(
            "https://{}/register?id={id}&signature={base_64_sig}",
            cli.base_url
                .as_deref()
                .unwrap_or(config.server.base_url.trim_end_matches('/'))
        );

        info!("Creating new identity QR code with URL: {url}");

        if !cli.no_print {
            match config.printer.printer {
                shared::config::Printer::TSP100II => {
                    let printer = TSP100II::new(config.printer.clone());
                    printer.print_bon(&url).wrap_err("Failed printing")?;
                }
                shared::config::Printer::TMT20III => {
                    escpos::print_bon(&config.printer, &url).wrap_err("Failed printing")?
                }
            }
        } else {
            println!("{url}");
        }

        // Wait a few secs for the printer to do its job.
        sleep(Duration::from_secs(config.printer.timeout));

        // Discard all newlines that arrived while printing.
        receiver.try_iter().count();

        counter += 1;
    }
}
