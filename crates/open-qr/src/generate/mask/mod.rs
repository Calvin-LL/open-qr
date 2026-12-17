pub mod penalty;

use crate::generate::GenerateError;
use crate::generate::canvas::PixelCanvas;
use crate::generate::utils::RowCol;
use serde_repr::{Deserialize_repr, Serialize_repr};
use strum_macros::EnumIter;
use strum_macros::VariantArray;
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(
    EnumIter,
    VariantArray,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
    Serialize_repr,
    Deserialize_repr,
)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(
    feature = "wasm",
    tsify(into_wasm_abi, from_wasm_abi, type = "0 | 1 | 2 | 3 | 4 | 5 | 6 | 7")
)]
#[repr(u8)]
pub enum MaskPattern {
    P0,
    P1,
    P2,
    P3,
    P4,
    P5,
    P6,
    P7,
}

impl TryFrom<u8> for MaskPattern {
    type Error = GenerateError;

    fn try_from(number: u8) -> Result<Self, Self::Error> {
        match number {
            0 => Ok(MaskPattern::P0),
            1 => Ok(MaskPattern::P1),
            2 => Ok(MaskPattern::P2),
            3 => Ok(MaskPattern::P3),
            4 => Ok(MaskPattern::P4),
            5 => Ok(MaskPattern::P5),
            6 => Ok(MaskPattern::P6),
            7 => Ok(MaskPattern::P7),
            _ => Err(GenerateError::InvalidOption(format!(
                "The mask pattern must be 0 to 7, not {number}"
            ))),
        }
    }
}

impl From<MaskPattern> for u8 {
    fn from(mask_pattern: MaskPattern) -> Self {
        mask_pattern as u8
    }
}

impl MaskPattern {
    /// The vertical period of the pattern: the mask value at (row, col)
    /// only depends on the row through row % period.
    pub(crate) const fn row_period(&self) -> u8 {
        match self {
            MaskPattern::P0 | MaskPattern::P1 => 2,
            MaskPattern::P2 => 1,
            MaskPattern::P3 => 3,
            MaskPattern::P4 => 4,
            MaskPattern::P5 | MaskPattern::P6 | MaskPattern::P7 => 6,
        }
    }

    /// Get the mask value at position according to the mask pattern
    pub(crate) const fn get_mask_at_coords(pattern: MaskPattern, row: u8, col: u8) -> bool {
        match pattern {
            MaskPattern::P0 => (row as u16 + col as u16) % 2 == 0,
            MaskPattern::P1 => row % 2 == 0,
            MaskPattern::P2 => col % 3 == 0,
            MaskPattern::P3 => (row as u16 + col as u16) % 3 == 0,
            MaskPattern::P4 => ((row as u16 / 2) + (col as u16 / 3)) % 2 == 0,
            MaskPattern::P5 => {
                ((row as u16 * col as u16) % 2) + ((row as u16 * col as u16) % 3) == 0
            }
            MaskPattern::P6 => {
                (((row as u16 * col as u16) % 2) + ((row as u16 * col as u16) % 3)) % 2 == 0
            }
            MaskPattern::P7 => {
                (((row as u16 * col as u16) % 3) + ((row as u16 + col as u16) % 2)) % 2 == 0
            }
        }
    }

    /// Get the mask value at position according to the mask pattern
    pub(crate) fn get_mask_at(&self, coords: RowCol<u8>) -> bool {
        Self::get_mask_at_coords(*self, coords.row(), coords.col())
    }
}

/// Precomputed bit-packed mask rows for all 8 patterns, up to 6 rows per
/// vertical period and 3 u64 words (192 columns, covering Version 40's 177).
const fn build_mask_pattern_table() -> [[[u64; 3]; 6]; 8] {
    let patterns = [
        MaskPattern::P0,
        MaskPattern::P1,
        MaskPattern::P2,
        MaskPattern::P3,
        MaskPattern::P4,
        MaskPattern::P5,
        MaskPattern::P6,
        MaskPattern::P7,
    ];
    let mut table = [[[0u64; 3]; 6]; 8];
    let mut pattern_index = 0usize;
    while pattern_index < 8 {
        let pattern = patterns[pattern_index];
        let period = pattern.row_period() as usize;
        let mut row = 0usize;
        while row < period {
            let mut word = 0usize;
            while word < 3 {
                let mut bits = 0u64;
                let mut bit = 0usize;
                while bit < 64 {
                    let col = word * 64 + bit;
                    if col < 177 && MaskPattern::get_mask_at_coords(pattern, row as u8, col as u8) {
                        bits |= 1u64 << bit;
                    }
                    bit += 1;
                }
                table[pattern_index][row][word] = bits;
                word += 1;
            }
            row += 1;
        }
        pattern_index += 1;
    }
    table
}

pub(crate) static MASK_PATTERN_TABLE: [[[u64; 3]; 6]; 8] = build_mask_pattern_table();

