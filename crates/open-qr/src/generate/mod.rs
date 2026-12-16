//! QR code generation: the smallest symbol for the data, drawn as a styled
//! SVG or PNG.

mod bit_buffer;
mod bit_matrix;
mod canvas;
mod data_mode;
mod eci;
mod error_correction;
mod format_info;
mod gb2312;
mod image_data;
mod input;
mod mask;
mod qr_code;
mod segment;
mod sequence;
mod sjis;
mod source;
mod url;
mod utils;
mod version;

pub use bit_matrix::BitMatrix;
pub use canvas::color::Color;
pub use canvas::{ColoringStyle, CornerRadius};
pub use error_correction::ErrorCorrectionLevel;
pub use image_data::ImageData;
pub use input::{
    EncodingOptions, Fnc1, GenerateQrCodeInput, InputData, InputSegment, KanjiMode, Segmentation,
    StructuredAppend, Style, StyleBase, StyleInput, SvgOptions,
};
pub use mask::MaskPattern;
/// For the JavaScript binding only.
#[doc(hidden)]
pub use qr_code::svg_to_png;
pub use qr_code::{
    ImageConfig, ModuleRectNeighborStyle, QrCode, ResultFillet, ResultFilletCorner, ResultImage,
    ResultRects, ResultSquare, ShapeStylingInput, ShapeStylingInputWithRotation,
    ShapeStylingOverrides, ShapeStylingWithRotationOverrides,
};
pub use segment::{HumanReadableSegment, SegmentKind};
pub use sequence::QrCodeSequence;
/// The step of `QrCodeSequence::new` that splits the message, for the tests.
#[doc(hidden)]
pub use sequence::structured_append_inputs;
pub use version::Version;
