use std::{thread::sleep, time::Duration};

use qrcode::QrCode;
use shared::{
    Config,
    eyre_prelude::*,
    identity::{create_identity, read_signing_key, signature_to_base64},
    log_prelude::*,
    tracing::*,
};

use crate::star_driver::TSP100II;

mod star_driver;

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
            "{}/register?id={id}&signature={base_64_sig}",
            config.server.base_url
        );

        info!("Creating new identity QR code with URL: {url}");

        let qrcode = QrCode::new(&url).wrap_err(format!("Failed to create QR-code: {url}"))?;
        // Debug write to disk as png:
        // use image::Luma;
        //let image = qrcode
        //    .render::<Luma<u8>>()
        //    .build();
        //image
        //    .save("/tmp/qrcode.png")
        //    .wrap_err("Failed to write QR-code to disk")?;

        TSP100II::print_qrcode(&config.printer, qrcode).wrap_err("Failed printing")?;

        // Wait a few secs for the printer to do its job.
        sleep(Duration::from_secs(config.printer.timeout));

        // Read the print in case enter was spammed.
        stdin
            .read_line(&mut buffer)
            .wrap_err("Failed to read line from stdin")?;
    }
}
