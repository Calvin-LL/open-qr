use crate::generate::utils::RowCol;
use crate::generate::utils::count_bits::{count_bits, count_bits_u16};
use crate::generate::{error_correction::ErrorCorrectionLevel, mask::MaskPattern};

const G15: u16 = (1 << 10) | (1 << 8) | (1 << 5) | (1 << 4) | (1 << 2) | (1 << 1) | (1 << 0);
const G15_BCH: u8 = count_bits_u16(G15);
const FORMAT_INFO_MASK: u16 = 0b101010000010010;

/// Returns format information with relative error correction bits
///
/// The format information is a 15-bit sequence containing 5 data bits,
/// with 10 error correction bits calculated using the (15, 5) BCH code.
pub fn format_info_encoded_bits(
    error_correction_level: &ErrorCorrectionLevel,
    mask_pattern: &MaskPattern,
) -> u16 {
    let data = ((error_correction_level.indicator() as u16) << 3) | (*mask_pattern as u16);
    let mut d = data << 10;

    while count_bits(d) >= G15_BCH {
        let shift = count_bits(d) - G15_BCH;
        d ^= G15 << shift;
    }

    // xor final data with mask pattern in order to ensure that
    // no combination of Error Correction Level and data mask pattern
    // will result in an all-zero data string
    ((data << 10) | d) ^ FORMAT_INFO_MASK
}

/// The coordinates of one bit of the format info, in both of its copies:
/// the vertical one along column 8 and the horizontal one along row 8.
pub fn format_info_coordinates(size: u8, bit_index: u8) -> (RowCol<u8>, RowCol<u8>) {
    let vertical = if bit_index < 6 {
        RowCol(bit_index, 8)
    } else if bit_index < 8 {
        RowCol(bit_index + 1, 8)
    } else {
        RowCol(size - 15 + bit_index, 8)
    };
    let horizontal = if bit_index < 8 {
        RowCol(8, size - bit_index - 1)
    } else if bit_index < 9 {
        RowCol(8, 15 - bit_index)
    } else {
        RowCol(8, 15 - bit_index - 1)
    };
    (vertical, horizontal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use strum::IntoEnumIterator;

    const EXPECTED_FORMAT_BITS: &[[u16; 8]] = &[
        [
            0x77c4, 0x72f3, 0x7daa, 0x789d, 0x662f, 0x6318, 0x6c41, 0x6976,
        ],
        [
            0x5412, 0x5125, 0x5e7c, 0x5b4b, 0x45f9, 0x40ce, 0x4f97, 0x4aa0,
        ],
        [
            0x355f, 0x3068, 0x3f31, 0x3a06, 0x24b4, 0x2183, 0x2eda, 0x2bed,
        ],
        [
            0x1689, 0x13be, 0x1ce7, 0x19d0, 0x0762, 0x0255, 0x0d0c, 0x083b,
        ],
    ];

    #[test]
    fn test_format_info_encoded_bits() {
        for (l, level) in ErrorCorrectionLevel::iter().enumerate() {
            for pattern in MaskPattern::iter() {
                let pattern_num = pattern as usize;
                let result = format_info_encoded_bits(&level, &pattern);
                let expected = EXPECTED_FORMAT_BITS[l][pattern_num];
                assert_eq!(
                    result, expected,
                    "Should return correct bits for EC level {:?} and mask pattern {}",
                    level, pattern_num
                );
            }
        }
    }
}
