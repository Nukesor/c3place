//! Instructions to print stuff on a star TSP100II
//!
//! Docs can be found over here:
//! - https://www.starasia.com/Download/Manual/star_graphic_cm_en.pdf

use std::{fs::File, io::Write};

use shared::{
    config::{PrintColor, PrintSpeed, PrinterConfig},
    eyre_prelude::*,
};

/// Byte representation of all instructions we need
pub struct TSP100;

impl TSP100 {
    /// Enter Raster Mode
    /// `ESC * r A`
    pub const RASTER: &'static [u8] = &[0x1B, 0x2A, 0x72, 0x41];

    /// Set the pagelength to continuous, which is `0`.
    /// That way, we don't have to know the length,
    /// we just print until we decide to stop.
    /// `ESC * r P 0 NUL`
    pub const PAGE_LENGTH: &'static [u8] = &[0x1B, 0x2A, 0x72, 0x50, 0x30, 0x00];

    // Execute a form feed (FF), which ends the document and cuts it.
    //
    // `ESC FF NUL`
    pub const FORM_FEED: &'static [u8] = &[0x1B, 0x0C, 0x00];

    /// End Raster Mode
    /// `ESC * r B`
    pub const END_RASTER: &'static [u8] = &[0x1B, 0x2A, 0x72, 0x42];

    /// Set the print color
    /// `ESC * r K n NUL`
    pub fn print_color(color: PrintColor) -> [u8; 6] {
        let n = match color {
            PrintColor::Black => b'0',
            PrintColor::Cyan => b'1',
            PrintColor::Magenta => b'2',
            PrintColor::Yellow => b'3',
        };

        [0x1B, 0x2A, 0x72, 0x4B, n, 0x00]
    }

    /// Set the print speed
    /// `ESC * r Q n NUL`
    ///
    /// Slow speed gives the best QRCode quality.
    pub fn print_speed(speed: PrintSpeed) -> [u8; 6] {
        let n = match speed {
            PrintSpeed::High => b'0',
            PrintSpeed::Mid => b'1',
            PrintSpeed::Slow => b'2',
        };
        [0x1B, 0x2A, 0x72, 0x51, n, 0x00]
    }

    pub fn print_qrcode(config: &PrinterConfig) -> Result<()> {
        let mut message = Vec::new();
        message.extend(TSP100::RASTER);
        message.extend(TSP100::PAGE_LENGTH);
        message.extend(TSP100::print_speed(config.speed));
        message.extend(TSP100::print_color(config.color));
        message.extend(TSP100::FORM_FEED);
        message.extend(TSP100::END_RASTER);

        let mut file = File::options()
            .write(true)
            .open(&config.printer_location)
            .wrap_err(format!(
                "Failed to open printer at {:?}",
                config.printer_location
            ))?;

        file.write_all(&message)
            .wrap_err("Failed to write payload to printer")?;

        Ok(())
    }
}
