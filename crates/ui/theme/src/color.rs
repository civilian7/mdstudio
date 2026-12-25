//! 색 값. 토큰 파일의 `#RRGGBB` / `#RRGGBBAA` 문자열을 읽는다(알파는 마지막, CSS와 같다).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer};

/// 8비트 RGBA 색.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// 색 문자열을 해석하지 못했다.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("색 문자열이 '#RRGGBB' 또는 '#RRGGBBAA' 형식이 아니다: {0:?}")]
pub struct ColorError(pub String);

impl Color {
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// 불투명 색.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// 알파만 바꾼 색.
    pub const fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    /// 완전 불투명인지.
    pub const fn is_opaque(self) -> bool {
        self.a == 255
    }

    /// `#RRGGBB`(불투명) 또는 `#RRGGBBAA` 문자열. GPUI 색 문자열과 같은 형식이다.
    pub fn to_hex(self) -> String {
        self.to_string()
    }
}

impl FromStr for Color {
    type Err = ColorError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let err = || ColorError(s.to_string());
        let hex = s.strip_prefix('#').ok_or_else(err)?;
        if !(hex.len() == 6 || hex.len() == 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(err());
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).map_err(|_| err());
        Ok(Self {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: if hex.len() == 8 { byte(6)? } else { 255 },
        })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 여섯_자리와_여덟_자리를_읽는다() {
        assert_eq!("#3871E1".parse(), Ok(Color::rgb(0x38, 0x71, 0xE1)));
        assert_eq!("#FFFFFF29".parse(), Ok(Color::rgba(255, 255, 255, 0x29)));
        assert_eq!(Color::rgba(255, 255, 255, 0x29).to_hex(), "#FFFFFF29");
        assert_eq!(Color::rgb(1, 2, 3).to_hex(), "#010203");
    }

    #[test]
    fn 잘못된_형식은_거부한다() {
        for bad in ["", "3871E1", "#38", "#3871E", "#GGGGGG", "#3871E1FF0"] {
            assert!(bad.parse::<Color>().is_err(), "{bad}");
        }
    }
}
