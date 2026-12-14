#![allow(unsafe_code)]

use core::slice;
use std::{ffi::c_void, mem::MaybeUninit};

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
pub struct Canvas {
    pixels: Box<[u32]>,
}

pub struct Dimension {
    width: usize,
    height: usize,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            pixels: vec![0xFFFF_FFFF; Self::DIMENSION.width * Self::DIMENSION.height]
                .into_boxed_slice(),
        }
    }
}

impl Canvas {
    /// The dimension of a single tile.
    ///
    /// A canvas is cut into multiple square tiles so that clients can update parts of the canvas
    /// without pulling the whole thing.
    pub const TILE_DIMENSION: usize = 128;
    /// The amount of tiles on the X-axis
    pub const TILES_X: usize = 15;
    /// The amount of tiles on the Y-axis
    pub const TILES_Y: usize = 10;

    /// The total dimension of the canvas.
    /// Since we must be able to cut the canvas into a grid, each side must be a multiple of the
    /// tile dimension.
    // TODO: We might consider making this dynamic via a config later on.
    //       On the other hand, having constants, is **really** convenient since we have statically
    //       sized arrays that save us a lot of indexing logic headaches.
    pub const DIMENSION: Dimension = Dimension {
        width: Self::TILE_DIMENSION * Self::TILES_X,
        height: Self::TILE_DIMENSION * Self::TILES_Y,
    };

    /// Create a new empty white Canvas
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a pixel anywhere on the global canvas.
    ///
    /// The pixel must be ARGB encoded color, although the alpha channel is always implicitly set to
    /// `FF`.
    pub fn set_pixel(&mut self, x_pos: usize, y_pos: usize, pixel: u32) -> Result<()> {
        if x_pos >= Self::DIMENSION.width || y_pos >= Self::DIMENSION.height {
            bail!(
                "The coordinates x:{x_pos} y:{y_pos} are outside of the canvas' dimension: {}x{}",
                Self::DIMENSION.width,
                Self::DIMENSION.height,
            );
        }

        // Set the pixel and force the alpha channel to `FF`.
        self.pixels[y_pos * Self::DIMENSION.width + x_pos] = pixel | 0xFF00_0000;

        Ok(())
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
        if chunk_x >= Self::TILES_X || chunk_y >= Self::TILES_Y {
            bail!(
                "Cannot load image for tile x:{chunk_x} y:{chunk_y}. Doesn't fit into the canvas dimension"
            );
        }

        if x_pos >= Self::TILE_DIMENSION || y_pos >= Self::TILE_DIMENSION {
            bail!(
                "The coordinates x:{x_pos} y:{y_pos} are outside of a tile's dimension: {}x{}",
                Self::TILE_DIMENSION,
                Self::TILE_DIMENSION,
            );
        }

        // Translate the position inside the chunk to the position on the canvas.
        let canvas_x = chunk_x * Self::TILE_DIMENSION + x_pos;
        let canvas_y = chunk_y * Self::TILE_DIMENSION + y_pos;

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
        if chunk_x >= Self::TILES_X || chunk_y >= Self::TILES_Y {
            bail!(
                "Cannot load image for tile x:{chunk_x} y:{chunk_y}. Doesn't fit into the canvas dimension"
            );
        }

        if pixels.len() != Self::TILE_DIMENSION * Self::TILE_DIMENSION {
            bail!(
                "A tile must consist of exactly {0}x{0} ({1}) pixels, but {2} pixels were passed in.",
                Self::TILE_DIMENSION,
                Self::TILE_DIMENSION * Self::TILE_DIMENSION,
                pixels.len()
            );
        }

        // Set the alpha channel of all pixels to `FF`.
        for pixel in pixels.iter_mut() {
            *pixel |= 0xFF00_0000;
        }

        let top = chunk_y * Self::TILE_DIMENSION;
        let left = chunk_x * Self::TILE_DIMENSION;

        // Write the chunk pixels row by row
        let (rows, _) = pixels.as_chunks::<{ Self::TILE_DIMENSION }>();
        for (row, source) in rows.iter().enumerate() {
            // Get the start and end slice to where the row should be copied to.
            let start = (top + row) * Self::DIMENSION.width + left;
            let end = start + Self::TILE_DIMENSION;

            self.pixels[start..end].copy_from_slice(source);
        }

        Ok(())
    }

    pub fn encode_chunk(&mut self, chunk_x: usize, chunk_y: usize) -> Result<Vec<u8>> {
        if chunk_x >= Self::TILES_X {
            bail!("Cannot render chunk with X-index {chunk_x}, as it's out-of-grid");
        }

        if chunk_y >= Self::TILES_Y {
            bail!("Cannot render chunk with Y-index {chunk_y}, as it's out-of-grid");
        }

        let left = chunk_x * Self::TILE_DIMENSION;
        let top = chunk_y * Self::TILE_DIMENSION;

        let mut config = WebPConfig::new().map_err(|_| eyre!("libwebp version mismatch"))?;

        // For posterity on my beefy 9700X3D:
        // - Q: 90, M: 4 = <1ms per draw
        // - Q: 95, M: 5 = ~6ms per draw
        // - Q: 100, M: 6 = >110ms per draw

        // Lossless encode
        config.lossless = 1;
        // Highest compression effort
        config.quality = 90.0;
        // Slowest but best compressed encode.
        config.method = 4;

        // Validate the config
        if unsafe { WebPValidateConfig(&config) } == 0 {
            bail!("invalid encoder config");
        }

        let mut picture =
            WebPPicture::new().map_err(|_| eyre!("failed initializing WebPPicture"))?;

        // Set the picture dimensions and the colorscheme to ARGB.
        picture.use_argb = 1;
        picture.width = Self::TILE_DIMENSION as i32;
        picture.height = Self::TILE_DIMENSION as i32;

        // Point at the chunk's top left pixel.
        // We can use a neat feature, called `stride`, which allows us to read a sub-grid of the
        // whole image based on the image width.
        //
        // It basically scans `height` times `width` from the starting point.
        picture.argb = self.pixels[top * Self::DIMENSION.width + left..].as_mut_ptr();
        picture.argb_stride = Self::DIMENSION.width as i32;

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
        let mut canvas = Canvas::new();

        for x in 0..Canvas::TILES_X {
            for y in 0..Canvas::TILES_Y {
                canvas
                    .encode_chunk(x, y)
                    .unwrap_or_else(|_| panic!("Failed to render canvas chunk x:{x}/y:{y}"));
            }
        }
    }
}
