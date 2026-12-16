//! The data stream of one symbol: its headers and data segments.

use crate::generate::{
    bit_buffer::BitBufferLike,
    data_mode::{
        CharacterCountIndicatorBitLengthVersionRange, DataMode, MODE_INDICATOR_BIT_LENGTH,
    },
    eci::EciCharset,
    input::{Fnc1, InputData, InputSegment, Segmentation, StructuredAppend},
    segment::text::SegmentedText,
    sjis::to_sjis,
    source::SourceInternal,
};
use serde::{Deserialize, Serialize};
use std::ops::Range;
#[cfg(feature = "wasm")]
use tsify::Tsify;

mod text;
pub(crate) use text::{ByteCharset, TextEncoding};

const STRUCTURED_APPEND_MODE_INDICATOR: u8 = 0b0011;
const ECI_MODE_INDICATOR: u8 = 0b0111;
const FNC1_FIRST_POSITION_MODE_INDICATOR: u8 = 0b0101;
const FNC1_SECOND_POSITION_MODE_INDICATOR: u8 = 0b1001;

/// The largest ECI assignment number the designator can hold.
const MAX_ECI: u32 = 999_999;
/// No single segment this long fits in any symbol: the densest mode,
/// Numeric, tops out at 7089 characters in version 40.
const MAX_SEGMENT_BYTE_LEN: usize = 7089;

pub(crate) const DATA_TOO_LARGE: &str = "Data too large to fit in a QR code";

/// What a segment of the encoded data stream holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum SegmentKind {
    Numeric,
    Alphanumeric,
    Kanji,
    Byte,
    Hanzi,
    Eci,
    Fnc1,
    StructuredAppend,
}

