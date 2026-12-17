mod alignment_pattern;
mod capacity;
mod codewords;
mod encoded_bits;
mod finder_pattern;
use crate::generate::GenerateError;
use serde_repr::{Deserialize_repr, Serialize_repr};
use strum_macros::EnumIter;
use strum_macros::VariantArray;
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(
    Clone,
    Copy,
    PartialOrd,
    Ord,
    PartialEq,
    Eq,
    Hash,
    EnumIter,
    VariantArray,
    Debug,
    Serialize_repr,
    Deserialize_repr,
)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(
    feature = "wasm",
    tsify(
        into_wasm_abi,
        from_wasm_abi,
        type = "1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 | 19 | 20 | 21 | 22 | 23 | 24 | 25 | 26 | 27 | 28 | 29 | 30 | 31 | 32 | 33 | 34 | 35 | 36 | 37 | 38 | 39 | 40"
    )
)]
#[repr(u8)]
pub enum Version {
    V1 = 1,
    V2 = 2,
    V3 = 3,
    V4 = 4,
    V5 = 5,
    V6 = 6,
    V7 = 7,
    V8 = 8,
    V9 = 9,
    V10 = 10,
    V11 = 11,
    V12 = 12,
    V13 = 13,
    V14 = 14,
    V15 = 15,
    V16 = 16,
    V17 = 17,
    V18 = 18,
    V19 = 19,
    V20 = 20,
    V21 = 21,
    V22 = 22,
    V23 = 23,
    V24 = 24,
    V25 = 25,
    V26 = 26,
    V27 = 27,
    V28 = 28,
    V29 = 29,
    V30 = 30,
    V31 = 31,
    V32 = 32,
    V33 = 33,
    V34 = 34,
    V35 = 35,
    V36 = 36,
    V37 = 37,
    V38 = 38,
    V39 = 39,
    V40 = 40,
}

impl TryFrom<u8> for Version {
    type Error = GenerateError;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        match number {
            1 => Ok(Version::V1),
            2 => Ok(Version::V2),
            3 => Ok(Version::V3),
            4 => Ok(Version::V4),
            5 => Ok(Version::V5),
            6 => Ok(Version::V6),
            7 => Ok(Version::V7),
            8 => Ok(Version::V8),
            9 => Ok(Version::V9),
            10 => Ok(Version::V10),
            11 => Ok(Version::V11),
            12 => Ok(Version::V12),
            13 => Ok(Version::V13),
            14 => Ok(Version::V14),
            15 => Ok(Version::V15),
            16 => Ok(Version::V16),
            17 => Ok(Version::V17),
            18 => Ok(Version::V18),
            19 => Ok(Version::V19),
            20 => Ok(Version::V20),
            21 => Ok(Version::V21),
            22 => Ok(Version::V22),
            23 => Ok(Version::V23),
            24 => Ok(Version::V24),
            25 => Ok(Version::V25),
            26 => Ok(Version::V26),
            27 => Ok(Version::V27),
            28 => Ok(Version::V28),
            29 => Ok(Version::V29),
            30 => Ok(Version::V30),
            31 => Ok(Version::V31),
            32 => Ok(Version::V32),
            33 => Ok(Version::V33),
            34 => Ok(Version::V34),
            35 => Ok(Version::V35),
            36 => Ok(Version::V36),
            37 => Ok(Version::V37),
            38 => Ok(Version::V38),
            39 => Ok(Version::V39),
            40 => Ok(Version::V40),
            _ => Err(GenerateError::InvalidOption(format!(
                "The version must be 1 to 40, not {number}"
            ))),
        }
    }
}

impl From<Version> for u8 {
    fn from(version: Version) -> Self {
        version as u8
    }
}

impl Version {
    /// the width and height of the qr code without the quiet zone
    pub(crate) fn pixel_size(&self) -> u8 {
        (*self as u8) * 4 + 17
    }
}

#[cfg(test)]
mod tests {
    use super::Version;

    #[test]
    fn test_from_number() {
        for i in 1..=40 {
            let version = Version::try_from(i).unwrap();
            assert_eq!(version as u8, i);
        }
    }

    /// QR Code sizes. Each element refers to a version
    const EXPECTED_SYMBOL_SIZES: &[u8] = &[
        21, 25, 29, 33, 37, 41, 45, 49, 53, 57, 61, 65, 69, 73, 77, 81, 85, 89, 93, 97, 101, 105,
        109, 113, 117, 121, 125, 129, 133, 137, 141, 145, 149, 153, 157, 161, 165, 169, 173, 177,
    ];

    #[test]
    fn test_pixel_size() {
        for i in 1..=40 {
            let version = Version::try_from(i).unwrap();
            assert_eq!(version.pixel_size(), EXPECTED_SYMBOL_SIZES[i as usize - 1]);
        }
    }
}
