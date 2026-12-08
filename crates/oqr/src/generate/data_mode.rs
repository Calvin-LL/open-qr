use crate::generate::{
    bit_buffer::BitBufferLike, gb2312::to_gb2312, sjis::to_sjis, source::SourceInternal,
    version::Version,
};
use strum_macros::EnumIter;
use strum_macros::VariantArray;

#[derive(Clone, Copy, PartialOrd, Ord, PartialEq, Eq, Hash, EnumIter, VariantArray, Debug)]
pub enum CharacterCountIndicatorBitLengthVersionRange {
    V1To9,
    V10To26,
    V27To40,
}

impl CharacterCountIndicatorBitLengthVersionRange {
    pub fn from(version: &Version) -> Self {
        match *version as u8 {
            1..=9 => CharacterCountIndicatorBitLengthVersionRange::V1To9,
            10..=26 => CharacterCountIndicatorBitLengthVersionRange::V10To26,
            27..=40 => CharacterCountIndicatorBitLengthVersionRange::V27To40,
            _ => unreachable!(),
        }
    }

    pub fn versions(&self) -> &'static [Version] {
        const V1_TO_9: &[Version] = &[
            Version::V1,
            Version::V2,
            Version::V3,
            Version::V4,
            Version::V5,
            Version::V6,
            Version::V7,
            Version::V8,
            Version::V9,
        ];
        const V10_TO_26: &[Version] = &[
            Version::V10,
            Version::V11,
            Version::V12,
            Version::V13,
            Version::V14,
            Version::V15,
            Version::V16,
            Version::V17,
            Version::V18,
            Version::V19,
            Version::V20,
            Version::V21,
            Version::V22,
            Version::V23,
            Version::V24,
            Version::V25,
            Version::V26,
        ];
        const V27_TO_40: &[Version] = &[
            Version::V27,
            Version::V28,
            Version::V29,
            Version::V30,
            Version::V31,
            Version::V32,
            Version::V33,
            Version::V34,
            Version::V35,
            Version::V36,
            Version::V37,
            Version::V38,
            Version::V39,
            Version::V40,
        ];
        match self {
            CharacterCountIndicatorBitLengthVersionRange::V1To9 => V1_TO_9,
            CharacterCountIndicatorBitLengthVersionRange::V10To26 => V10_TO_26,
            CharacterCountIndicatorBitLengthVersionRange::V27To40 => V27_TO_40,
        }
    }
}

pub struct CharacterCountIndicatorBitLength {
    v1_to_9: u8,
    v10_to_26: u8,
    v27_to_40: u8,
}

impl CharacterCountIndicatorBitLength {
    pub fn get(&self, version_range: &CharacterCountIndicatorBitLengthVersionRange) -> u8 {
        match version_range {
            CharacterCountIndicatorBitLengthVersionRange::V1To9 => self.v1_to_9,
            CharacterCountIndicatorBitLengthVersionRange::V10To26 => self.v10_to_26,
            CharacterCountIndicatorBitLengthVersionRange::V27To40 => self.v27_to_40,
        }
    }
}

pub const MODE_INDICATOR_BIT_LENGTH: u8 = 4;
/// Hanzi mode puts a subset indicator between its mode indicator and its
/// character count.
const HANZI_SUBSET_BIT_LENGTH: u8 = 4;
/// The GB2312 subset, the only one GB/T 18284 defines.
const HANZI_SUBSET_GB2312: u8 = 0b0001;
/// In FNC1 symbols this byte separates variable-length fields. Alphanumeric
/// mode spells it `%`, and spells a real percent sign `%%`.
pub const FNC1_SEPARATOR: u8 = 0x1d;

