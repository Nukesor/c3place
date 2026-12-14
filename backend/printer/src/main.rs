use std::{thread::sleep, time::Duration};

use shared::{
    Config,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key, signature_to_base64},
    log_prelude::*,
    tracing::*,
};

pub fn main() -> Result<()> {
    install_tracing("RUST_LOG")?;

    // Read the config from the default path.
    let config = Config::new(None)?;

    // Read the signing key for creating new signed identities.
    let Some(signing_key_path) = config.signing_key else {
        bail!("Got no path for the signing key");
    };
    let signer = read_signing_key(&signing_key_path)?;

    // Get stdin ready for reading
    let stdin = std::io::stdin();
    let mut buffer = String::new();

    loop {
        // Blocking read until we get a newline.
        info!("Waiting for next newline");
        stdin
            .read_line(&mut buffer)
            .wrap_err("Failed to read line from stdin")?;

        let (id, signature) = create_identity(&signer)?;
        let base_64_sig = signature_to_base64(&signature);

        let url = format!(
            "{}/register?id={id}&signatur={base_64_sig}",
            config.server.base_url
        );

        info!("Creating new identity QR code with URL: {url}");

        // TOOD: Print that shit

        // Wait 2 secs for good measure.
        sleep(Duration::from_secs(2));

        // Read the print in case enter was spammed.
        stdin
            .read_line(&mut buffer)
            .wrap_err("Failed to read line from stdin")?;
    }
}
