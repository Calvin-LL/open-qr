use crate::{
    generate::{
        CenterImage, EncodingOptions, GenerateError, KanjiMode, MaskPattern, QrCode,
        QrCodeSequence, QrData, Segmentation, Style, SvgOptions, Version,
    },
    symbol::{ErrorCorrectionLevel, Fnc1, StructuredAppend},
};
use serde::{Deserialize, Serialize};
#[cfg(feature = "wasm")]
use tsify::Tsify;

/// A message with the options to encode and draw it with. Every option has a
/// default, so only set the ones that differ.
///
/// ```
/// use open_qr::generate::{ErrorCorrectionLevel, QrCode, Style};
///
/// let qr_code = QrCode::builder("https://example.com/menu")
///     .min_error_correction_level(ErrorCorrectionLevel::Quartile)
///     .style(Style::square())
///     .build()?;
/// # Ok::<(), open_qr::generate::GenerateError>(())
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct QrCodeBuilder {
    /// The message to encode.
    pub(crate) data: QrData,
    /// Marks the message as GS1 or AIM formatted data.
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub(crate) fnc1: Option<Fnc1>,
    /// Makes the code one part of a message spread over several codes.
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub(crate) structured_append: Option<StructuredAppend>,
    #[serde(default, deserialize_with = "or_default")]
    pub(crate) encoding: EncodingOptions,
    /// As JSON or from JavaScript this is a `StyleOverrides`: a base style
    /// and the parts of it to change.
    #[serde(default, deserialize_with = "or_default")]
    #[cfg_attr(feature = "wasm", tsify(type = "StyleOverrides", optional))]
    pub(crate) style: Style,
    #[serde(default, deserialize_with = "or_default")]
    pub(crate) svg: SvgOptions,
    #[serde(skip)]
    pub(crate) image: Option<CenterImage>,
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

impl QrCodeBuilder {
    pub(crate) fn new(data: QrData) -> Self {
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

    /// Encodes and draws the code.
    pub fn build(&self) -> Result<QrCode, GenerateError> {
        QrCode::generate(self)
    }

    /// Splits the message over `count` codes, 1 to 16, of the same version.
    /// Each gets its own [`StructuredAppend`], so one set here is ignored.
    pub fn build_sequence(&self, count: u8) -> Result<QrCodeSequence, GenerateError> {
        QrCodeSequence::generate(self, count)
    }

    /// The lowest error correction level the code may have. The default is
    /// [`ErrorCorrectionLevel::Low`].
    pub fn min_error_correction_level(mut self, level: ErrorCorrectionLevel) -> Self {
        self.encoding.min_error_correction_level = level;
        self
    }

    /// Whether to raise the error correction level as far as the chosen
    /// version has room for. On by default.
    pub fn auto_upgrade_error_correction_level(mut self, auto_upgrade: bool) -> Self {
        self.encoding.auto_upgrade_error_correction_level = auto_upgrade;
        self
    }

    /// The smallest version to use. Larger ones are used when the data needs
    /// the room.
    pub fn min_version(mut self, version: Version) -> Self {
        self.encoding.min_version = version;
        self
    }

    /// The mask pattern to use. By default it is the one with the lowest
    /// penalty score.
    pub fn mask_pattern(mut self, mask_pattern: MaskPattern) -> Self {
        self.encoding.mask_pattern = Some(mask_pattern);
        self
    }

    /// How text is split into segments.
    pub fn segmentation(mut self, segmentation: Segmentation) -> Self {
        self.encoding.segmentation = segmentation;
        self
    }

    /// Whether to write the host of an `http` or `https` URL in upper case
    /// when that makes the code smaller or sturdier. The scheme, path, query
    /// and fragment are never changed. On by default.
    pub fn auto_capitalize_domain(mut self, auto_capitalize: bool) -> Self {
        self.encoding.auto_capitalize_domain = auto_capitalize;
        self
    }

    /// Whether to write the bytes of text in a smaller charset than UTF-8,
    /// declared with an ECI, when that makes the code smaller or sturdier.
    /// Off by default, because many readers ignore ECIs and show such text as
    /// garbage. Needs [`Segmentation::Optimal`].
    pub fn auto_eci(mut self, auto_eci: bool) -> Self {
        self.encoding.auto_eci = auto_eci;
        self
    }

    /// Whether text may go in Kanji mode.
    pub fn kanji_mode(mut self, kanji_mode: KanjiMode) -> Self {
        self.encoding.kanji_mode = kanji_mode;
        self
    }

    /// Marks the message as GS1 or AIM formatted data.
    pub fn fnc1(mut self, fnc1: Fnc1) -> Self {
        self.fnc1 = Some(fnc1);
        self
    }

    /// Makes the code one part of a message spread over several codes.
    /// [`QrCodeBuilder::build_sequence`] splits a message for you.
    pub fn structured_append(mut self, structured_append: StructuredAppend) -> Self {
        self.structured_append = Some(structured_append);
        self
    }

    /// How each part of the code is drawn: a [`Style`], or a
    /// [`StyleOverrides`](crate::generate::StyleOverrides) that names only
    /// what to change.
    pub fn style(mut self, style: impl Into<Style>) -> Self {
        self.style = style.into();
        self
    }

    /// How the SVG is written.
    pub fn svg_options(mut self, svg: SvgOptions) -> Self {
        self.svg = svg;
        self
    }

    /// An image for the middle of the code.
    pub fn image(mut self, image: CenterImage) -> Self {
        self.image = Some(image);
        self
    }
}
