//! The Open QR generator and scanner behind one UniFFI facade.
//!
//! This is the layer under the hand-written APIs of packages/kotlin,
//! packages/swift and packages/python. It keeps to functions and plain
//! records with every field given, and leaves defaults, names and overloads
//! to them.

mod generate;
mod scan;

pub use generate::*;
pub use scan::*;

uniffi::setup_scaffolding!();

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum OpenQrError {
    /// An argument is out of range or malformed: a version outside 1 to 40,
    /// a pixel buffer shorter than its dimensions need, a color that is not
    /// hex.
    #[error("{0}")]
    InvalidArgument(String),
    /// The message cannot be encoded, for example because it does not fit
    /// in the largest QR code.
    #[error("{0}")]
    Generate(String),
    /// The scanner's neural networks failed to load.
    #[error("{0}")]
    ModelLoad(String),
    /// The scanner could not process the image.
    #[error("{0}")]
    Scan(String),
}

/// How much damage a code survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ErrorCorrectionLevel {
    Low,
    Medium,
    Quartile,
    High,
}

impl From<ErrorCorrectionLevel> for open_qr::generate::ErrorCorrectionLevel {
    fn from(level: ErrorCorrectionLevel) -> Self {
        match level {
            ErrorCorrectionLevel::Low => Self::Low,
            ErrorCorrectionLevel::Medium => Self::Medium,
            ErrorCorrectionLevel::Quartile => Self::Quartile,
            ErrorCorrectionLevel::High => Self::High,
        }
    }
}

impl From<open_qr::generate::ErrorCorrectionLevel> for ErrorCorrectionLevel {
    fn from(level: open_qr::generate::ErrorCorrectionLevel) -> Self {
        use open_qr::generate::ErrorCorrectionLevel;
        match level {
            ErrorCorrectionLevel::Low => Self::Low,
            ErrorCorrectionLevel::Medium => Self::Medium,
            ErrorCorrectionLevel::Quartile => Self::Quartile,
            ErrorCorrectionLevel::High => Self::High,
        }
    }
}

/// Where a code sits in a message split over several codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct StructuredAppend {
    /// Position of this code in the sequence, starting at 0.
    pub index: u8,
    /// How many codes the sequence has, 1 to 16.
    pub total: u8,
    /// Every byte of the whole message XORed together.
    pub parity: u8,
}

impl From<StructuredAppend> for open_qr::generate::StructuredAppend {
    fn from(part: StructuredAppend) -> Self {
        Self {
            index: part.index,
            total: part.total,
            parity: part.parity,
        }
    }
}

impl From<open_qr::generate::StructuredAppend> for StructuredAppend {
    fn from(part: open_qr::generate::StructuredAppend) -> Self {
        Self {
            index: part.index,
            total: part.total,
            parity: part.parity,
        }
    }
}

/// The FNC1 marker of a code whose message follows an industry data format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Fnc1 {
    /// FNC1 in first position: GS1 data.
    Gs1,
    /// FNC1 in second position: data in a format of an AIM member. The
    /// application indicator names the format: 0 to 99 for a two digit
    /// number, or 100 plus the ASCII code of a letter.
    Aim { application_indicator: u8 },
}

impl From<Fnc1> for open_qr::generate::Fnc1 {
    fn from(fnc1: Fnc1) -> Self {
        match fnc1 {
            Fnc1::Gs1 => Self::Gs1,
            Fnc1::Aim {
                application_indicator,
            } => Self::Aim(application_indicator),
        }
    }
}

impl From<open_qr::generate::Fnc1> for Fnc1 {
    fn from(fnc1: open_qr::generate::Fnc1) -> Self {
        match fnc1 {
            open_qr::generate::Fnc1::Gs1 => Self::Gs1,
            open_qr::generate::Fnc1::Aim(application_indicator) => Self::Aim {
                application_indicator,
            },
        }
    }
}

/// What a segment of a code's data holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SegmentMode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
    Hanzi,
    Eci,
    Fnc1,
    StructuredAppend,
}

impl From<open_qr::generate::SegmentMode> for SegmentMode {
    fn from(mode: open_qr::generate::SegmentMode) -> Self {
        use open_qr::generate::SegmentMode;
        match mode {
            SegmentMode::Numeric => Self::Numeric,
            SegmentMode::Alphanumeric => Self::Alphanumeric,
            SegmentMode::Byte => Self::Byte,
            SegmentMode::Kanji => Self::Kanji,
            SegmentMode::Hanzi => Self::Hanzi,
            SegmentMode::Eci => Self::Eci,
            SegmentMode::Fnc1 => Self::Fnc1,
            SegmentMode::StructuredAppend => Self::StructuredAppend,
        }
    }
}

/// The modules of a code, dark or light.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BitMatrix {
    /// Number of modules along one side of the code.
    pub size: u8,
    /// One bit a module, row by row: module `i` is bit `i % 8`, counted from
    /// the lowest, of byte `i / 8`.
    pub packed_bits: Vec<u8>,
}

impl From<&open_qr::generate::BitMatrix> for BitMatrix {
    fn from(matrix: &open_qr::generate::BitMatrix) -> Self {
        Self {
            size: matrix.size(),
            packed_bits: matrix.packed_bits().to_vec(),
        }
    }
}