#[derive(Clone, Copy, PartialEq, Eq, Hash, EnumIter, VariantArray, Debug)]
pub enum DataMode {
    /// Numeric mode encodes data from the decimal digit set (0 - 9)
    /// (byte values 30HEX to 39HEX).
    /// Normally, 3 data characters are represented by 10 bits.
    Numeric,
    /// Alphanumeric mode encodes data from a set of 45 characters,
    /// i.e. 10 numeric digits (0 - 9),
    ///      26 alphabetic characters (A - Z),
    ///   and 9 symbols (SP, $, %, *, +, -, ., /, :).
    /// Normally, two input characters are represented by 11 bits.
    Alphanumeric,
    /// The Kanji mode efficiently encodes Kanji characters in accordance with
    /// the Shift JIS system based on JIS X 0208.
    /// The Shift JIS values are shifted from the JIS X 0208 values.
    /// JIS X 0208 gives details of the shift coded representation.
    /// Each two-byte character value is compacted to a 13-bit binary codeword.
    Kanji,
    /// In byte mode, data is encoded at 8 bits per character.
    Byte,
    /// Hanzi mode (GB/T 18284) compacts each two-byte GB2312 character to a
    /// 13-bit binary codeword. It is not part of ISO/IEC 18004, so it is
    /// only used when asked for.
    Hanzi,
}

const ALPHANUMERIC_INVALID: u8 = u8::MAX;

const fn build_alphanumeric_lut() -> [u8; 128] {
    let chars = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
    let mut lut = [ALPHANUMERIC_INVALID; 128];
    let mut i = 0;
    while i < chars.len() {
        lut[chars[i] as usize] = i as u8;
        i += 1;
    }
    lut
}

static ALPHANUMERIC_LUT: [u8; 128] = build_alphanumeric_lut();
const ALPHANUMERIC_PERCENT: u16 = ALPHANUMERIC_LUT[b'%' as usize] as u16;

#[inline]
fn alphanumeric_value(byte: u8) -> Option<u16> {
    match ALPHANUMERIC_LUT.get(byte as usize) {
        Some(&value) if value != ALPHANUMERIC_INVALID => Some(value as u16),
        _ => None,
    }
}

/// The 13-bit Kanji mode codeword of a character, if Shift JIS has it in
/// the ranges the mode covers.
fn kanji_value(ch: char) -> Option<u16> {
    let value = to_sjis(&ch)?;
    let value = match value {
        0x8140..=0x9ffc => value - 0x8140,
        0xe040..=0xebbf => value - 0xc140,
        _ => return None,
    };
    // Multiply most significant byte of result by 0xC0
    // and add least significant byte to product
    Some((value >> 8) * 0xc0 + (value & 0xff))
}

/// The 13-bit Hanzi mode codeword of a character, if GB2312 has it.
fn hanzi_value(ch: char) -> Option<u16> {
    let value = to_gb2312(ch)?;
    let value = match value >> 8 {
        0xa1..=0xaa => value - 0xa1a1,
        0xb0..=0xfa => value - 0xa6a1,
        _ => return None,
    };
    Some((value >> 8) * 0x60 + (value & 0xff))
}

/// Pairs alphanumeric values into 11-bit groups as they arrive.
struct AlphanumericWriter<'a, B: BitBufferLike> {
    bit_buffer: &'a mut B,
    source: SourceInternal,
    pending: Option<u16>,
}

impl<B: BitBufferLike> AlphanumericWriter<'_, B> {
    fn push(&mut self, value: u16) {
        match self.pending.take() {
            // The character value of the first character is multiplied by 45
            // and the character value of the second is added to the product
            Some(first) => self
                .bit_buffer
                .write_bits(first * 45 + value, 11, self.source),
            None => self.pending = Some(value),
        }
    }

    /// A final unpaired character is encoded as a 6-bit binary number.
    fn finish(self) {
        if let Some(last) = self.pending {
            self.bit_buffer.write_bits(last, 6, self.source);
        }
    }
}

impl DataMode {
    /// The modes text is segmented into on its own, in order of preference.
    /// Bit positions in `possible_modes_mask` follow this order.
    pub const AUTOMATIC: [DataMode; 4] = [
        DataMode::Numeric,
        DataMode::Alphanumeric,
        DataMode::Kanji,
        DataMode::Byte,
    ];

    /// bitmask of the automatic modes that can encode the given character.
    /// In FNC1 symbols alphanumeric mode can also hold the field separator.
    pub fn possible_modes_mask(c: char, fnc1: bool) -> u8 {
        // byte mode can encode anything
        let mut mask = 1 << 3;
        if c.is_ascii_digit() {
            mask |= 1 << 0;
        }
        if matches!(
            c,
            '0'..='9' | 'A'..='Z' | ' ' | '$' | '%' | '*' | '+' | '-' | '.' | '/' | ':'
        ) || (fnc1 && c == FNC1_SEPARATOR as char)
        {
            mask |= 1 << 1;
        }
        if kanji_value(c).is_some() {
            mask |= 1 << 2;
        }
        mask
    }

