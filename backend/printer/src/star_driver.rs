//! Instructions to print stuff on a star TSP100II
//!
//! Docs can be found over here:
//! - https://www.starasia.com/Download/Manual/star_graphic_cm_en.pdf

use std::{fs::File, io::Write, iter::repeat_n};

use qrcode::{Color, QrCode};
use shared::{
    config::{PrintColor, PrintSpeed, PrinterConfig},
    eyre_prelude::*,
};

/// Driver struct with all instructions and helper functions to print.
///
/// Necessary background stats for understanding the code:
/// - The TSP100II can use
///     - 72mm for 80mm paper
///     - 51mm for 58mm paper
/// - 203 dpi resolution
///
/// To calculate a line's width: `72mm * ~203dots/inch = 576 dots`
/// So in raster mode, we have to send 576 dots per line.
///
/// Turns out, this is a resolution of 8 dots/mm. I hate inches.
pub struct TSP100II;

impl TSP100II {
    /// 8dot chunks per line.
    pub const CHUNKS_PER_LINE: usize = 72;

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

    /// Append one raster line to a payload.
    fn push_line(payload: &mut Vec<u8>, line: &[u8]) {
        // The printer expects the line length as a 2-byte u16 in little endian mode.
        let len = u16::try_from(line.len()).expect("a line is at most CHUNKS_PER_LINE bytes");
        let [n1, n2] = len.to_le_bytes();

        payload.extend([0x62, n1, n2]);
        payload.extend(line);
    }

    pub fn print_qrcode(config: &PrinterConfig, qrcode: QrCode) -> Result<()> {
        let mut message = Vec::new();
        message.extend(TSP100II::RASTER);
        message.extend(TSP100II::PAGE_LENGTH);
        message.extend(TSP100II::print_speed(config.speed));
        message.extend(TSP100II::print_color(config.color));
        message.extend(Self::qrcode_payload(qrcode)?);
        message.extend(TSP100II::FORM_FEED);
        message.extend(TSP100II::END_RASTER);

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

    /// Build the payload to print the qrcode.
    ///
    /// Each pixel line gets its own instruction and the printer expect the dots to be byte-packed.
    /// I.e. 8 pixels -> 1 byte.
    pub fn qrcode_payload(qrcode: QrCode) -> Result<Vec<u8>> {
        let width = qrcode.width();

        // For simplicity sake, we just make every individual QR-code square 8 dots wide.
        // That way, we can give don't have to carry over bits between squares and can calculate in
        // 8bit chunks.
        if width > Self::CHUNKS_PER_LINE {
            bail!(
                "QR-code with {width} squares doesn't fit into {} chunks per line",
                Self::CHUNKS_PER_LINE
            );
        }

        // Get the amount of padding chunks to center the QR code.
        // We only need padding on the left, the right side is just auto-truncated.
        let left_padding = (Self::CHUNKS_PER_LINE - width) / 2;
        // Convert the qrcode into a single stream of black/white.
        let qrcode_colors = qrcode.into_colors();
        let mut squares = qrcode_colors.iter();

        let mut image_payload = Vec::new();

        // We have Y rows of squares
        for _y in 0..width {
            let mut row_payload = Vec::new();

            // Prepend the padding squares
            row_payload.extend(repeat_n(0x00, left_padding));

            // Get the squares for this row.
            for _x in 0..width {
                let next = squares.next().expect("we know the width");
                match next {
                    Color::Light => row_payload.push(0x00),
                    Color::Dark => row_payload.push(0xFF),
                }
            }

            // Each row of squares is 8 pixels high, so we need print the same pixel line 8 times.
            for _ in 0..8 {
                Self::push_line(&mut image_payload, &row_payload);
            }
        }

        // Debug print the QR code to the terminal
        //{
        //    let line_len = 3 + left_padding + width;
        //    // Only show every 8th row, since we send 8 rows per square.
        //    for line in image_payload.chunks(line_len).step_by(8) {
        //        // Skip the first three instruction bytes
        //        let row: String = line[3..]
        //            .iter()
        //            .map(|chunk| match chunk {
        //                0xFF => '\u{2588}',
        //                0x00 => ' ',
        //                _ => panic!("chunks should be either fully black or fully white"),
        //            })
        //            .collect();
        //        println!("{row}");
        //    }
        //}

        Ok(image_payload)
    }
}
