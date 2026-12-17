//! What the decoder learned about a code besides its message.

use crate::{
    scan::{decode_bytes, roles::module_roles, wxing::result::DecodeResult},
    symbol::{BitMatrix, SegmentMode},
};

/// How a scanned code is built up, from [`Code::details`](crate::scan::Code::details).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanDetails {
    /// The stretches of the data bit stream, in order. Headers without text
    /// (ECI, FNC1 and Structured Append) are segments too, so together they
    /// cover every bit up to the terminator.
    pub segments: Vec<ScannedSegment>,
    /// The modules as they were sampled from the image.
    pub matrix: BitMatrix,
    /// What each module is for, row by row.
    pub roles: Vec<ModuleRole>,
}

/// One stretch of a scanned code's data bit stream, from its mode indicator
/// to its last bit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScannedSegment {
    pub mode: SegmentMode,
    /// The bytes of a data segment in `charset`, or the charset name of an
    /// ECI. Empty for FNC1 and Structured Append, whose values are on the
    /// code.
    pub bytes: Vec<u8>,
    /// The WHATWG or IANA label of the charset of `bytes`.
    pub charset: &'static str,
    /// The first bit of the segment, which starts its mode indicator.
    pub start_bit: usize,
    /// The bit after the last one of the segment.
    pub end_bit: usize,
    /// The assignment number of an ECI segment.
    pub eci: Option<u32>,
    /// The application indicator of an FNC1 in second position.
    pub application_indicator: Option<u8>,
}

impl ScannedSegment {
    /// `bytes` as text, converted like [`Code::text`](crate::scan::Code::text).
    pub fn text(&self) -> String {
        decode_bytes(&self.bytes, self.charset)
    }
}

/// What a module of a code is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleRole {
    Finder,
    Timing,
    Alignment,
    Format,
    Version,
    DarkModule,
    Terminator,
    Padding,
    ErrorCorrection,
    /// Left over after the last codeword.
    Remainder,
    /// Data of the segment with this index.
    Segment(u16),
}

impl ModuleRole {
    /// The role as the number the bindings use: 1 finder, 2 timing,
    /// 3 alignment, 4 format, 5 version, 6 dark module, 7 terminator,
    /// 8 padding, 9 error correction, 10 remainder, and 1000 plus the index
    /// of a segment.
    pub fn id(self) -> u16 {
        match self {
            Self::Finder => 1,
            Self::Timing => 2,
            Self::Alignment => 3,
            Self::Format => 4,
            Self::Version => 5,
            Self::DarkModule => 6,
            Self::Terminator => 7,
            Self::Padding => 8,
            Self::ErrorCorrection => 9,
            Self::Remainder => 10,
            Self::Segment(index) => 1000 + index,
        }
    }
}

impl ScanDetails {
    pub(super) fn new(decoded: &DecodeResult) -> Self {
        Self {
            segments: decoded
                .segments
                .iter()
                .map(|segment| {
                    let mode = match segment.mode_name {
                        "NUMERIC" => SegmentMode::Numeric,
                        "ALPHANUMERIC" => SegmentMode::Alphanumeric,
                        "BYTE" => SegmentMode::Byte,
                        "KANJI" => SegmentMode::Kanji,
                        "HANZI" => SegmentMode::Hanzi,
                        "ECI" => SegmentMode::Eci,
                        "STRUCTURED_APPEND" => SegmentMode::StructuredAppend,
                        _ => SegmentMode::Fnc1,
                    };
                    let value = |wanted| segment.value.filter(|_| mode == wanted);
                    ScannedSegment {
                        mode,
                        bytes: segment.data.clone(),
                        charset: segment.charset,
                        start_bit: segment.start,
                        end_bit: segment.end,
                        eci: value(SegmentMode::Eci).map(|eci| eci as u32),
                        application_indicator: value(SegmentMode::Fnc1)
                            .map(|indicator| indicator as u8),
                    }
                })
                .collect(),
            matrix: BitMatrix::from_packed_bits(
                (17 + 4 * decoded.qrcode_version) as u8,
                decoded.packed_bits.clone(),
            ),
            roles: module_roles(decoded),
        }
    }
}