    /// How many data bits `count` characters take, where `count` is what the
    /// character count indicator holds: digits, alphanumeric characters,
    /// bytes, or double-byte characters.
    pub fn data_bit_len(&self, count: u16) -> u16 {
        match self {
            DataMode::Numeric => {
                10 * (count / 3)
                    + if (count % 3) != 0 {
                        (count % 3) * 3 + 1
                    } else {
                        0
                    }
            }
            DataMode::Alphanumeric => 11 * (count / 2) + 6 * (count % 2),
            DataMode::Byte => 8 * count,
            DataMode::Kanji | DataMode::Hanzi => 13 * count,
        }
    }

    pub fn mode_indicator(&self) -> u8 {
        match self {
            DataMode::Numeric => 0b0001,
            DataMode::Alphanumeric => 0b0010,
            DataMode::Byte => 0b0100,
            DataMode::Kanji => 0b1000,
            DataMode::Hanzi => 0b1101,
        }
    }

    pub fn cc_bit_len(&self) -> CharacterCountIndicatorBitLength {
        match self {
            DataMode::Numeric => CharacterCountIndicatorBitLength {
                v1_to_9: 10,
                v10_to_26: 12,
                v27_to_40: 14,
            },
            DataMode::Alphanumeric => CharacterCountIndicatorBitLength {
                v1_to_9: 9,
                v10_to_26: 11,
                v27_to_40: 13,
            },
            DataMode::Kanji | DataMode::Hanzi => CharacterCountIndicatorBitLength {
                v1_to_9: 8,
                v10_to_26: 10,
                v27_to_40: 12,
            },
            DataMode::Byte => CharacterCountIndicatorBitLength {
                v1_to_9: 8,
                v10_to_26: 16,
                v27_to_40: 16,
            },
        }
    }

    /// The bits a segment spends before its data: the mode indicator, the
    /// Hanzi subset indicator, and the character count indicator.
    pub fn header_bit_len(
        &self,
        version_range: &CharacterCountIndicatorBitLengthVersionRange,
    ) -> u8 {
        let subset_bit_len = match self {
            DataMode::Hanzi => HANZI_SUBSET_BIT_LENGTH,
            _ => 0,
        };
        MODE_INDICATOR_BIT_LENGTH + subset_bit_len + self.cc_bit_len().get(version_range)
    }

    /// The value of the character count indicator for `data`, or `None` when
    /// the mode cannot encode it. Kanji and Hanzi data is UTF-8 text.
    pub fn character_count(&self, data: &[u8], fnc1: bool) -> Option<usize> {
        match self {
            DataMode::Numeric => data.iter().all(u8::is_ascii_digit).then_some(data.len()),
            DataMode::Alphanumeric => data.iter().try_fold(0, |count, &byte| {
                if fnc1 && byte == FNC1_SEPARATOR {
                    Some(count + 1)
                } else if fnc1 && byte == b'%' {
                    Some(count + 2)
                } else {
                    alphanumeric_value(byte).map(|_| count + 1)
                }
            }),
            DataMode::Byte => Some(data.len()),
            DataMode::Kanji => Self::double_byte_character_count(data, kanji_value),
            DataMode::Hanzi => Self::double_byte_character_count(data, hanzi_value),
        }
    }

    fn double_byte_character_count(data: &[u8], value: fn(char) -> Option<u16>) -> Option<usize> {
        std::str::from_utf8(data)
            .ok()?
            .chars()
            .try_fold(0, |count, ch| value(ch).map(|_| count + 1))
    }

