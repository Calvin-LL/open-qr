//! What a code holds and how it is encoded.

use crate::{
    generate::{mask::MaskPattern, version::Version},
    symbol::ErrorCorrectionLevel,
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// A message: text, bytes, or segments. [`QrCode::new`](crate::generate::QrCode::new)
/// takes a `&str`, a `String`, bytes or a `Vec` of segments in its place.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum QrData {
    /// Text, split into Numeric, Alphanumeric, Kanji and UTF-8 Byte segments
    /// as `EncodingOptions::segmentation` says.
    Text(String),
    /// Arbitrary bytes in one Byte segment.
    Bytes(#[cfg_attr(feature = "wasm", tsify(type = "Uint8Array | number[]"))] Vec<u8>),
    /// Hand-picked segments, encoded in the order given.
    Segments(Vec<InputSegment>),
}

impl From<&str> for QrData {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for QrData {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&[u8]> for QrData {
    fn from(bytes: &[u8]) -> Self {
        Self::Bytes(bytes.to_vec())
    }
}

impl From<Vec<u8>> for QrData {
    fn from(bytes: Vec<u8>) -> Self {
        Self::Bytes(bytes)
    }
}

impl From<Vec<InputSegment>> for QrData {
    fn from(segments: Vec<InputSegment>) -> Self {
        Self::Segments(segments)
    }
}

/// One hand-picked stretch of a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum InputSegment {
    /// Text split into segments the same way as `QrData::Text`.
    Auto(String),
    /// Digits 0 to 9.
    Numeric(String),
    /// Digits, upper case letters, space and `$%*+-./:`.
    Alphanumeric(String),
    /// Bytes as they are. Readers take them as UTF-8 when they are valid
    /// UTF-8, unless an `Eci` segment before them says otherwise.
    Byte(#[cfg_attr(feature = "wasm", tsify(type = "Uint8Array | number[]"))] Vec<u8>),
    /// Characters of JIS X 0208, which is most Japanese text.
    Kanji(String),
    /// Characters of GB2312, which is most simplified Chinese text, in Hanzi
    /// mode. The mode is a Chinese national extension (GB/T 18284), not part
    /// of the QR standard (ISO/IEC 18004), and most readers outside China
    /// cannot read a code that uses it. Text is never put in it
    /// automatically.
    Hanzi(String),
    /// An Extended Channel Interpretation assignment number, 0 to 999999.
    /// It names the character set of the Byte segments after it, for example
    /// 26 for UTF-8, 3 for ISO-8859-1 and 20 for Shift JIS.
    Eci(u32),
}

/// How text is split into segments.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum Segmentation {
    /// Mix modes so the text takes as few bits as possible.
    #[default]
    Optimal,
    /// One segment, in the densest mode that holds every character.
    Uniform,
}

/// Whether `QrData::Text` and `InputSegment::Auto` may use Kanji mode,
/// which holds a kanji or kana in 13 bits where UTF-8 bytes take 24.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum KanjiMode {
    /// Kanji mode wherever it makes the code smaller.
    #[default]
    Auto,
    /// Japanese text as UTF-8 bytes. The code is larger, but some readers
    /// get Kanji mode wrong, and more of them when it is mixed with UTF-8
    /// bytes in one code. `InputSegment::Kanji` still works.
    Never,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase", default)]
pub struct EncodingOptions {
    /// The smallest version to use. Larger ones are used when the data
    /// needs the room.
    pub min_version: Version,
    /// The lowest level the code may have.
    pub min_error_correction_level: ErrorCorrectionLevel,
    /// Raise the error correction level as far as the chosen version has
    /// room for.
    pub auto_upgrade_error_correction_level: bool,
    /// Left out, the mask with the lowest penalty score is used.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub mask_pattern: Option<MaskPattern>,
    /// How `Text` is split into segments.
    pub segmentation: Segmentation,
    /// Write the host of an `http` or `https` URL given as `QrData::Text`
    /// in upper case when that pays off: the code drops to a smaller
    /// version, or stays the same size and gains an error correction level.
    /// The host is case insensitive, and in upper case it fits the
    /// Alphanumeric mode, which takes 5.5 bits a character where Byte mode
    /// takes 8. The scheme, path, query and fragment are never changed. Off,
    /// the text is always encoded exactly as given.
    pub auto_capitalize_domain: bool,
    /// Write the Byte segments of `QrData::Text` in another charset than
    /// UTF-8 when that pays off: the code drops to a smaller version, or
    /// stays the same size and gains an error correction level. Shift JIS
    /// and GB2312 take two bytes a character where UTF-8 takes three, and
    /// the ISO 8859 and Windows code pages one where UTF-8 takes two. The
    /// code then declares the charset with an ECI.
    ///
    /// Off by default, because many readers ignore ECIs and show such text
    /// as garbage. Needs `Segmentation::Optimal`.
    pub auto_eci: bool,
    /// Whether text may go in Kanji mode.
    pub kanji_mode: KanjiMode,
}

impl Default for EncodingOptions {
    fn default() -> Self {
        Self {
            min_version: Version::V1,
            min_error_correction_level: ErrorCorrectionLevel::Low,
            auto_upgrade_error_correction_level: true,
            mask_pattern: None,
            segmentation: Segmentation::Optimal,
            auto_capitalize_domain: true,
            auto_eci: false,
            kanji_mode: KanjiMode::Auto,
        }
    }
}

/// How the SVG is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase", default)]
pub struct SvgOptions {
    /// Add a transparent overlay that names every part of the code.
    pub with_overlay: bool,
    /// Write the SVG without whitespace it does not need.
    pub minify: bool,
    /// Leave out the fill and stroke of shapes drawn in the SVG defaults,
    /// black fill and no stroke.
    pub assume_default_colors: bool,
}
