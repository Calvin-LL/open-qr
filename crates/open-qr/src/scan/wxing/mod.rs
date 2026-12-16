//! The QR decoder: a patched copy of [wxing](https://github.com/wilinz/wxing)
//! 0.1.0, the Rust port of the ZXing fork used by WeChat. That fork differs
//! from upstream ZXing in several places, among them the N:1:3:1:1 finder
//! pattern ratio, a rotation over four binarizers, and finder pattern
//! validation by connected-component area. This copy adds finder geometry
//! and perspective fixes, mirrored-code handling, the sampled module matrix
//! and per-segment metadata. See the NOTICE file next to this one.

mod clock;

pub mod binarizer;
pub mod common;
pub mod error;
pub mod luminance_source;
pub mod qrcode;
pub mod result;

/// A cancellation flag that is never set, for call sites that cannot be cancelled.
pub fn never_cancel() -> &'static std::sync::atomic::AtomicBool {
    static NEVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    &NEVER
}
