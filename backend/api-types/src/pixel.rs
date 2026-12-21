use std::{array::IntoIter, fmt::Display};

use serde::{Deserialize, Serialize};

/// The colors a pixel may have.
///
/// Json payloads use the variant name, the binary payloads use the integer.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[repr(u8)]
pub enum Palette {
    Black = 0,
    White = 1,
    Green = 2,
    Cyan = 3,
    Purple = 4,
    Pink = 5,
    Red = 6,
    Orange = 7,
    Yellow = 8,
    Brown = 9,
}

impl Palette {
    pub fn to_color(&self) -> u32 {
        match self {
            Palette::Black => 0xff010f00,
            Palette::White => 0xffdfefd2,
            Palette::Green => 0xff73b94d,
            Palette::Cyan => 0xff14aca3,
            Palette::Purple => 0xff979ecf,
            Palette::Pink => 0xffef5e97,
            Palette::Red => 0xffea6e86,
            Palette::Orange => 0xffef892b,
            Palette::Yellow => 0xfff4bd3a,
            Palette::Brown => 0xff615443,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Palette::Black => "black",
            Palette::White => "white",
            Palette::Green => "green",
            Palette::Cyan => "cyan",
            Palette::Purple => "purple",
            Palette::Pink => "pink",
            Palette::Red => "red",
            Palette::Orange => "orange",
            Palette::Yellow => "yellow",
            Palette::Brown => "brown",
        }
    }

    pub fn to_web_color(&self) -> u32 {
        self.to_color().rotate_left(8)
    }

    pub fn as_web_hex_string(&self) -> String {
        format!("#{:08x}", self.to_web_color())
    }

    pub fn iter() -> IntoIter<Palette, 10> {
        [
            Palette::Black,
            Palette::White,
            Palette::Green,
            Palette::Cyan,
            Palette::Purple,
            Palette::Pink,
            Palette::Red,
            Palette::Orange,
            Palette::Yellow,
            Palette::Brown,
        ]
        .into_iter()
    }
}
impl TryFrom<u8> for Palette {
    type Error = ();

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Black),
            1 => Ok(Self::White),
            2 => Ok(Self::Green),
            3 => Ok(Self::Cyan),
            4 => Ok(Self::Purple),
            5 => Ok(Self::Pink),
            6 => Ok(Self::Red),
            7 => Ok(Self::Orange),
            8 => Ok(Self::Yellow),
            9 => Ok(Self::Brown),
            _ => Err(()),
        }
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
        #[serde(skip_serializing_if = "Option::is_none", default)]
        next_pixel: Option<u64>,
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

impl Display for Pixel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pixel ({}/{}) {}", self.x, self.y, self.color.name())
    }
}
