use std::fmt;

/// Why an image could not be scanned. An image without codes is not an error:
/// it scans to an empty list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScanError {
    /// The pixels do not match the dimensions given for them.
    InvalidImage(String),
    /// A neural network failed to load or run.
    Model(String),
}

impl fmt::Display for ScanError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidImage(message) | Self::Model(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for ScanError {}
