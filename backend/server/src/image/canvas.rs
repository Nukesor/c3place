use core::slice;
use std::{ffi::c_void, mem::MaybeUninit};

use api_types::Palette;
use c3place_db::models::pixel;
use image::ImageFormat;
use libwebp_sys::{
    WebPConfig,
    WebPEncode,
    WebPMemoryWrite,
    WebPMemoryWriter,
    WebPMemoryWriterClear,
    WebPMemoryWriterInit,
    WebPPicture,
    WebPValidateConfig,
};
use shared::eyre_prelude::*;

/// The representation of a single canvas.
///
/// The idea is to have one canvas per floor.
/// Depending on the congress site, there may be multiple floors. The CCH, for example, had 4
/// floors.
///
/// The structure of the canvas is tightly tied to the encoding we'll be using, which is webp via
/// the `libwebp-sys` crate, which is a binding crate for the libwebp C-library.
///
/// `libwebp-sys` expects us to pass an array of `u32` ARGB, so we just use that for simplicity
/// sake.
#[derive(Clone, Debug)]
pub struct Canvas {
    /// The pixels of this canvas.
    pixels: Box<[u32]>,

    /// The side of a single square tile of a canvas.
    pub tile_size: usize,
    /// The amounts of tiles on the x-axis (width) of the canvas.
    pub tiles_amount_x: usize,
    /// The amounts of tiles on the y-axis (height) of the canvas.
    pub tiles_amount_y: usize,

    /// The total calculated width based on the amount of x-axis tiles.
    pub width: usize,
    /// The total calculated width based on the amount of y-axis tiles.
    pub height: usize,

    pub quality: f32,
    pub method: i32,
}

impl Canvas {
    /// Create a new empty white Canvas
    pub fn new(
        tile_size: usize,
        tiles_amount_x: usize,
        tiles_amount_y: usize,
        quality: f32,
        method: i32,
    ) -> Self {
        let width = tile_size * tiles_amount_x;
        let height = tile_size * tiles_amount_y;
        Self {
            pixels: vec![0xFFFF_FFFF; width * height].into_boxed_slice(),
            tile_size,
            tiles_amount_x,
            tiles_amount_y,
            width,
            height,
            quality,
            method,
        }
    }

    /// Set a pixel anywhere on the global canvas.
    ///
    /// The pixel must be ARGB encoded color, although the alpha channel is always implicitly set to
    /// `FF`.
    pub fn set_pixel(&mut self, x_pos: usize, y_pos: usize, pixel: u32) -> Result<()> {
        if x_pos >= self.width || y_pos >= self.height {
            bail!(
                "The coordinates x:{x_pos} y:{y_pos} are outside of the canvas' dimension: {}x{}",
                self.width,
                self.height,
            );
        }

        // Set the pixel and force the alpha channel to `FF`.
        self.pixels[y_pos * self.width + x_pos] = pixel | 0xFF00_0000;

        Ok(())
    }

    /// Set a pixel from a database pixel model.
    pub fn set_pixel_from_model(&mut self, pixel: &pixel::Model) -> Result<()> {
        let color = u8::try_from(pixel.color)
            .ok()
            .and_then(|color| Palette::try_from(color).ok());
        let Some(color) = color else {
            bail!("Skipping pixel with unknown color: {pixel:?}");
        };

        self.set_pixel(pixel.x as usize, pixel.y as usize, color.to_color())
    }

    pub fn get_pixel(&self, x_pos: usize, y_pos: usize) -> Option<u32> {
        if x_pos >= self.width || y_pos >= self.height {
            return None;
        }

        self.pixels.get(y_pos * self.width + x_pos).copied()
    }

    /// Set a pixel inside the grid of a specific chunk.
    ///
    /// The pixel must be ARGB encoded color, although the alpha channel is always implicitly set to
    /// `FF`.
    pub fn set_chunk_pixel(
        &mut self,
        chunk_x: usize,
        chunk_y: usize,
        x_pos: usize,
        y_pos: usize,
        pixel: u32,
    ) -> Result<()> {
        if chunk_x >= self.tiles_amount_x || chunk_y >= self.tiles_amount_y {
            bail!(
                "Cannot load image for tile x:{chunk_x} y:{chunk_y}. Doesn't fit into the canvas dimension"
            );
        }

        if x_pos >= self.tile_size || y_pos >= self.tile_size {
            bail!(
                "The coordinates x:{x_pos} y:{y_pos} are outside of a tile's dimension: {}x{}",
                self.tile_size,
                self.tile_size,
            );
        }

        // Translate the position inside the chunk to the position on the canvas.
        let canvas_x = chunk_x * self.tile_size + x_pos;
        let canvas_y = chunk_y * self.tile_size + y_pos;

        self.set_pixel(canvas_x, canvas_y, pixel)
    }

    /// Overwrite a whole tile with the given RGB pixels.
    ///
    /// This should only really be used for benchmarking and testing.
    /// The pixels array must also be the size of exactly one chunk big or an error is returned.
    pub fn load_tile(
        &mut self,
        chunk_x: usize,
        chunk_y: usize,
        mut pixels: Vec<u32>,
    ) -> Result<()> {
        if chunk_x >= self.tiles_amount_x || chunk_y >= self.tiles_amount_y {
            bail!(
                "Cannot load image for tile x:{chunk_x} y:{chunk_y}. Doesn't fit into the canvas dimension"
            );
        }

        if pixels.len() != self.tile_size * self.tile_size {
            bail!(
                "A tile must consist of exactly {0}x{0} ({1}) pixels, but {2} pixels were passed in.",
                self.tile_size,
                self.tile_size * self.tile_size,
                pixels.len()
            );
        }

        // Set the alpha channel of all pixels to `FF`.
        for pixel in pixels.iter_mut() {
            *pixel |= 0xFF00_0000;
        }

        let top = chunk_y * self.tile_size;
        let left = chunk_x * self.tile_size;

        // Write the chunk pixels row by row
        for (row, source) in pixels.chunks_exact(self.tile_size).enumerate() {
            // Get the start and end slice to where the row should be copied to.
            let start = (top + row) * self.width + left;
            let end = start + self.tile_size;

            self.pixels[start..end].copy_from_slice(source);
        }

        Ok(())
    }

