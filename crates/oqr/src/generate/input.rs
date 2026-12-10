//! What callers hand the generator: the message, how to encode it, and how
//! to draw it.

use crate::generate::{
    canvas::color::Color,
    error_correction::ErrorCorrectionLevel,
    mask::MaskPattern,
    qr_code::{
        ImageConfig, ModuleRectNeighborStyle, ShapeStylingInput, ShapeStylingInputWithRotation,
        ShapeStylingOverrides, ShapeStylingWithRotationOverrides,
    },
    version::Version,
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct GenerateQrCodeInput {
    /// The message to encode.
    pub data: InputData,
    /// Marks the message as GS1 or AIM formatted data.
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub fnc1: Option<Fnc1>,
    /// Makes this symbol one part of a message spread over several symbols.
    /// `generate_qr_code_sequence` splits a message and fills this in.
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub structured_append: Option<StructuredAppend>,

    #[serde(default, deserialize_with = "or_default")]
    pub encoding: EncodingOptions,
    /// As JSON or from JavaScript this is a `StyleInput`: a base style and
    /// the parts of it to change.
    #[serde(default, deserialize_with = "or_default")]
    #[cfg_attr(feature = "wasm", tsify(type = "StyleInput", optional))]
    pub style: Style,
    #[serde(default, deserialize_with = "or_default")]
    pub svg: SvgOptions,
    /// Room for the image set with `set_image` in the middle of the code.
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub image: Option<ImageConfig>,
}

/// The default for a field that is left out, `null`, or `undefined` in
/// JavaScript.
fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

impl GenerateQrCodeInput {
    /// Encodes `data` with the default encoding, style and SVG options.
    pub fn new(data: InputData) -> Self {
        Self {
            data,
            fnc1: None,
            structured_append: None,
            encoding: EncodingOptions::default(),
            style: Style::default(),
            svg: SvgOptions::default(),
            image: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum InputData {
    /// Text, split into Numeric, Alphanumeric, Kanji and UTF-8 Byte segments
    /// as `EncodingOptions::segmentation` says.
    Text(String),
    /// Arbitrary bytes in one Byte segment.
    Bytes(#[cfg_attr(feature = "wasm", tsify(type = "Uint8Array | number[]"))] Vec<u8>),
    /// Hand-picked segments, encoded in the order given.
    Segments(Vec<InputSegment>),
}

impl InputData {
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum InputSegment {
    /// Text split into segments the same way as `InputData::Text`.
    Text(String),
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
    NonstandardHanzi(String),
    /// An Extended Channel Interpretation assignment number, 0 to 999999.
    /// It names the character set of the Byte segments after it, for example
    /// 26 for UTF-8, 3 for ISO-8859-1 and 20 for Shift JIS.
    Eci(u32),
}

/// FNC1 says the message follows an industry data format. Readers then
/// report a GS (0x1D) byte wherever the format has a field separator, so put
/// that byte in the data where one belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum Fnc1 {
    /// FNC1 in first position: GS1 application identifiers.
    Gs1,
    /// FNC1 in second position: a format registered with AIM. The
    /// application indicator is the two-digit number itself, or a letter's
    /// ASCII value plus 100.
    Aim(u8),
}

/// Where a symbol sits in a Structured Append sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct StructuredAppend {
    /// Position of this symbol in the sequence, starting at 0.
    pub index: u8,
    /// How many symbols the sequence has, at most 16.
    pub total: u8,
    /// Every byte of the whole message XORed together. All symbols of a
    /// sequence carry the same value, which is how a reader tells that two
    /// symbols belong to the same message.
    pub parity: u8,
}

impl StructuredAppend {
    pub const MAX_SYMBOLS: u8 = 16;

    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.total == 0 || self.total > Self::MAX_SYMBOLS {
            return Err(format!(
                "A structured append sequence has 1 to {} symbols, not {}",
                Self::MAX_SYMBOLS,
                self.total
            ));
        }
        if self.index >= self.total {
            return Err(format!(
                "Structured append index {} is outside a sequence of {} symbols",
                self.index, self.total
            ));
        }
        Ok(())
    }
}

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

/// What happens to the case of the host of an `http` or `https` URL given
/// as `InputData::Text`. The host is case insensitive, and in upper case it
/// fits the Alphanumeric mode, which takes 5.5 bits a character where Byte
/// mode takes 8. The scheme is left as written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum UrlCase {
    /// Write it in upper case, but only when that pays off: the code
    /// drops to a smaller version, or stays the same size and gains an error
    /// correction level. Otherwise the text is encoded as given. The path,
    /// query and fragment are never changed.
    #[default]
    Smallest,
    /// Always encode the text exactly as given.
    Preserve,
}

/// Whether `InputData::Text` and `InputSegment::Text` may use Kanji mode,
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

/// Which charset the Byte segments of `InputData::Text` are written in.
/// Kanji mode already takes 13 bits a character, but switching into it costs
/// a header, so a few kanji or kana between other text are cheaper as
/// bytes: two each in Shift JIS where UTF-8 takes three.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum ShiftJis {
    /// Always UTF-8, with no ECI. The default, because many readers ignore
    /// ECIs and show Shift JIS bytes as garbage.
    #[default]
    Never,
    /// Shift JIS when it pays off: the code drops to a smaller version, or
    /// stays the same size and gains an error correction level. The symbol
    /// then declares Shift JIS with an ECI, which a reader has to support
    /// to show the text right. Needs `Segmentation::Optimal`.
    WhenSmaller,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase", default)]
pub struct EncodingOptions {
    /// The smallest version to use. Larger ones are used when the data
    /// needs the room.
    pub min_version: Version,
    pub error_correction_level: ErrorCorrectionLevel,
    /// Raise the error correction level as far as the chosen version has
    /// room for.
    pub auto_upgrade_error_correction_level: bool,
    /// Left out, the mask with the lowest penalty score is used.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub mask_pattern: Option<MaskPattern>,
    /// How `Text` is split into segments.
    pub segmentation: Segmentation,
    /// Whether the host of a web address may change case.
    pub url_case: UrlCase,
    /// Whether Japanese text may go in Shift JIS bytes.
    pub shift_jis: ShiftJis,
    /// Whether text may go in Kanji mode.
    pub kanji_mode: KanjiMode,
}

impl Default for EncodingOptions {
    fn default() -> Self {
        Self {
            min_version: Version::V1,
            error_correction_level: ErrorCorrectionLevel::L,
            auto_upgrade_error_correction_level: true,
            mask_pattern: None,
            segmentation: Segmentation::Optimal,
            url_case: UrlCase::Smallest,
            shift_jis: ShiftJis::Never,
            kanji_mode: KanjiMode::Auto,
        }
    }
}

/// How each part of the code is drawn. The default is the look of the
/// calvin.sh QR tool before any setting is changed: rounded finders and
/// modules on a rounded white background. `Style::square` is the plain code.
///
/// It is read from JSON and from JavaScript as a `StyleInput`, so a style
/// there names a base and only the parts and fields it changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", from = "StyleInput")]
pub struct Style {
    pub finder_outer: ShapeStylingInputWithRotation,
    pub finder_inner: ShapeStylingInputWithRotation,
    pub alignment_outer: ShapeStylingInputWithRotation,
    pub alignment_inner: ShapeStylingInputWithRotation,
    pub alignment_center_outer: ShapeStylingInput,
    pub alignment_center_inner: ShapeStylingInput,
    pub modules: ShapeStylingInput,
    pub modules_neighbor_style: ModuleRectNeighborStyle,
    pub background: ShapeStylingInput,
    /// Space between the code and the edge of the background, in modules.
    pub background_padding: f32,
    /// whether to remove the bottom right modules according
    /// to the border radius of the finders
    pub round_bottom_right: bool,
}

impl Default for Style {
    /// The calvin.sh QR tool's defaults: an overall corner radius of 40% and
    /// a background padding of 1.5 modules. Each radius is that share of the
    /// shape's size in modules (7 for a finder, 5 for an alignment pattern,
    /// 1 for a module), as the tool derives them.
    fn default() -> Self {
        let shape =
            |radius: f32| ShapeStylingInput::new(Color::BLACK, radius, radius, radius, radius);
        let rotating = |radius: f32, rotate: bool| {
            ShapeStylingInputWithRotation::new(Color::BLACK, radius, radius, radius, radius, rotate)
        };
        Self {
            finder_outer: rotating(2.8, true),
            finder_inner: rotating(0.8, true),
            alignment_outer: rotating(2.0, false),
            alignment_inner: rotating(0.4, false),
            alignment_center_outer: shape(2.0),
            alignment_center_inner: shape(0.4),
            modules: shape(0.4),
            modules_neighbor_style: ModuleRectNeighborStyle::Individual,
            background: ShapeStylingInput::new(Color::WHITE, 4.0, 4.0, 4.0, 4.0),
            background_padding: 1.5,
            round_bottom_right: true,
        }
    }
}

/// A ready-made style to start from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "kebab-case")]
pub enum StyleBase {
    /// `Style::default`, the look of the calvin.sh QR tool.
    #[default]
    Rounded,
    /// `Style::square`, a plain code.
    Square,
}

impl From<StyleBase> for Style {
    fn from(base: StyleBase) -> Self {
        match base {
            StyleBase::Rounded => Self::default(),
            StyleBase::Square => Self::square(),
        }
    }
}

/// A `Style` as JSON and JavaScript give it: a base style and what to change
/// in it. Everything is optional, down to the single fields of a part, so
/// `{"modules": {"color": "#1d4ed8"}}` is the rounded style with blue
/// modules and `{"base": "square", "finderOuter": {"topLeftRadius": 2}}` a
/// plain code with one corner of each finder rounded.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct StyleInput {
    /// The style the rest is applied to. Left out, it is `rounded`.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub base: StyleBase,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub finder_outer: Option<ShapeStylingWithRotationOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub finder_inner: Option<ShapeStylingWithRotationOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_outer: Option<ShapeStylingWithRotationOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_inner: Option<ShapeStylingWithRotationOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_center_outer: Option<ShapeStylingOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub alignment_center_inner: Option<ShapeStylingOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub modules: Option<ShapeStylingOverrides>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub modules_neighbor_style: Option<ModuleRectNeighborStyle>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub background: Option<ShapeStylingOverrides>,
    /// Space between the code and the edge of the background, in modules.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub background_padding: Option<f32>,
    /// Whether to remove the bottom right modules according to the border
    /// radius of the finders.
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub round_bottom_right: Option<bool>,
}

impl From<StyleInput> for Style {
    fn from(input: StyleInput) -> Self {
        let base = Style::from(input.base);
        let rotating =
            |part: &ShapeStylingInputWithRotation,
             overrides: &Option<ShapeStylingWithRotationOverrides>| {
                overrides
                    .as_ref()
                    .map_or_else(|| part.clone(), |overrides| part.with(overrides))
            };
        let shape = |part: &ShapeStylingInput, overrides: &Option<ShapeStylingOverrides>| {
            overrides
                .as_ref()
                .map_or_else(|| part.clone(), |overrides| part.with(overrides))
        };
        Self {
            finder_outer: rotating(&base.finder_outer, &input.finder_outer),
            finder_inner: rotating(&base.finder_inner, &input.finder_inner),
            alignment_outer: rotating(&base.alignment_outer, &input.alignment_outer),
            alignment_inner: rotating(&base.alignment_inner, &input.alignment_inner),
            alignment_center_outer: shape(
                &base.alignment_center_outer,
                &input.alignment_center_outer,
            ),
            alignment_center_inner: shape(
                &base.alignment_center_inner,
                &input.alignment_center_inner,
            ),
            modules: shape(&base.modules, &input.modules),
            modules_neighbor_style: input
                .modules_neighbor_style
                .unwrap_or(base.modules_neighbor_style),
            background: shape(&base.background, &input.background),
            background_padding: input.background_padding.unwrap_or(base.background_padding),
            round_bottom_right: input.round_bottom_right.unwrap_or(base.round_bottom_right),
        }
    }
}

impl Style {
    /// A plain code: black square modules on a square white background with
    /// the 4 module quiet zone the QR standard asks for.
    pub fn square() -> Self {
        let square = ShapeStylingInput::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0);
        let square_with_rotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, false);
        Self {
            finder_outer: square_with_rotation.clone(),
            finder_inner: square_with_rotation.clone(),
            alignment_outer: square_with_rotation.clone(),
            alignment_inner: square_with_rotation,
            alignment_center_outer: square.clone(),
            alignment_center_inner: square.clone(),
            modules: square,
            modules_neighbor_style: ModuleRectNeighborStyle::Individual,
            background: ShapeStylingInput::new(Color::WHITE, 0.0, 0.0, 0.0, 0.0),
            background_padding: 4.0,
            round_bottom_right: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase", default)]
pub struct SvgOptions {
    /// whether to generate svg overlay with each component
    pub with_overlay: bool,
    pub minify: bool,
    /// whether to assume default colors for the svg, i.e black fill and none stroke
    /// otherwise set the fill and stroke colors according to the styling
    pub assume_default_colors: bool,
}
