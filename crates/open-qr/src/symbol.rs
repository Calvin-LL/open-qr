//! What the generator and the scanner both say about a QR code.

#[cfg(feature = "generate")]
use serde::{Deserialize, Serialize};
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// How much of a code may be damaged with the message still read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "generate",
    derive(
        strum_macros::EnumIter,
        strum_macros::VariantArray,
        Serialize,
        Deserialize
    )
)]
#[cfg_attr(feature = "generate", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
pub enum ErrorCorrectionLevel {
    /// Level L: 7% of the codewords can be restored.
    Low,
    /// Level M: 15% of the codewords can be restored.
    Medium,
    /// Level Q: 25% of the codewords can be restored.
    Quartile,
    /// Level H: 30% of the codewords can be restored.
    High,
}

/// The FNC1 marker of a code whose message follows an industry data format.
/// Readers report a GS (0x1D) byte wherever the format has a field
/// separator, so put that byte in the data where one belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "generate", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "generate", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
pub enum Fnc1 {
    /// FNC1 in first position: GS1 application identifiers.
    Gs1,
    /// FNC1 in second position: a format registered with AIM. The
    /// application indicator is the two-digit number itself, or a letter's
    /// ASCII value plus 100.
    Aim(u8),
}

/// Where a code sits in a message split over several codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "generate", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "generate", serde(rename_all = "camelCase"))]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
pub struct StructuredAppend {
    /// Position of this code in the sequence, starting at 0.
    pub index: u8,
    /// How many codes the sequence has, 1 to 16.
    pub total: u8,
    /// Every byte of the whole message XORed together. All codes of a
    /// sequence carry the same value, which is how a reader tells that two
    /// codes belong to the same message.
    pub parity: u8,
}

impl StructuredAppend {
    /// The most codes one message can be split over.
    pub const MAX_TOTAL: u8 = 16;
}

/// What a segment of a code's data holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "generate", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "generate", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
pub enum SegmentMode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
    Hanzi,
    /// The number of the character set of the Byte segments after it.
    Eci,
    /// The marker of GS1 or AIM formatted data.
    Fnc1,
    /// The position of the code in a message split over several codes.
    StructuredAppend,
}

/// The modules of a code, dark or light, without any styling: what to draw a
/// code from when neither the SVG nor the PNG fits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BitMatrix {
    size: u8,
    /// One bit a module, row by row, the first module in the lowest bit.
    packed_bits: Vec<u8>,
}

impl BitMatrix {
    pub(crate) fn from_packed_bits(size: u8, packed_bits: Vec<u8>) -> Self {
        Self { size, packed_bits }
    }

    /// Number of modules along one side.
    pub fn size(&self) -> u8 {
        self.size
    }

    /// Whether the module in column `x` of row `y` is dark. Modules outside
    /// the code are light.
    pub fn get(&self, x: u8, y: u8) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        let index = usize::from(y) * usize::from(self.size) + usize::from(x);
        self.packed_bits[index / 8] >> (index % 8) & 1 == 1
    }

    /// The rows from top to bottom, each from left to right, `true` for a
    /// dark module.
    pub fn rows(&self) -> impl Iterator<Item = impl Iterator<Item = bool> + '_> + '_ {
        (0..self.size).map(move |y| (0..self.size).map(move |x| self.get(x, y)))
    }

    /// Every module as one bit, row by row: module `i` is bit `i % 8`,
    /// counted from the lowest, of byte `i / 8`.
    pub fn packed_bits(&self) -> &[u8] {
        &self.packed_bits
    }
}
