//! Instructions to print stuff on a star TSP100II
//!
//! Docs can be found over here:
//! - https://www.starasia.com/Download/Manual/star_graphic_cm_en.pdf

use std::{fs::File, io::Write, iter::repeat_n};

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use qrcode::{Color, QrCode};
use shared::{
    config::{Font as ConfigFont, PrintColor, PrintSpeed, PrinterConfig},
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
pub struct TSP100II<'a> {
    font: FontRef<'a>,
    font_type: ConfigFont,
    config: PrinterConfig,
}

/// Where text should be positioned
pub enum JustifyMode {
    Left,
    // Centered text
    Center,
}

///// Where text should be positioned
/////
///// Text size for the DepartureMono font
//pub enum TextSize {
//    Header = 80,
//    Big = 64,
//    Small = 32,
//}

/// Font text sizes
pub struct TextSize {
    header: i32,
    big: i32,
    medium: i32,
    small: i32,
}

impl<'a> TSP100II<'a> {
    /// 8dot chunks per line.
    pub const CHUNKS_PER_LINE: usize = 72;

    /// Dots per line.
    pub const DOTS_PER_LINE: usize = Self::CHUNKS_PER_LINE * 8;

    /// The font that can be used used to render text.
    pub const PRESS_START_2P: &'static [u8] = include_bytes!("../fonts/PressStart2P-Regular.ttf");
    pub const DEPARTURE: &'static [u8] = include_bytes!("../fonts/DepartureMono-Regular.otf");
    pub const JERSEY: &'static [u8] = include_bytes!("../fonts/Jersey10-Regular.ttf");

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

    pub fn new(config: PrinterConfig) -> Self {
        let font = match &config.font {
            ConfigFont::PressStart2P => Self::PRESS_START_2P,
            ConfigFont::Departure => Self::DEPARTURE,
            ConfigFont::Jersey => Self::JERSEY,
        };

        // Load the font
        let font = FontRef::try_from_slice(font).expect("the font is valid");
        Self {
            font_type: config.font,
            font,
            config,
        }
    }

    pub fn print_bon(&self, url: &str) -> Result<()> {
        let qrcode = QrCode::new(url).wrap_err(format!("Failed to create QR-code: {url}"))?;
        // Debug write to disk as png:
        // use image::Luma;
        //let image = qrcode
        //    .render::<Luma<u8>>()
        //    .build();
        //image
        //    .save("/tmp/qrcode.png")
        //    .wrap_err("Failed to write QR-code to disk")?;

        let TextSize {
            header,
            big,
            medium,
            small,
        } = match self.config.font {
            shared::config::Font::PressStart2P => TextSize {
                header: 80,
                big: 32,
                medium: 24,
                small: 18,
            },
            shared::config::Font::Departure => TextSize {
                header: 80,
                big: 64,
                medium: 49,
                small: 32,
            },
            shared::config::Font::Jersey => TextSize {
                header: 112,
                big: 64,
                medium: 52,
                small: 38,
            },
        };

        let additional_line_spacing = match self.config.font {
            // The PressStart2P needs some extra line spacing, as it's really tightly packed.
            shared::config::Font::PressStart2P => 8,
            shared::config::Font::Departure => 0,
            shared::config::Font::Jersey => 0,
        };

        let mut message = Vec::new();
        message.extend(TSP100II::RASTER);
        message.extend(TSP100II::PAGE_LENGTH);
        message.extend(TSP100II::print_speed(self.config.speed));
        message.extend(TSP100II::print_color(self.config.color));

        // Header
        message.extend(Self::spacing_raster_payload(16));
        message.extend(self.text_raster_payload("C3PLACE", header, JustifyMode::Center)?);
        //message.extend(Self::spacing_raster_payload(32));

        match self.config.design {
            shared::config::Design::Simple => {
                // QR Code
                message.extend(Self::qrcode_raster_payload(qrcode)?);
                message.extend(Self::spacing_raster_payload(32));

                message.extend(self.text_raster_payload(
                    "Scan to start painting!",
                    medium,
                    JustifyMode::Center,
                )?);
                message.extend(Self::spacing_raster_payload(20));
            }
            shared::config::Design::Promotional => {
                message.extend(self.text_raster_payload(
                    "Scan to start painting!",
                    medium,
                    JustifyMode::Center,
                )?);
                message.extend(Self::spacing_raster_payload(32));

                // QR Code
                message.extend(Self::qrcode_raster_payload(qrcode)?);
                message.extend(Self::spacing_raster_payload(32));

                message.extend(self.text_raster_payload(
                    "Take me with you!",
                    big,
                    JustifyMode::Center,
                )?);
                message.extend(Self::spacing_raster_payload(20));

                // The jersey font is much more compact, which allows us to print more stuff onto
                // one line.
                if matches!(self.font_type, ConfigFont::Jersey) {
                    // Rule list
                    message.extend(self.text_raster_payload(
                        "- This is your personal QR code!",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "- Only one code per person, let's keep it fair!",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "- Visit us at the Arch Linux assembly if your",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "   friends want to join",
                        small,
                        JustifyMode::Left,
                    )?);
                } else {
                    // Rule list
                    message.extend(self.text_raster_payload(
                        "- This is your personal QR code!",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "- Only one code per person!",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "- Visit us at the Arch Linux",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "  assembly if your friends",
                        small,
                        JustifyMode::Left,
                    )?);
                    message.extend(Self::spacing_raster_payload(additional_line_spacing));
                    message.extend(self.text_raster_payload(
                        "  want to join",
                        small,
                        JustifyMode::Left,
                    )?);
                }

                message.extend(Self::spacing_raster_payload(20));
            }
        }

        message.extend(TSP100II::FORM_FEED);
        message.extend(TSP100II::END_RASTER);

        let mut file = File::options()
            .write(true)
            .open(&self.config.printer_location)
            .wrap_err(format!(
                "Failed to open printer at {:?}",
                self.config.printer_location
            ))?;

        file.write_all(&message)
            .wrap_err("Failed to write payload to printer")?;

        Ok(())
    }