    /// Writes the mode indicator, the character count indicator and the
    /// data. `count` and `data` must come from a successful
    /// `character_count` call with the same `fnc1`.
    pub fn write_to_bit_buffer(
        &self,
        bit_buffer: &mut impl BitBufferLike,
        data: &[u8],
        count: u16,
        fnc1: bool,
        version_range: &CharacterCountIndicatorBitLengthVersionRange,
        source: SourceInternal,
    ) {
        bit_buffer.write_bits(self.mode_indicator(), MODE_INDICATOR_BIT_LENGTH, source);
        if *self == DataMode::Hanzi {
            bit_buffer.write_bits(HANZI_SUBSET_GB2312, HANZI_SUBSET_BIT_LENGTH, source);
        }
        bit_buffer.write_bits(count, self.cc_bit_len().get(version_range), source);
        self.write_data_to_bit_buffer(bit_buffer, data, fnc1, source);
    }

    pub fn write_data_to_bit_buffer(
        &self,
        bit_buffer: &mut impl BitBufferLike,
        data: &[u8],
        fnc1: bool,
        source: SourceInternal,
    ) {
        const INVALID: &str = "data was not validated for its mode";
        match self {
            DataMode::Numeric => {
                // The input data string is divided into groups of three digits,
                // and each group is converted to its 10-bit binary equivalent.
                // If the number of input digits is not an exact multiple of three,
                // the final one or two digits are converted to 4 or 7 bits respectively.
                for chunk in data.chunks(3) {
                    let value = chunk.iter().fold(0u16, |value, byte| {
                        assert!(byte.is_ascii_digit(), "{INVALID}");
                        value * 10 + (byte - b'0') as u16
                    });
                    bit_buffer.write_bits(value, chunk.len() as u8 * 3 + 1, source);
                }
            }
            DataMode::Alphanumeric => {
                // Input data characters are divided into groups of two characters
                // and encoded as 11-bit binary codes.
                let mut writer = AlphanumericWriter {
                    bit_buffer,
                    source,
                    pending: None,
                };
                for &byte in data {
                    if fnc1 && byte == FNC1_SEPARATOR {
                        writer.push(ALPHANUMERIC_PERCENT);
                    } else if fnc1 && byte == b'%' {
                        writer.push(ALPHANUMERIC_PERCENT);
                        writer.push(ALPHANUMERIC_PERCENT);
                    } else {
                        writer.push(alphanumeric_value(byte).expect(INVALID));
                    }
                }
                writer.finish();
            }
            DataMode::Kanji | DataMode::Hanzi => {
                let value = match self {
                    DataMode::Kanji => kanji_value,
                    _ => hanzi_value,
                };
                // Each character is compacted to a 13-bit binary codeword
                for ch in std::str::from_utf8(data).expect(INVALID).chars() {
                    bit_buffer.write_bits(value(ch).expect(INVALID), 13, source);
                }
            }
            DataMode::Byte => {
                // In byte mode, data is encoded at 8 bits per character.
                for &byte in data {
                    bit_buffer.write_bits(byte, 8, source);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::generate::bit_buffer::{BitBuffer, FixedSizeBitBuffer};

    use super::*;

    #[test]
    fn test_numeric() {
        struct TestData {
            data: &'static str,
            expected_len: usize,
            expected_bit_len: u16,
            expected_bytes: &'static [u8],
        }

        let test_data = vec![
            TestData {
                data: "8",
                expected_len: 1,
                expected_bit_len: 4,
                expected_bytes: &[128],
            },
            TestData {
                data: "16",
                expected_len: 2,
                expected_bit_len: 7,
                expected_bytes: &[32],
            },
            TestData {
                data: "128",
                expected_len: 3,
                expected_bit_len: 10,
                expected_bytes: &[32, 0],
            },
            TestData {
                data: "12345",
                expected_len: 5,
                expected_bit_len: 17,
                expected_bytes: &[30, 214, 128],
            },
        ];

        let data_type = DataMode::Numeric;

        for TestData {
            data,
            expected_len,
            expected_bit_len,
            expected_bytes,
        } in test_data
        {
            // Check character count (length of string)
            assert_eq!(data.chars().count(), expected_len);

            // Check bit length
            assert_eq!(
                data_type.data_bit_len(data.chars().count() as u16),
                expected_bit_len
            );

            // Write to bit buffer and verify bytes
            let mut bit_buffer = FixedSizeBitBuffer::new_with_size(expected_bit_len);
            data_type.write_data_to_bit_buffer(
                &mut bit_buffer,
                data.as_bytes(),
                false,
                SourceInternal::Segment { index: 0 },
            );

            assert_eq!(
                bit_buffer.buffer(),
                expected_bytes,
                "Failed for data: {}",
                data
            );
        }
    }

    #[test]
    fn test_alphanumeric() {
        struct TestData {
            data: &'static str,
            expected_len: usize,
            expected_bit_len: u16,
            expected_bytes: &'static [u8],
        }

        let test_data = vec![
            TestData {
                data: "A",
                expected_len: 1,
                expected_bit_len: 6,
                expected_bytes: &[0b00101000],
            },
            TestData {
                data: "AB",
                expected_len: 2,
                expected_bit_len: 11,
                expected_bytes: &[0b00111001, 0b10100000],
            },
            TestData {
                data: "ABC12",
                expected_len: 5,
                expected_bit_len: 28,
                expected_bytes: &[0b00111001, 0b10101000, 0b01110100, 0b00100000],
            },
        ];

        let data_type = DataMode::Alphanumeric;

        for TestData {
            data,
            expected_len,
            expected_bit_len,
            expected_bytes,
        } in test_data
        {
            // Check character count (length of string)
            assert_eq!(data.chars().count(), expected_len);

            // Check bit length
            assert_eq!(
                data_type.data_bit_len(data.chars().count() as u16),
                expected_bit_len
            );

            // Write to bit buffer and verify bytes
            let mut bit_buffer = FixedSizeBitBuffer::new_with_size(expected_bit_len);
            data_type.write_data_to_bit_buffer(
                &mut bit_buffer,
                data.as_bytes(),
                false,
                SourceInternal::Segment { index: 0 },
            );

            assert_eq!(
                bit_buffer.buffer(),
                expected_bytes,
                "Failed for data: {}",
                data
            );
        }
    }

    #[test]
    fn test_kanji() {
        let data = "漢字漾癶";
        let expected_len = 4;
        let expected_bit_len = 52; // length * 13
        let expected_bytes = &[57, 250, 134, 174, 129, 134, 0];

        let data_type = DataMode::Kanji;

        // Check character count (length of string)
        assert_eq!(data.chars().count(), expected_len);

        // Check bit length
        assert_eq!(
            data_type.data_bit_len(data.chars().count() as u16),
            expected_bit_len
        );

        // Write to bit buffer and verify bytes
        let mut bit_buffer = FixedSizeBitBuffer::new_with_size(expected_bit_len);
        data_type.write_data_to_bit_buffer(
            &mut bit_buffer,
            data.as_bytes(),
            false,
            SourceInternal::Segment { index: 0 },
        );

        assert_eq!(bit_buffer.buffer(), expected_bytes, "Failed for kanji data");
    }

    #[test]
    #[should_panic(expected = "data was not validated for its mode")]
    fn test_kanji_invalid_characters() {
        let data_type = DataMode::Kanji;
        let mut bit_buffer = BitBuffer::new();
        data_type.write_data_to_bit_buffer(
            &mut bit_buffer,
            b"abc",
            false,
            SourceInternal::Segment { index: 0 },
        );
    }

    #[test]
    fn test_byte() {
        // Test with ASCII string "1234"
        let text = "1234";
        let expected_byte_len = 4;
        let expected_bit_len = 32; // 4 bytes * 8 bits
        let expected_bytes = &[49, 50, 51, 52]; // ASCII codes for '1', '2', '3', '4'

        let data_type = DataMode::Byte;

        // Check mode indicator
        assert_eq!(data_type.mode_indicator(), 0b0100);

        // Check byte count (not character count for Byte mode)
        assert_eq!(text.len(), expected_byte_len);

        // Check bit length
        assert_eq!(data_type.data_bit_len(text.len() as u16), expected_bit_len);

        // Write to bit buffer and verify bytes
        let mut bit_buffer = FixedSizeBitBuffer::new_with_size(expected_bit_len);
        data_type.write_data_to_bit_buffer(
            &mut bit_buffer,
            text.as_bytes(),
            false,
            SourceInternal::Segment { index: 0 },
        );

        assert_eq!(
            bit_buffer.buffer(),
            expected_bytes,
            "Failed for byte data: {}",
            text
        );
    }
}