impl From<DataMode> for SegmentKind {
    fn from(mode: DataMode) -> Self {
        match mode {
            DataMode::Numeric => SegmentKind::Numeric,
            DataMode::Alphanumeric => SegmentKind::Alphanumeric,
            DataMode::Kanji => SegmentKind::Kanji,
            DataMode::Byte => SegmentKind::Byte,
            DataMode::Hanzi => SegmentKind::Hanzi,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct HumanReadableSegment {
    /// The text of a data segment (bytes that are not UTF-8 show as U+FFFD),
    /// the assignment number of an ECI, the application indicator of an AIM
    /// FNC1, or the position of a structured append symbol.
    data: Box<str>,
    mode: SegmentKind,
    /// The number of bits required to encode the segment
    bit_size: u16,
}

impl HumanReadableSegment {
    pub fn data(&self) -> &str {
        &self.data
    }

    pub fn mode(&self) -> SegmentKind {
        self.mode
    }

    /// The number of bits the segment takes in the symbol, with its mode
    /// indicator and character count.
    pub fn bit_size(&self) -> u16 {
        self.bit_size
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Segment {
    StructuredAppend(StructuredAppend),
    Eci(u32),
    Fnc1(Fnc1),
    Data {
        mode: DataMode,
        /// where the data is in `Segments::bytes`
        bytes: Range<usize>,
        /// the value of the character count indicator
        count: u16,
    },
    /// Text in a Byte segment in the charset an ECI before it declares.
    EciBytes {
        /// where the bytes in that charset are in `Segments::bytes`
        bytes: Range<usize>,
        text: Box<str>,
    },
}

/// Every segment of one symbol, laid out for one range of versions (the
/// character count indicators change width between ranges).
#[derive(Debug)]
pub struct Segments {
    /// the data of every data segment, back to back
    bytes: Vec<u8>,
    segments: Vec<Segment>,
    version_range: CharacterCountIndicatorBitLengthVersionRange,
    /// whether alphanumeric data is escaped for FNC1
    fnc1: bool,
}

impl Segments {
    pub fn new(
        data: &InputData,
        fnc1: Option<Fnc1>,
        structured_append: Option<StructuredAppend>,
        segmentation: Segmentation,
        text_encoding: TextEncoding,
        version_range: CharacterCountIndicatorBitLengthVersionRange,
    ) -> Result<Self, String> {
        let mut builder = Builder {
            segments: Self {
                bytes: Vec::new(),
                segments: Vec::new(),
                version_range,
                fnc1: fnc1.is_some(),
            },
            // the FNC1 indicator goes after any structured append and ECI
            // headers, right before the first data segment
            pending_fnc1: fnc1,
            segmentation,
            text_encoding,
            eci_declared: false,
        };

        // the structured append header leads the symbol
        if let Some(structured_append) = structured_append {
            structured_append.validate()?;
            builder
                .segments
                .segments
                .push(Segment::StructuredAppend(structured_append));
        }

        match data {
            InputData::Text(text) => {
                if text.is_empty() {
                    return Err("Data is empty, nothing to encode".to_string());
                }
                builder.push_text(text)?;
            }
            InputData::Bytes(bytes) => {
                if bytes.is_empty() {
                    return Err("Data is empty, nothing to encode".to_string());
                }
                builder.push_data(DataMode::Byte, bytes)?;
            }
            InputData::Segments(segments) => {
                if segments.is_empty() {
                    return Err("Segments are empty, nothing to encode".to_string());
                }
                for segment in segments {
                    match segment {
                        InputSegment::Text(text) => builder.push_text(text)?,
                        InputSegment::Numeric(text) => {
                            builder.push_data(DataMode::Numeric, text.as_bytes())?
                        }
                        InputSegment::Alphanumeric(text) => {
                            builder.push_data(DataMode::Alphanumeric, text.as_bytes())?
                        }
                        InputSegment::Byte(bytes) => builder.push_data(DataMode::Byte, bytes)?,
                        InputSegment::Kanji(text) => {
                            builder.push_data(DataMode::Kanji, text.as_bytes())?
                        }
                        InputSegment::NonstandardHanzi(text) => {
                            builder.push_data(DataMode::Hanzi, text.as_bytes())?
                        }
                        InputSegment::Eci(assignment_number) => {
                            if *assignment_number > MAX_ECI {
                                return Err(format!(
                                    "ECI assignment numbers go up to {MAX_ECI}, not {assignment_number}"
                                ));
                            }
                            builder
                                .segments
                                .segments
                                .push(Segment::Eci(*assignment_number));
                        }
                    }
                }
                // still pending means no segment held any data
                if builder.pending_fnc1.is_some() || builder.segments.bytes.is_empty() {
                    return Err("Segments hold no data, nothing to encode".to_string());
                }
            }
        }

        Ok(builder.segments)
    }

    /// A lower bound on the bits `data` takes in any version, cheap enough
    /// to rule out versions before segmenting: even Numeric mode, the
    /// densest, needs 10 bits per 3 bytes, after at least 12 header bits.
    pub fn min_bit_len(data: &InputData) -> usize {
        let byte_len = match data {
            InputData::Text(text) => text.len(),
            InputData::Bytes(bytes) => bytes.len(),
            InputData::Segments(segments) => segments
                .iter()
                .map(|segment| match segment {
                    InputSegment::Text(text)
                    | InputSegment::Numeric(text)
                    | InputSegment::Alphanumeric(text)
                    | InputSegment::Kanji(text)
                    | InputSegment::NonstandardHanzi(text) => text.len(),
                    InputSegment::Byte(bytes) => bytes.len(),
                    InputSegment::Eci(_) => 0,
                })
                .sum(),
        };
        (byte_len / 3) * 10 + 12
    }

    /// The number of bits required to encode every segment
    pub fn encoded_bit_len(&self) -> usize {
        self.segments
            .iter()
            .map(|segment| self.segment_bit_len(segment) as usize)
            .sum()
    }

    fn segment_bit_len(&self, segment: &Segment) -> u16 {
        let mode_indicator = MODE_INDICATOR_BIT_LENGTH as u16;
        match segment {
            // the index, the total and the parity
            Segment::StructuredAppend(_) => mode_indicator + 4 + 4 + 8,
            Segment::Eci(assignment_number) => {
                mode_indicator + eci_designator_bit_len(*assignment_number) as u16
            }
            Segment::Fnc1(Fnc1::Gs1) => mode_indicator,
            // the application indicator
            Segment::Fnc1(Fnc1::Aim(_)) => mode_indicator + 8,
            Segment::Data { mode, count, .. } => {
                mode.header_bit_len(&self.version_range) as u16 + mode.data_bit_len(*count)
            }
            Segment::EciBytes { bytes, .. } => {
                DataMode::Byte.header_bit_len(&self.version_range) as u16
                    + DataMode::Byte.data_bit_len(bytes.len() as u16)
            }
        }
    }

    pub fn write_to_bit_buffer(&self, bit_buffer: &mut impl BitBufferLike) {
        for (index, segment) in self.segments.iter().enumerate() {
            let source = SourceInternal::Segment {
                index: index as u16,
            };
            match segment {
                Segment::StructuredAppend(structured_append) => {
                    bit_buffer.write_bits(
                        STRUCTURED_APPEND_MODE_INDICATOR,
                        MODE_INDICATOR_BIT_LENGTH,
                        source,
                    );
                    bit_buffer.write_bits(structured_append.index, 4, source);
                    bit_buffer.write_bits(structured_append.total - 1, 4, source);
                    bit_buffer.write_bits(structured_append.parity, 8, source);
                }
                Segment::Eci(assignment_number) => {
                    bit_buffer.write_bits(ECI_MODE_INDICATOR, MODE_INDICATOR_BIT_LENGTH, source);
                    // the leading bits of the designator say how long it is
                    let designator = match eci_designator_bit_len(*assignment_number) {
                        8 => *assignment_number,
                        16 => 0b10 << 14 | *assignment_number,
                        _ => 0b110 << 21 | *assignment_number,
                    };
                    bit_buffer.write_bits(
                        designator,
                        eci_designator_bit_len(*assignment_number),
                        source,
                    );
                }
                Segment::Fnc1(Fnc1::Gs1) => {
                    bit_buffer.write_bits(
                        FNC1_FIRST_POSITION_MODE_INDICATOR,
                        MODE_INDICATOR_BIT_LENGTH,
                        source,
                    );
                }
                Segment::Fnc1(Fnc1::Aim(application_indicator)) => {
                    bit_buffer.write_bits(
                        FNC1_SECOND_POSITION_MODE_INDICATOR,
                        MODE_INDICATOR_BIT_LENGTH,
                        source,
                    );
                    bit_buffer.write_bits(*application_indicator, 8, source);
                }
                Segment::Data { mode, bytes, count } => mode.write_to_bit_buffer(
                    bit_buffer,
                    &self.bytes[bytes.clone()],
                    *count,
                    self.fnc1,
                    &self.version_range,
                    source,
                ),
                Segment::EciBytes { bytes, .. } => DataMode::Byte.write_to_bit_buffer(
                    bit_buffer,
                    &self.bytes[bytes.clone()],
                    bytes.len() as u16,
                    self.fnc1,
                    &self.version_range,
                    source,
                ),
            }
        }
    }

    /// Every data byte XORed together, the way structured append defines
    /// its parity: Kanji and Hanzi characters count as their two-byte
    /// Shift JIS and GB2312 codes, everything else as the bytes given.
    pub fn parity(&self) -> u8 {
        self.segments
            .iter()
            .map(|segment| match segment {
                Segment::Data { mode, bytes, .. } => {
                    let data = &self.bytes[bytes.clone()];
                    let double_byte_code: fn(char) -> Option<u16> = match mode {
                        DataMode::Kanji => |ch| to_sjis(&ch),
                        DataMode::Hanzi => crate::generate::gb2312::to_gb2312,
                        _ => return data.iter().fold(0, |parity, byte| parity ^ byte),
                    };
                    String::from_utf8_lossy(data)
                        .chars()
                        .filter_map(double_byte_code)
                        .fold(0, |parity, code| parity ^ (code >> 8) as u8 ^ code as u8)
                }
                Segment::EciBytes { bytes, .. } => self.bytes[bytes.clone()]
                    .iter()
                    .fold(0, |parity, byte| parity ^ byte),
                _ => 0,
            })
            .fold(0, |parity, segment_parity| parity ^ segment_parity)
    }

    pub fn to_human_readable(&self) -> Vec<HumanReadableSegment> {
        self.segments
            .iter()
            .map(|segment| {
                let (mode, data) = match segment {
                    Segment::StructuredAppend(structured_append) => (
                        SegmentKind::StructuredAppend,
                        format!(
                            "{}/{}",
                            structured_append.index + 1,
                            structured_append.total
                        ),
                    ),
                    Segment::Eci(assignment_number) => {
                        (SegmentKind::Eci, assignment_number.to_string())
                    }
                    Segment::Fnc1(Fnc1::Gs1) => (SegmentKind::Fnc1, String::new()),
                    Segment::Fnc1(Fnc1::Aim(application_indicator)) => {
                        (SegmentKind::Fnc1, application_indicator.to_string())
                    }
                    Segment::Data { mode, bytes, .. } => (
                        SegmentKind::from(*mode),
                        String::from_utf8_lossy(&self.bytes[bytes.clone()]).into_owned(),
                    ),
                    Segment::EciBytes { text, .. } => (SegmentKind::Byte, text.to_string()),
                };
                HumanReadableSegment {
                    data: data.into_boxed_str(),
                    mode,
                    bit_size: self.segment_bit_len(segment),
                }
            })
            .collect()
    }
}

/// ECI designators take one, two or three codewords depending on the
/// assignment number.
fn eci_designator_bit_len(assignment_number: u32) -> u8 {
    match assignment_number {
        0..=127 => 8,
        128..=16_383 => 16,
        _ => 24,
    }
}

struct Builder {
    segments: Segments,
    pending_fnc1: Option<Fnc1>,
    segmentation: Segmentation,
    /// the modes and the Byte charset that text is split into
    text_encoding: TextEncoding,
    /// whether the ECI that declares the Byte charset is already in the
    /// symbol
    eci_declared: bool,
}

impl Builder {
    fn push_data(&mut self, mode: DataMode, data: &[u8]) -> Result<(), String> {
        if data.is_empty() {
            return Ok(());
        }
        if data.len() > MAX_SEGMENT_BYTE_LEN {
            return Err(DATA_TOO_LARGE.to_string());
        }
        let count = mode
            .character_count(data, self.segments.fnc1)
            .ok_or_else(|| format!("{mode:?} mode cannot encode some of the data given to it"))?;
        self.push_valid_data(mode, data, count as u16);
        Ok(())
    }

    /// `count` must be what `mode.character_count` returns for `data`.
    fn push_valid_data(&mut self, mode: DataMode, data: &[u8], count: u16) {
        if let Some(fnc1) = self.pending_fnc1.take() {
            self.segments.segments.push(Segment::Fnc1(fnc1));
        }
        let start = self.segments.bytes.len();
        self.segments.bytes.extend_from_slice(data);
        self.segments.segments.push(Segment::Data {
            mode,
            bytes: start..start + data.len(),
            count,
        });
    }

    /// `text` must hold only characters `charset` can encode.
    fn push_eci_bytes(&mut self, charset: &EciCharset, text: &str) {
        if let Some(fnc1) = self.pending_fnc1.take() {
            self.segments.segments.push(Segment::Fnc1(fnc1));
        }
        let start = self.segments.bytes.len();
        for ch in text.chars() {
            let (bytes, len) = charset
                .encode(ch)
                .expect("the segmenter only picks modes that can encode the text");
            self.segments.bytes.extend_from_slice(&bytes[..len]);
        }
        self.segments.segments.push(Segment::EciBytes {
            bytes: start..self.segments.bytes.len(),
            text: text.into(),
        });
    }

    fn push_text(&mut self, text: &str) -> Result<(), String> {
        if text.is_empty() {
            return Ok(());
        }
        if text.len() > MAX_SEGMENT_BYTE_LEN {
            return Err(DATA_TOO_LARGE.to_string());
        }
        let fnc1 = self.segments.fnc1;
        let eci_charset = match self.text_encoding.byte_charset {
            ByteCharset::Utf8 => None,
            ByteCharset::Eci(charset) => Some(charset),
        };
        let segmented = match (self.segmentation, self.text_encoding.byte_charset) {
            (Segmentation::Optimal, _) => SegmentedText::segment_optimally_in(
                text,
                &self.segments.version_range,
                fnc1,
                self.text_encoding,
            )
            .ok_or("The charset cannot encode some of the text")?,
            (Segmentation::Uniform, ByteCharset::Utf8) => {
                SegmentedText::segment_uniformly_in(text, fnc1, self.text_encoding)
            }
            (Segmentation::Uniform, ByteCharset::Eci(_)) => {
                return Err("An ECI charset needs optimal segmentation".to_string());
            }
        };
        // The ECI leads the text even when its first Byte segment comes
        // later: some readers apply an ECI found mid-symbol to the Kanji
        // segments before it as well, and garble them.
        let has_eci_bytes = eci_charset.is_some()
            && segmented
                .segments
                .iter()
                .any(|segment| segment.mode == DataMode::Byte);
        if let Some(charset) = eci_charset
            && has_eci_bytes
            && !self.eci_declared
        {
            self.segments
                .segments
                .push(Segment::Eci(charset.assignment));
            self.eci_declared = true;
        }
        for segment in &segmented.segments {
            let byte_range = segmented.byte_range(segment);
            if let Some(charset) = eci_charset
                && segment.mode == DataMode::Byte
            {
                self.push_eci_bytes(charset, &text[byte_range]);
                continue;
            }
            let data = &text.as_bytes()[byte_range];
            let count = match segment.mode {
                // the only modes where the count is not the number of chars
                DataMode::Byte => data.len(),
                DataMode::Alphanumeric if fnc1 => segment
                    .mode
                    .character_count(data, fnc1)
                    .expect("the segmenter only picks modes that can encode the text"),
                _ => segment.len as usize,
            };
            self.push_valid_data(segment.mode, data, count as u16);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::bit_buffer::FixedSizeBitBuffer;

    /// The bits the segments are written as, with a space between fields.
    fn bits(
        data: InputData,
        fnc1: Option<Fnc1>,
        structured_append: Option<StructuredAppend>,
    ) -> String {
        let segments = Segments::new(
            &data,
            fnc1,
            structured_append,
            Segmentation::Optimal,
            TextEncoding::STANDARD,
            CharacterCountIndicatorBitLengthVersionRange::V1To9,
        )
        .unwrap();
        let bit_len = segments.encoded_bit_len() as u16;
        let mut bit_buffer = FixedSizeBitBuffer::new_with_size(bit_len);
        segments.write_to_bit_buffer(&mut bit_buffer);
        assert_eq!(bit_buffer.bit_len(), bit_len);
        (0..bit_len)
            .map(|index| if bit_buffer.bit(index) { '1' } else { '0' })
            .collect()
    }

    fn fields(fields: &[&str]) -> String {
        fields.concat()
    }

    #[test]
    fn structured_append_header_leads_the_symbol() {
        assert_eq!(
            bits(
                InputData::Bytes(b"A".to_vec()),
                None,
                Some(StructuredAppend {
                    index: 2,
                    total: 16,
                    parity: 0xa5,
                }),
            ),
            // mode, index, total minus one, parity, then the byte segment
            fields(&[
                "0011", "0010", "1111", "10100101", "0100", "00000001", "01000001"
            ])
        );
    }

    #[test]
    fn eci_designators_grow_with_the_assignment_number() {
        let eci_bits = |assignment_number| {
            let bits = bits(
                InputData::Segments(vec![
                    InputSegment::Eci(assignment_number),
                    InputSegment::Byte(vec![0xff]),
                ]),
                None,
                None,
            );
            bits.strip_suffix(&fields(&["0100", "00000001", "11111111"]))
                .unwrap()
                .to_owned()
        };
        assert_eq!(eci_bits(26), fields(&["0111", "0", "0011010"]));
        assert_eq!(eci_bits(127), fields(&["0111", "0", "1111111"]));
        assert_eq!(eci_bits(128), fields(&["0111", "10", "00000010000000"]));
        assert_eq!(eci_bits(899), fields(&["0111", "10", "00001110000011"]));
        assert_eq!(eci_bits(16_383), fields(&["0111", "10", "11111111111111"]));
        assert_eq!(
            eci_bits(16_384),
            fields(&["0111", "110", "000000100000000000000"])
        );
        assert_eq!(
            eci_bits(999_999),
            fields(&["0111", "110", "011110100001000111111"])
        );
    }

    #[test]
    fn fnc1_follows_the_headers_and_escapes_alphanumeric_data() {
        // A, a percent sign and a field separator take four alphanumeric
        // characters: A % % %
        let alphanumeric = fields(&["0010", "000000100", "00111101000", "11011010100"]);
        assert_eq!(
            bits(InputData::text("A%\u{1d}"), Some(Fnc1::Gs1), None),
            fields(&["0101", &alphanumeric])
        );
        assert_eq!(
            bits(
                InputData::Segments(vec![
                    InputSegment::Eci(26),
                    InputSegment::Alphanumeric("A%\u{1d}".into()),
                ]),
                Some(Fnc1::Aim(165)),
                Some(StructuredAppend {
                    index: 0,
                    total: 2,
                    parity: 0,
                }),
            ),
            fields(&[
                "0011",
                "0000",
                "0001",
                "00000000",
                "0111",
                "00011010",
                "1001",
                "10100101",
                &alphanumeric,
            ])
        );
        // without FNC1 a percent sign is one character and the separator
        // only fits in byte mode
        assert_eq!(
            bits(InputData::text("A%"), None, None),
            fields(&["0010", "000000010", "00111101000"])
        );
    }

    #[test]
    fn hanzi_has_a_subset_indicator_and_13_bit_characters() {
        assert_eq!(
            bits(
                InputData::Segments(vec![InputSegment::NonstandardHanzi("啊中".into())]),
                None,
                None
            ),
            // 0xB0A1 is the first cell of the second range (row 0x0A), and
            // 0xD6D0 is row 0x30, cell 0x2F
            fields(&["1101", "0001", "00000010", "0001111000000", "1001000101111"])
        );
    }

    #[test]
    fn parity_covers_data_as_bytes_and_double_byte_codes() {
        let parity = |segments| {
            Segments::new(
                &InputData::Segments(segments),
                None,
                None,
                Segmentation::Optimal,
                TextEncoding::STANDARD,
                CharacterCountIndicatorBitLengthVersionRange::V1To9,
            )
            .unwrap()
            .parity()
        };
        assert_eq!(
            parity(vec![
                InputSegment::Eci(26),
                InputSegment::Text("12Ab".into())
            ]),
            b'1' ^ b'2' ^ b'A' ^ b'b'
        );
        // Shift JIS 0x935F and GB2312 0xD6D0
        assert_eq!(parity(vec![InputSegment::Kanji("点".into())]), 0x93 ^ 0x5f);
        assert_eq!(
            parity(vec![InputSegment::NonstandardHanzi("中".into())]),
            0xd6 ^ 0xd0
        );
    }
}
