use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
#[cfg(feature = "wasm")]
use tsify::Tsify;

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

    pub fn from_hex(hex: &str) -> Result<Self, String> {
        match hex.len() {
            4 => {
                let r = u8::from_str_radix(&hex[1..2], 16).map_err(|e| e.to_string())?;
                let g = u8::from_str_radix(&hex[2..3], 16).map_err(|e| e.to_string())?;
                let b = u8::from_str_radix(&hex[3..4], 16).map_err(|e| e.to_string())?;
                Ok(Color { r, g, b, a: 255 })
            }
            7 => {
                let r = u8::from_str_radix(&hex[1..3], 16).map_err(|e| e.to_string())?;
                let g = u8::from_str_radix(&hex[3..5], 16).map_err(|e| e.to_string())?;
                let b = u8::from_str_radix(&hex[5..7], 16).map_err(|e| e.to_string())?;
                Ok(Color { r, g, b, a: 255 })
            }
            9 => {
                let r = u8::from_str_radix(&hex[1..3], 16).map_err(|e| e.to_string())?;
                let g = u8::from_str_radix(&hex[3..5], 16).map_err(|e| e.to_string())?;
                let b = u8::from_str_radix(&hex[5..7], 16).map_err(|e| e.to_string())?;
                let a = u8::from_str_radix(&hex[7..9], 16).map_err(|e| e.to_string())?;
                Ok(Color { r, g, b, a })
            }
            _ => Err(format!("Invalid hex color: {}", hex)),
        }
    }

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

impl Into<String> for Color {
    fn into(self) -> String {
        self.to_hex()
    }
}

impl TryFrom<String> for Color {
    type Error = String;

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
        let color = Color::from_hex("#000").unwrap();
        assert_eq!(color.to_hex(), "#000000");
    }
}
