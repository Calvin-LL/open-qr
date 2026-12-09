//! Port of `src/zxing/qrcode/detector/**`.

pub mod alignment_pattern_finder;
#[allow(clippy::module_inception)]
pub mod detector;
mod finder_edges;
pub mod finder_pattern;
pub mod finder_pattern_finder;