impl PixelCanvas {
    /// Apply the mask pattern to the pixel matrix
    /// Skips reserved pixels and XORs the mask value with each pixel
    pub fn apply_mask(&mut self, mask_pattern: &MaskPattern) {
        let period = mask_pattern.row_period() as usize;
        let pattern_rows = &MASK_PATTERN_TABLE[*mask_pattern as usize];
        let mut period_row = 0usize;
        for pixels in self.rows_mut() {
            let row_bits = &pattern_rows[period_row];
            for (col, pixel) in pixels.iter_mut().enumerate() {
                let pixel = pixel.as_mut().unwrap();
                if !pixel.reserved() {
                    pixel.value ^= ((row_bits[col >> 6] >> (col & 63)) & 1) != 0;
                }
            }
            period_row += 1;
            if period_row == period {
                period_row = 0;
            }
        }
    }
}

// Expected patterns from TypeScript tests (6x6 matrices)
#[cfg(test)]
pub const EXPECTED_PATTERN_0: &[u8] = &[
    1, 0, 1, 0, 1, 0, //
    0, 1, 0, 1, 0, 1, //
    1, 0, 1, 0, 1, 0, //
    0, 1, 0, 1, 0, 1, //
    1, 0, 1, 0, 1, 0, //
    0, 1, 0, 1, 0, 1, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_1: &[u8] = &[
    1, 1, 1, 1, 1, 1, //
    0, 0, 0, 0, 0, 0, //
    1, 1, 1, 1, 1, 1, //
    0, 0, 0, 0, 0, 0, //
    1, 1, 1, 1, 1, 1, //
    0, 0, 0, 0, 0, 0, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_2: &[u8] = &[
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 1, 0, 0, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_3: &[u8] = &[
    1, 0, 0, 1, 0, 0, //
    0, 0, 1, 0, 0, 1, //
    0, 1, 0, 0, 1, 0, //
    1, 0, 0, 1, 0, 0, //
    0, 0, 1, 0, 0, 1, //
    0, 1, 0, 0, 1, 0, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_4: &[u8] = &[
    1, 1, 1, 0, 0, 0, //
    1, 1, 1, 0, 0, 0, //
    0, 0, 0, 1, 1, 1, //
    0, 0, 0, 1, 1, 1, //
    1, 1, 1, 0, 0, 0, //
    1, 1, 1, 0, 0, 0, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_5: &[u8] = &[
    1, 1, 1, 1, 1, 1, //
    1, 0, 0, 0, 0, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 1, 0, 1, 0, //
    1, 0, 0, 1, 0, 0, //
    1, 0, 0, 0, 0, 0, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_6: &[u8] = &[
    1, 1, 1, 1, 1, 1, //
    1, 1, 1, 0, 0, 0, //
    1, 1, 0, 1, 1, 0, //
    1, 0, 1, 0, 1, 0, //
    1, 0, 1, 1, 0, 1, //
    1, 0, 0, 0, 1, 1, //
];
#[cfg(test)]
pub const EXPECTED_PATTERN_7: &[u8] = &[
    1, 0, 1, 0, 1, 0, //
    0, 0, 0, 1, 1, 1, //
    1, 0, 0, 0, 1, 1, //
    0, 1, 0, 1, 0, 1, //
    1, 1, 1, 0, 0, 0, //
    0, 1, 1, 1, 0, 0, //
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{
        canvas::{Pixel, PixelCanvas},
        source::SourceInternal,
    };
    use strum::IntoEnumIterator;

    #[test]
    fn test_apply_mask() {
        let expected_patterns = [
            EXPECTED_PATTERN_0,
            EXPECTED_PATTERN_1,
            EXPECTED_PATTERN_2,
            EXPECTED_PATTERN_3,
            EXPECTED_PATTERN_4,
            EXPECTED_PATTERN_5,
            EXPECTED_PATTERN_6,
            EXPECTED_PATTERN_7,
        ];

        for pattern in MaskPattern::iter() {
            let mut matrix = PixelCanvas::from_values(6, &[0; 6 * 6]);
            matrix.apply_mask(&pattern);
            let result = matrix.to_bytes();
            assert_eq!(
                result, expected_patterns[pattern as usize],
                "Pattern {} did not match expected result",
                pattern as u8
            );
        }

        // Test that reserved pixels are skipped
        let mut matrix = PixelCanvas::new(2);
        matrix.set_pixel(
            RowCol(0, 0),
            Pixel::new(false, true, SourceInternal::AlignmentInner),
        );
        matrix.set_pixel(
            RowCol(0, 1),
            Pixel::new(false, true, SourceInternal::AlignmentInner),
        );
        matrix.set_pixel(
            RowCol(1, 0),
            Pixel::new(false, true, SourceInternal::AlignmentInner),
        );
        matrix.set_pixel(
            RowCol(1, 1),
            Pixel::new(false, true, SourceInternal::AlignmentInner),
        );
        matrix.apply_mask(&MaskPattern::P0);

        assert_eq!(matrix.to_bytes(), vec![0, 0, 0, 0]);
    }
}
