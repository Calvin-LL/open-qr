use crate::generate::GenerateError;
use serde::{Deserialize, Serialize};
use std::{
    fmt::{Display, Formatter},
    str::FromStr,
};
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// A color with an alpha channel. As JSON it is a hex string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(try_from = "String", into = "String")]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi, type = "string"))]
pub struct Color {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

impl Color {
    pub const BLACK: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 255,
    };
    pub const WHITE: Self = Self {
        r: 255,
        g: 255,
        b: 255,
        a: 255,
    };
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };

    /// An opaque color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// A color with an alpha of 0 (transparent) to 255 (opaque).
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Reads `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, like CSS.
    pub fn from_hex(hex: &str) -> Result<Self, GenerateError> {
        let parse = || {
            let digits = hex
                .strip_prefix('#')?
                .chars()
                .map(|digit| digit.to_digit(16).map(|digit| digit as u8))
                .collect::<Option<Vec<_>>>()?;
            Some(match digits[..] {
                [r, g, b] => Self::rgb(r * 17, g * 17, b * 17),
                [r, g, b, a] => Self::rgba(r * 17, g * 17, b * 17, a * 17),
                [r1, r0, g1, g0, b1, b0] => Self::rgb(r1 * 16 + r0, g1 * 16 + g0, b1 * 16 + b0),
                [r1, r0, g1, g0, b1, b0, a1, a0] => {
                    Self::rgba(r1 * 16 + r0, g1 * 16 + g0, b1 * 16 + b0, a1 * 16 + a0)
                }
                _ => return None,
            })
        };
        parse().ok_or_else(|| GenerateError::InvalidOption(format!("Invalid hex color: {hex}")))
    }

    /// The color as `#rrggbb`, or `#rrggbbaa` when it is not opaque.
    pub fn to_hex(&self) -> String {
        self.to_string()
    }
}

impl Display for Color {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        if self.a == 255 {
            write!(formatter, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            write!(
                formatter,
                "#{:02x}{:02x}{:02x}{:02x}",
                self.r, self.g, self.b, self.a
            )
        }
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.to_hex()
    }
}

impl FromStr for Color {
    type Err = GenerateError;

    fn from_str(hex: &str) -> Result<Self, Self::Err> {
        Self::from_hex(hex)
    }
}

impl TryFrom<String> for Color {
    type Error = GenerateError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_hex(&value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_from_hex_blue() {
        let color = Color::from_hex("#0000ff").unwrap();
        assert_eq!(color.to_hex(), "#0000ff");
    }

    #[test]
    fn test_from_hex_uppercase() {
        let color = Color::from_hex("#ABCDEF").unwrap();
        assert_eq!(color.to_hex(), "#abcdef");
    }

    #[test]
    fn test_from_hex_mixed_case() {
        let color = Color::from_hex("#AbCdEf").unwrap();
        assert_eq!(color.to_hex(), "#abcdef");
    }

    #[test]
    fn test_roundtrip_common_colors() {
        let test_colors = [
            "#000000", // black
            "#ffffff", // white
            "#ff0000", // red
            "#00ff00", // green
            "#0000ff", // blue
            "#ffff00", // yellow
            "#ff00ff", // magenta
            "#00ffff", // cyan
            "#808080", // gray
            "#123456", // mixed color
        ];

        for hex in test_colors {
            let color = Color::from_hex(hex).unwrap();
            let result = color.to_hex();
            assert_eq!(result, hex.to_lowercase(), "Roundtrip failed for {}", hex);
        }
    }

    #[test]
    fn test_transparent_color() {
        let color = Color::from_hex("#00000000").unwrap();
        assert_eq!(color.to_hex(), "#00000000");
    }

    #[test]
    fn test_short_hex_color() {
        assert_eq!(Color::from_hex("#000").unwrap().to_hex(), "#000000");
        assert_eq!(Color::from_hex("#f0a").unwrap().to_hex(), "#ff00aa");
        assert_eq!(Color::from_hex("#f0a8").unwrap().to_hex(), "#ff00aa88");
    }

    #[test]
    fn anything_but_a_hex_color_is_an_error() {
        for text in [
            "", "#", "red", "000000", "#12345", "#gggggg", "#+1+1+1", "#é00",
        ] {
            assert!(Color::from_hex(text).is_err(), "{text}");
        }
    }
}
