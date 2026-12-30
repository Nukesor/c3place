use std::fmt;

use num_enum::{IntoPrimitive, TryFromPrimitive};
use serde::{Deserialize, Serialize};
use strum::{EnumIter, IntoStaticStr};

/// The colors a pixel may have.
///
/// Json payloads use the variant name, the binary payloads use the integer.
#[derive(
    Clone,
    Copy,
    Debug,
    Deserialize,
    strum::Display,
    EnumIter,
    Eq,
    IntoPrimitive,
    IntoStaticStr,
    PartialEq,
    Serialize,
    TryFromPrimitive,
)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(u8)]
pub enum Palette {
    Black,
    PureWhite,
    White,
    Green,
    Cyan,
    Lavender,
    Blue,
    Purple,
    Pink,
    Salmon,
    Red,
    Orange,
    Yellow,
    LightGreen,
    DarkGreen,
    LightBrown,
    Brown,
}

impl Palette {
    pub fn to_color(&self) -> u32 {
        match self {
            Palette::Black => 0xff031202,
            Palette::PureWhite => 0xffffffff,
            Palette::White => 0xffdfeed5,
            Palette::Green => 0xff75b54b,
            Palette::Cyan => 0xff13aea3,
            Palette::Lavender => 0xff999fcd,
            Palette::Blue => 0xff2e6fce,
            Palette::Purple => 0xffb78fbf,
            Palette::Pink => 0xffeb5d9d,
            Palette::Salmon => 0xffeb6f83,
            Palette::Red => 0xffd7322d,
            Palette::Orange => 0xfff28931,
            Palette::Yellow => 0xfffab93e,
            Palette::LightGreen => 0xff7eae83,
            Palette::DarkGreen => 0xff3b5831,
            Palette::LightBrown => 0xffb69d93,
            Palette::Brown => 0xff584744,
        }
    }

    pub fn name(&self) -> &'static str {
        (*self).into()
    }

    pub fn to_web_color(&self) -> u32 {
        self.to_color().rotate_left(8)
    }

    pub fn as_web_hex_string(&self) -> String {
        format!("#{:08x}", self.to_web_color())
    }
}

/// Json-serialized payload that should be sent when setting a pixel via the websocket.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum SetPixelRequest {
    Pixel {
        floor: u8,
        x: u16,
        y: u16,
        color: Palette,
    },
}

pub fn is_zero(value: &usize) -> bool {
    *value == 0
}

/// Json-serialized payload that will be received upon setting a pixel via the websocket.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum SetPixelResponse {
    /// Pixel setting was successful.
    Success {
        /// How many pixels the client is still allowed to write.
        #[serde(skip_serializing_if = "is_zero", default)]
        contingent: usize,
        /// When the next pixel can be sent in milli-seconds
        next_pixel: u64,
    },
    /// You still have to wait a bit for the next pixel to be set.
    ///
    /// The value specifies when the next pixel can be sent in milli-seconds.
    TooEarly(u64),
    /// You tried setting pixels too aggressively and have been timed out for some time.
    /// Slow down pls.
    ///
    /// The value specifies when the next pixel can be sent in milli-seconds.
    TooManyRequests(u64),
    /// The event has ended :).
    /// Thx for being a part of it!
    EventEnded,
    /// Something went wrong, like a deserialization error.
    ///
    /// Usually, upon sending this, the server closes the socket.
    Error {
        message: String,
        source_error: String,
    },
}

/// Json-serialized payload that should be sent when setting a pixel via the websocket.
#[derive(Debug, Deserialize, Serialize)]
pub enum PixelFollowRequest {
    /// Subscribe to updates on a specific floor.
    Floor(u8),
}

/// Json-serialized payload that is used in the pixel update websocket if something goes
/// wrong.
///
/// Usually, upon sending this, the server closes the socket.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub enum PixelFollowResponse {
    /// Something went wrong, like a deserialization error.
    Error {
        message: String,
        source_error: String,
    },
}

/// Information about the pixel at a specific position of a floor.
#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PixelInfo {
    /// The number id of the identity that placed the pixel.
    /// `None` if nobody painted this position yet.
    pub number_id: Option<i32>,
}

/// The representation of a single pixel that's not bound to a specific floor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pixel {
    pub x: u16,
    pub y: u16,
    pub color: Palette,
}

impl Pixel {
    pub fn new(x: u16, y: u16, color: Palette) -> Self {
        Self { x, y, color }
    }

    // Compact a Pixel into a 5 byte slice.
    pub fn into_u64(self) -> [u8; 5] {
        let mut slice = [0; 5];
        slice[0..2].copy_from_slice(&self.x.to_be_bytes());
        slice[2..4].copy_from_slice(&self.y.to_be_bytes());
        slice[4] = self.color as u8;

        slice
    }

    // Byte decompact a Pixel from a byte slice
    pub fn try_from_slice(bytes: &[u8; 5]) -> Result<Self, String> {
        let x = u16::from_be_bytes([bytes[0], bytes[1]]);
        let y = u16::from_be_bytes([bytes[2], bytes[3]]);
        let color = bytes[4];
        let color =
            Palette::try_from(color).map_err(|_| format!("Invalid color {color} in pixel"))?;

        Ok(Pixel { x, y, color })
    }
}

impl fmt::Display for Pixel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Pixel ({}/{}) {}", self.x, self.y, self.color.name())
    }
}
