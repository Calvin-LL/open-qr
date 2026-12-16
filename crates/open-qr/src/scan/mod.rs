//! QR code scanning: a neural detector finds the codes in a frame, a
//! super-resolution network sharpens the small ones, and the decoder reads
//! them through perspective, curvature, blur and low contrast.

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

pub use models::Corners;
/// The networks on their own, for the tests and benchmarks.
#[doc(hidden)]
pub use models::Models;
/// For the bindings only.
#[cfg(feature = "metadata")]
#[doc(hidden)]
pub use roles::module_roles;
pub use scanner::{Code, Effort, ErrorCorrectionLevel, ScanOptions, Scanner};
/// For the bindings only.
#[doc(hidden)]
pub use scanner::{decode_beyond_whatwg, decode_bytes};
pub use sequence::ScannedSequence;
/// The decoder's own result types, for the bindings only.
#[doc(hidden)]
pub use wxing::result as decoder;
pub use wxing::result::{Fnc1, StructuredAppend};