    /// Append one raster line to a payload.
    fn push_raster_line(payload: &mut Vec<u8>, line: &[u8]) {
        // The printer expects the line length as a 2-byte u16 in little endian mode.
        let len = u16::try_from(line.len()).expect("a line is at most CHUNKS_PER_LINE bytes");
        let [n1, n2] = len.to_le_bytes();

        payload.extend([0x62, n1, n2]);
        payload.extend(line);
    }

    /// Create a payload of empty raster lines.
    pub fn spacing_raster_payload(lines: usize) -> Vec<u8> {
        if lines == 0 {
            return Vec::new();
        }

        let mut payload = Vec::new();
        for _ in 0..lines {
            Self::push_raster_line(&mut payload, &[0x00]);
        }

        payload
    }

    /// Create a raster payload that renders a single line of text in a given font size.
    ///
    /// Returns an error if the text doesn't fit onto a line.
    pub fn text_raster_payload(
        &self,
        text: &str,
        font_size: i32,
        justify: JustifyMode,
    ) -> Result<Vec<u8>> {
        let font = self.font.as_scaled(PxScale::from(font_size as f32));
        // Get the full text width in chars pixels to make sure it fits onto our printer.
        let text_width: f32 = text.chars().map(|c| font.h_advance(font.glyph_id(c))).sum();
        if text_width > Self::DOTS_PER_LINE as f32 {
            bail!(
                "Text {text:?} is {text_width} dots wide, which doesn't fit into {} dots",
                Self::DOTS_PER_LINE
            );
        }

        // Initialize a simple matrix as canvas for us to render the text into.
        // - Canvas height is font height + line gap
        // - Canvas width is the printer's dots per line.
        let height = (font.height() + font.line_gap()).ceil() as usize;
        let mut canvas = vec![vec![false; Self::DOTS_PER_LINE]; height];

        // The starting cursor position
        let mut cursor = match justify {
            //
            JustifyMode::Left => 0.0,
            // Center minus half the text width
            JustifyMode::Center => (Self::DOTS_PER_LINE as f32 - text_width) / 2.0,
        };

        // Iterate through the chars and render each char into our canvas.
        //
        // Most of this code is copy-pasted from the upstream example:
        // https://github.com/alexheretic/ab-glyph/blob/main/dev/examples/ascii.rs
        for character in text.chars() {
            let mut glyph = font.scaled_glyph(character);
            glyph.position = point(cursor, font.ascent());

            // Update cursor position
            cursor += font.h_advance(glyph.id);

            let Some(outline) = font.outline_glyph(glyph) else {
                continue;
            };
            let bounds = outline.px_bounds();
            outline.draw(|x, y, coverage| {
                let x = (bounds.min.x + x as f32) as usize;
                let y = (bounds.min.y + y as f32) as usize;

                // Some very rough shading approximation
                if coverage > 0.5
                    && let Some(dot) = canvas.get_mut(y).and_then(|row| row.get_mut(x))
                {
                    *dot = true;
                }
            });
        }

        // Now we got our pixel matrix, but we need to pack every 8 dots into one byte.
        let mut payload = Vec::new();
        for row in canvas {
            let packed: Vec<u8> = row
                .chunks(8)
                // Every 8 pixel chunk is appended onto the byte one bit at a time after shifting
                // everything to the left..
                .map(|chunk| chunk.iter().fold(0, |byte, dot| byte << 1 | u8::from(*dot)))
                .collect();
            Self::push_raster_line(&mut payload, &packed);
        }

        Ok(payload)
    }

    pub fn qrcode_raster_payload(qrcode: QrCode) -> Result<Vec<u8>> {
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
                Self::push_raster_line(&mut image_payload, &row_payload);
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