    /// Encode the whole canvas as a single image.
    pub fn encode(&mut self) -> Result<Vec<u8>> {
        self.encode_region(0, 0, self.width, self.height)
    }

    /// Replace the whole canvas with that of an encoded image.
    ///
    /// The image must have exactly the canvas dimensions, otherwise an error is returned.
    /// For simplicity sake, the colors are **not** checked.
    pub fn load_webp(&mut self, bytes: &[u8]) -> Result<()> {
        let image = image::load_from_memory_with_format(bytes, ImageFormat::WebP)
            .wrap_err("Failed to decode webp image")?
            .into_rgb8();

        let (width, height) = (image.width() as usize, image.height() as usize);
        if width != self.width || height != self.height {
            bail!(
                "The image dimension {width}x{height} doesn't match the canvas dimension: {}x{}",
                self.width,
                self.height,
            );
        }

        // Iterate and load the pixels row by row.
        for (target, source) in self.pixels.iter_mut().zip(image.pixels()) {
            let [red, green, blue] = source.0;
            *target = u32::from_be_bytes([0xFF, red, green, blue]);
        }

        Ok(())
    }

    /// Encode a single chunk of the canvas as an image.
    pub fn encode_chunk(&mut self, chunk_x: usize, chunk_y: usize) -> Result<Vec<u8>> {
        if chunk_x >= self.tiles_amount_x {
            bail!("Cannot render chunk with X-index {chunk_x}, as it's out-of-grid");
        }

        if chunk_y >= self.tiles_amount_y {
            bail!("Cannot render chunk with Y-index {chunk_y}, as it's out-of-grid");
        }

        let left = chunk_x * self.tile_size;
        let top = chunk_y * self.tile_size;

        self.encode_region(left, top, self.tile_size, self.tile_size)
    }

    /// Encode a rectangular region of the canvas as an image.
    ///
    /// `left` and `top` are the canvas coordinates of the region's top left pixel.
    #[allow(unsafe_code)]
    fn encode_region(
        &mut self,
        left: usize,
        top: usize,
        width: usize,
        height: usize,
    ) -> Result<Vec<u8>> {
        // Since libwebp reads the pixels through a raw pointer, we must make sure that the region
        // is actually inside the canvas.
        if width == 0 || height == 0 || left + width > self.width || top + height > self.height {
            bail!(
                "The region x:{left} y:{top} with dimension {width}x{height} doesn't fit into the canvas' dimension: {}x{}",
                self.width,
                self.height,
            );
        }

        let mut config = WebPConfig::new().map_err(|_| eyre!("libwebp version mismatch"))?;

        // Lossless encode
        config.lossless = 1;
        // The compression effort
        config.quality = self.quality;
        // The tradeoff between encoding speed and compression.
        config.method = self.method;

        // Validate the config
        if unsafe { WebPValidateConfig(&config) } == 0 {
            bail!("invalid encoder config");
        }

        let mut picture =
            WebPPicture::new().map_err(|_| eyre!("failed initializing WebPPicture"))?;

        // Set the picture dimensions and the colorscheme to ARGB.
        picture.use_argb = 1;
        picture.width = width as i32;
        picture.height = height as i32;

        // Point at the region's top left pixel.
        // We can use a neat feature, called `stride`, which allows us to read a sub-grid of the
        // whole image based on the image width.
        //
        // It basically reads `height` rows of `width` pixels from the starting point and jumps
        // ahead by one canvas width to get to the next row.
        picture.argb = self.pixels[top * self.width + left..].as_mut_ptr();
        picture.argb_stride = self.width as i32;

        // Initalize the writer
        let mut writer = MaybeUninit::<WebPMemoryWriter>::uninit();
        unsafe { WebPMemoryWriterInit(writer.as_mut_ptr()) };
        let mut writer = unsafe { writer.assume_init() };
        picture.writer = Some(WebPMemoryWrite);
        picture.custom_ptr = (&raw mut writer).cast::<c_void>();

        // Encode the image. `WebPEncode` returns zero on failure.
        let success = unsafe { WebPEncode(&config, &mut picture) } != 0;

        // Copy the image to a vector
        let result = if success {
            Ok(unsafe { slice::from_raw_parts(writer.mem, writer.size) }.to_vec())
        } else {
            Err(eyre!("encoding failed: {:?}", picture.error_code))
        };
        // Clear the writer memory so we don't get a memory leak :3
        unsafe { WebPMemoryWriterClear(&mut writer) };

        result
    }
}

#[cfg(test)]
mod test {
    use super::*;

    // Make sure that all tiles can be rendered
    #[test]
    pub fn render_tiles() {
        let mut canvas = Canvas::new(128, 3, 3, 75.0, 2);

        for x in 0..canvas.tiles_amount_x {
            for y in 0..canvas.tiles_amount_y {
                canvas
                    .encode_chunk(x, y)
                    .unwrap_or_else(|_| panic!("Failed to render canvas chunk x:{x}/y:{y}"));
            }
        }
    }

    // Make sure that the whole canvas can be rendered
    #[test]
    pub fn render_canvas() {
        let mut canvas = Canvas::new(128, 3, 3, 75.0, 2);
        canvas.encode().expect("Failed to render the whole canvas");
    }
}
