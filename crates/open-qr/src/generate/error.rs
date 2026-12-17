use std::fmt;

/// Why a code could not be generated.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GenerateError {
    /// The message does not fit, even in the largest codes.
    DataTooLarge {
        /// How many codes it was to be split over, 1 for a single code.
        codes: u8,
    },
    /// The message is empty, or holds something its segments cannot encode.
    InvalidData(String),
    /// An option is out of range or malformed.
    InvalidOption(String),
    /// The center image cannot be drawn.
    InvalidImage(String),
}

impl fmt::Display for GenerateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataTooLarge { codes: 1 } => {
                formatter.write_str("Data too large to fit in a QR code")
            }
            Self::DataTooLarge { codes } => {
                write!(formatter, "Data too large to fit in {codes} QR codes")
            }
            Self::InvalidData(message)
            | Self::InvalidOption(message)
            | Self::InvalidImage(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for GenerateError {}
