//! QR code generation: the smallest symbol for the data, drawn as a styled
//! SVG or PNG.

mod bit_buffer;
pub mod canvas;
mod data_mode;
pub mod error_correction;
mod format_info;
mod gb2312;
mod image_data;
pub mod input;
mod mask;
pub mod presets;
pub mod qr_code;
mod segment;
mod sequence;
mod sjis;
mod source;
mod url;
mod utils;
pub mod version;

pub use canvas::color::Color;
pub use error_correction::ErrorCorrectionLevel;
pub use image_data::ImageData;
pub use input::{
    EncodingOptions, Fnc1, GenerateQrCodeInput, InputData, InputSegment, KanjiMode, Segmentation,
    ShiftJis, StructuredAppend, Style, StyleBase, StyleInput, SvgOptions, UrlCase,
};
pub use mask::MaskPattern;
pub use qr_code::{
    ImageConfig, ModuleRectNeighborStyle, QrCode, ShapeStylingInput, ShapeStylingInputWithRotation,
    ShapeStylingOverrides, ShapeStylingWithRotationOverrides,
};
pub use sequence::{QrCodeSequence, structured_append_inputs};
pub use version::Version;
