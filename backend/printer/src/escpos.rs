use std::fs::OpenOptions;

use escpos::{driver::FileDriver, printer::Printer, printer_options::PrinterOptions, utils::*};
use shared::{config::PrinterConfig, eyre_prelude::*};

/// Print instructions of the c3place bon for generic escpos compatible printers.
pub fn print_bon(config: &PrinterConfig, url: &str) -> Result<()> {
    // We print directly to the local /dev/usb device via the FileDriver
    let driver =
        FileDriver::open_with_options(&config.printer_location, OpenOptions::new().write(true))
            .wrap_err(format!(
                "Failed to open printer at {:?}",
                config.printer_location
            ))?;

    let mut printer = Printer::new(driver, Protocol::default(), Some(PrinterOptions::default()));
    printer
        .init()?
        // TODO: Figure out how to set speed/quality:
        // https://download4.epson.biz/sec_pubs/pos/reference_en/escpos/commands.html
        .smoothing(true)?;

    // Header
    printer
        // Center everything and make it bold
        .justify(JustifyMode::CENTER)?
        .bold(true)?
        // Print the header while making it a bit larger
        .size(2, 3)?
        .writeln("C3PLACE")?
        .reset_size()?
        .feeds(1)?;

    match config.design {
        shared::config::Design::Simple => {
            // Print the QR Code
            printer
                .qrcode_option(
                    url,
                    QRCodeOption::new(QRCodeModel::Model2, 8, QRCodeCorrectionLevel::M),
                )?
                .feeds(2)?
                // Print the footer, underlined and back to normal size
                .underline(UnderlineMode::Single)?
                .writeln("REGISTER NOW")?
                .feeds(2)?
                .print_cut()?;
        }
        shared::config::Design::Promotional => {
            printer
                .underline(UnderlineMode::Single)?
                .writeln("Scan to start painting")?
                .feeds(1)?
                // Print the QR Code
                .qrcode_option(
                    url,
                    QRCodeOption::new(QRCodeModel::Model2, 8, QRCodeCorrectionLevel::M),
                )?
                .feeds(1)?
                .size(2, 3)?
                .writeln("Take me with you!")?
                .underline(UnderlineMode::None)?
                .reset_size()?
                .feeds(1)?
                .justify(JustifyMode::LEFT)?
                .writeln("- This is your personal QR code!")?
                .writeln("- Only one code per person, let's keep it fair!")?
                .writeln("- Visit us at the Arch Linux assembly if your")?
                .writeln("  friends want to join :)")?
                .feeds(1)?
                .print_cut()?;
        }
    }

    Ok(())
}
