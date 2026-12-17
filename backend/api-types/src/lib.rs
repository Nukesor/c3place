pub mod error;
pub mod group;
pub mod identity;
pub mod pixel;

use std::array::IntoIter;

pub use error::*;
pub use group::*;
pub use identity::*;
pub use pixel::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
            0 => Ok(Self::White),
            1 => Ok(Self::Black),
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
