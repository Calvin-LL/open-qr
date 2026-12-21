//! QR code generation: the smallest symbol for the data, drawn as a styled
//! SVG or PNG.

mod bit_buffer;
mod builder;
mod canvas;
mod center_image;
mod data_mode;
mod eci;
mod error;
mod error_correction;
mod format_info;
mod gb2312;
mod image_data;
mod input;
mod mask;
mod qr_code;
#[cfg(feature = "raster")]
mod raster;
mod segment;
mod sequence;
mod sjis;
mod source;
mod style;
mod url;
mod utils;
mod version;

pub use crate::symbol::{BitMatrix, ErrorCorrectionLevel, Fnc1, SegmentMode, StructuredAppend};
pub use builder::QrCodeBuilder;
pub use canvas::color::Color;
pub use canvas::{ColoringStyle, CornerRadius};
pub use center_image::CenterImage;
pub use error::GenerateError;
pub use input::{EncodingOptions, InputSegment, KanjiMode, QrData, Segmentation, SvgOptions};
pub use mask::MaskPattern;
pub use qr_code::{Fillet, FilletCorner, ImageRect, QrCode, Rects, Square};
/// For the bindings only.
#[cfg(feature = "raster")]
#[doc(hidden)]
pub use raster::{svg_alpha, svg_to_png};
pub use segment::EncodedSegment;
pub use sequence::QrCodeSequence;
pub use style::{
    ModuleNeighborStyle, RotatingShapeStyle, RotatingShapeStyleOverrides, ShapeStyle,
    ShapeStyleOverrides, Style, StyleBase, StyleOverrides,
};
pub use version::Version;
