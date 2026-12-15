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

pub use models::{Corners, Models};
#[cfg(feature = "metadata")]
pub use roles::module_roles;
pub use scanner::{Code, Effort, ScanOptions, Scanner, decode_beyond_whatwg, decode_bytes};
pub use sequence::ScannedSequence;
/// The decoder's own result types, which [`Code::decoded`] is made of.
pub use wxing::result as decoder;
