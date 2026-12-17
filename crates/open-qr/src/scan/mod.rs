//! QR code scanning: a neural detector finds the codes in a frame, a
//! super-resolution network sharpens the small ones, and the decoder reads
//! them through perspective, curvature, blur and low contrast.

#[cfg(feature = "metadata")]
mod details;
mod error;
mod image;
mod models;
mod nn;
mod onnx;
mod resize;
#[cfg(feature = "metadata")]
mod roles;
mod scanner;
mod sequence;
// The port keeps parts of the original that this scanner does not call.
#[allow(dead_code)]
mod wxing;

#[cfg(feature = "metadata")]
pub use crate::symbol::{BitMatrix, SegmentMode};
pub use crate::symbol::{ErrorCorrectionLevel, Fnc1, StructuredAppend};
#[cfg(feature = "metadata")]
pub use details::{ModuleRole, ScanDetails, ScannedSegment};
pub use error::ScanError;
pub use image::{GrayImage, Image, RgbaImage};
/// The networks on their own, for the tests and benchmarks.
#[doc(hidden)]
pub use models::Models;
pub use scanner::{Code, Corners, Effort, Point, ScanOptions, Scanner};
/// For the bindings only.
#[doc(hidden)]
pub use scanner::{decode_beyond_whatwg, decode_bytes};
pub use sequence::ScannedSequence;
/// For the bindings only.
#[doc(hidden)]
pub use wxing::result::TextChunk;
