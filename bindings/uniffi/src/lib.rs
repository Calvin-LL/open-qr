//! The `oqr` QR code generator and scanner behind one UniFFI facade, from
//! which the Kotlin, Swift and Python packages are generated.

use oqr::{
    generate::{
        self, GenerateQrCodeInput, ImageConfig, ImageData, InputData, MaskPattern,
        StructuredAppend as SequenceHeader, Version,
    },
    scan,
};
use std::sync::Arc;

uniffi::setup_scaffolding!();

/// Largest PNG side `QrCode::png` renders, in pixels.
const MAX_PNG_SIZE: u32 = 16_384;

/// The room a center image gets unless told otherwise: as wide as the code
/// can take, with a twentieth of the code's width clear around it.
const DEFAULT_MAX_IMAGE_SIZE: f32 = 1.0;
const DEFAULT_IMAGE_MARGIN: f32 = 0.05;

/// The `scan::module_roles` value of the first segment's modules. The next
/// segment's is one higher, and so on.
const SEGMENT_ROLE_BASE: u16 = 1000;

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum OqrError {
    /// An argument is out of range or malformed: a version outside 1 to 40,
    /// a pixel buffer shorter than its dimensions need, JSON that is not a
    /// valid input.
    #[error("{0}")]
    InvalidArgument(String),
    /// The message cannot be encoded, for example because it does not fit
    /// in the largest QR code.
    #[error("{0}")]
    Generate(String),
    /// The scanner's neural networks failed to load.
    #[error("{0}")]
    ModelLoad(String),
    /// The scanner could not process the image.
    #[error("{0}")]
    Scan(String),
}

/// How much damage a code survives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ErrorCorrectionLevel {
    /// 7% of the codewords can be restored.
    Low,
    /// 15% of the codewords can be restored.
    Medium,
    /// 25% of the codewords can be restored.
    Quartile,
    /// 30% of the codewords can be restored.
    High,
}

impl From<ErrorCorrectionLevel> for generate::ErrorCorrectionLevel {
    fn from(level: ErrorCorrectionLevel) -> Self {
        match level {
            ErrorCorrectionLevel::Low => Self::L,
            ErrorCorrectionLevel::Medium => Self::M,
            ErrorCorrectionLevel::Quartile => Self::Q,
            ErrorCorrectionLevel::High => Self::H,
        }
    }
}

impl From<generate::ErrorCorrectionLevel> for ErrorCorrectionLevel {
    fn from(level: generate::ErrorCorrectionLevel) -> Self {
        match level {
            generate::ErrorCorrectionLevel::L => Self::Low,
            generate::ErrorCorrectionLevel::M => Self::Medium,
            generate::ErrorCorrectionLevel::Q => Self::Quartile,
            generate::ErrorCorrectionLevel::H => Self::High,
        }
    }
}

/// A ready-made way to draw the code. `QrCode.from_json` takes the full
/// style, part by part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Style {
    /// Rounded finders and modules on a rounded white background with a 1.5
    /// module quiet zone: the calvin.sh QR tool's defaults.
    Rounded,
    /// Black square modules on a white background with a 4 module quiet
    /// zone.
    Square,
}

impl From<Style> for generate::Style {
    fn from(style: Style) -> Self {
        match style {
            Style::Rounded => generate::Style::default(),
            Style::Square => generate::Style::square(),
        }
    }
}

/// An image for the middle of a code, such as a logo. The modules it covers
/// are left out, and it is drawn only as large as the code can take and
/// still scan.
#[derive(Debug, uniffi::Object)]
pub struct CenterImage {
    inner: ImageData,
}

impl CenterImage {
    fn check_size(width: u16, height: u16, alpha: Option<&[u8]>) -> Result<(), OqrError> {
        let pixels = usize::from(width) * usize::from(height);
        if pixels == 0 {
            return Err(OqrError::InvalidArgument(format!(
                "The image is {width} by {height} pixels"
            )));
        }
        match alpha {
            Some(alpha) if alpha.len() != pixels => Err(OqrError::InvalidArgument(format!(
                "The alpha channel of a {width} by {height} image is {pixels} bytes, not {}",
                alpha.len()
            ))),
            _ => Ok(()),
        }
    }
}

#[uniffi::export]
impl CenterImage {
    /// An image given as SVG markup, which is copied into the code's SVG, so
    /// `QrCode.png` draws it too. `alpha` is the image's alpha channel at
    /// `width` by `height` pixels, one byte a pixel, rows packed one after
    /// another. It decides which modules the image hides: those under its
    /// opaque pixels.
    #[uniffi::constructor]
    pub fn from_svg(
        svg: String,
        alpha: Vec<u8>,
        width: u16,
        height: u16,
    ) -> Result<Arc<Self>, OqrError> {
        Self::check_size(width, height, Some(&alpha))?;
        let inner = ImageData::new_svg(&svg, &alpha, width, height);
        Ok(Arc::new(Self { inner }))
    }

    /// An image the code's SVG links to by URL, `width` by `height` pixels.
    /// Without `alpha` the whole rectangle hides the modules under it.
    #[uniffi::constructor(default(alpha = None))]
    pub fn from_url(
        url: String,
        width: u16,
        height: u16,
        alpha: Option<Vec<u8>>,
    ) -> Result<Arc<Self>, OqrError> {
        Self::check_size(width, height, alpha.as_deref())?;
        let inner = ImageData::new(&url, alpha.as_deref(), width, height);
        Ok(Arc::new(Self { inner }))
    }
}

/// The largest fraction of the code's width, without its padding, that
/// `image` can take at exactly `version` (1 to 40) with the code still
/// scanning. `input_json` is the input `QrCode.from_json` takes. Its styling
/// that only changes the look is ignored.
#[uniffi::export]
pub fn probe_image_size(
    input_json: String,
    version: u8,
    image: Arc<CenterImage>,
) -> Result<f32, OqrError> {
    let version = Version::try_from(version).map_err(OqrError::InvalidArgument)?;
    let request = Request::from_json(&input_json, Some(image))?;
    generate::QrCode::probe_max_image_fraction(&request.input, version, request.image_data())
        .map_err(OqrError::Generate)
}

/// How to encode and draw a code. Every field has a default, so only the
/// ones that differ need to be given.
#[derive(Debug, Clone, uniffi::Record)]
pub struct QrOptions {
    /// The lowest level the code may have. Left out, it is `Low`.
    #[uniffi(default = None)]
    pub error_correction_level: Option<ErrorCorrectionLevel>,
    /// Raise the error correction level as far as the chosen version has
    /// room for.
    #[uniffi(default = true)]
    pub auto_upgrade_error_correction_level: bool,
    /// The smallest version to use, 1 to 40. Larger ones are used when the
    /// data needs the room.
    #[uniffi(default = 1)]
    pub min_version: u8,
    /// The mask pattern, 0 to 7. Left out, the one with the lowest penalty
    /// score is used.
    #[uniffi(default = None)]
    pub mask_pattern: Option<u8>,
    /// Write the host of an `http` or `https` URL in upper case when that
    /// makes the code smaller or leaves room for a higher error correction
    /// level. The scheme, path, query and fragment are never changed.
    #[uniffi(default = true)]
    pub auto_capitalize_domain: bool,
    /// Left out, it is `Rounded`.
    #[uniffi(default = None)]
    pub style: Option<Style>,
    /// Modules of background around the code. Left out, the style's own
    /// padding is kept.
    #[uniffi(default = None)]
    pub background_padding: Option<f32>,
    /// An image for the middle of the code.
    #[uniffi(default = None)]
    pub image: Option<Arc<CenterImage>>,
    /// The widest the image may be, as a fraction of the code's width
    /// without its padding, 0 to 1. It is drawn smaller when the code would
    /// not scan otherwise.
    #[uniffi(default = 1.0)]
    pub max_image_size: f32,
    /// Clear space on every side of the image, as a fraction of the code's
    /// width without its padding, 0 to 0.5.
    #[uniffi(default = 0.05)]
    pub image_margin: f32,
}

impl Default for QrOptions {
    fn default() -> Self {
        Self {
            error_correction_level: None,
            auto_upgrade_error_correction_level: true,
            min_version: 1,
            mask_pattern: None,
            auto_capitalize_domain: true,
            style: None,
            background_padding: None,
            image: None,
            max_image_size: DEFAULT_MAX_IMAGE_SIZE,
            image_margin: DEFAULT_IMAGE_MARGIN,
        }
    }
}

/// Everything one code is generated from.
struct Request {
    input: GenerateQrCodeInput,
    image: Option<Arc<CenterImage>>,
}

impl Request {
    /// `input_json` is the complete input. An image given without an `image`
    /// entry in it gets the same room `QrOptions` gives by default.
    fn from_json(input_json: &str, image: Option<Arc<CenterImage>>) -> Result<Self, OqrError> {
        let mut input: GenerateQrCodeInput = serde_json::from_str(input_json)
            .map_err(|error| OqrError::InvalidArgument(format!("Invalid input JSON: {error}")))?;
        if image.is_some() && input.image.is_none() {
            input.image = Some(ImageConfig::new(
                DEFAULT_MAX_IMAGE_SIZE,
                DEFAULT_IMAGE_MARGIN,
            ));
        }
        Ok(Self { input, image })
    }

    fn image_data(&self) -> Option<&ImageData> {
        self.image.as_deref().map(|image| &image.inner)
    }
}

impl QrOptions {
    fn into_request(self, data: InputData) -> Result<Request, OqrError> {
        let mut input = GenerateQrCodeInput::new(data);

        input.encoding.min_version =
            Version::try_from(self.min_version).map_err(OqrError::InvalidArgument)?;
        input.encoding.error_correction_level = self
            .error_correction_level
            .unwrap_or(ErrorCorrectionLevel::Low)
            .into();
        input.encoding.auto_upgrade_error_correction_level =
            self.auto_upgrade_error_correction_level;
        input.encoding.mask_pattern = self
            .mask_pattern
            .map(MaskPattern::try_from)
            .transpose()
            .map_err(OqrError::InvalidArgument)?;
        input.encoding.auto_capitalize_domain = self.auto_capitalize_domain;

        input.style = self.style.unwrap_or(Style::Rounded).into();
        if let Some(background_padding) = self.background_padding {
            if !background_padding.is_finite() || background_padding < 0.0 {
                return Err(OqrError::InvalidArgument(format!(
                    "The background padding must be zero or more modules, not {background_padding}"
                )));
            }
            input.style.background_padding = background_padding;
        }

        if self.image.is_some() {
            let fraction = |name: &str, value: f32, max: f32| {
                if value.is_finite() && (0.0..=max).contains(&value) {
                    Ok(value)
                } else {
                    Err(OqrError::InvalidArgument(format!(
                        "The {name} must be 0 to {max} of the code's width, not {value}"
                    )))
                }
            };
            input.image = Some(ImageConfig::new(
                fraction("largest image size", self.max_image_size, 1.0)?,
                fraction("image margin", self.image_margin, 0.5)?,
            ));
        }
        Ok(Request {
            input,
            image: self.image,
        })
    }
}

/// What a segment of a generated code holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EncodedSegmentMode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
    Hanzi,
    Eci,
    Fnc1,
    StructuredAppend,
}

/// One segment a message was encoded as.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EncodedSegment {
    pub mode: EncodedSegmentMode,
    /// The text of a data segment (bytes that are not UTF-8 show as U+FFFD),
    /// the assignment number of an ECI, the application indicator of an AIM
    /// FNC1, or the position of a structured append code, such as `1/3`.
    pub text: String,
    /// The bits the segment takes in the code, with its mode indicator and
    /// character count.
    pub bit_count: u16,
}

impl From<&generate::HumanReadableSegment> for EncodedSegment {
    fn from(segment: &generate::HumanReadableSegment) -> Self {
        use generate::SegmentKind;
        Self {
            mode: match segment.mode() {
                SegmentKind::Numeric => EncodedSegmentMode::Numeric,
                SegmentKind::Alphanumeric => EncodedSegmentMode::Alphanumeric,
                SegmentKind::Byte => EncodedSegmentMode::Byte,
                SegmentKind::Kanji => EncodedSegmentMode::Kanji,
                SegmentKind::Hanzi => EncodedSegmentMode::Hanzi,
                SegmentKind::Eci => EncodedSegmentMode::Eci,
                SegmentKind::Fnc1 => EncodedSegmentMode::Fnc1,
                SegmentKind::StructuredAppend => EncodedSegmentMode::StructuredAppend,
            },
            text: segment.data().to_owned(),
            bit_count: segment.bit_size(),
        }
    }
}

/// Renders `text` as a plain PNG for low resolution printers, such as
/// thermal label printers: black square modules, a 4 module quiet zone, and
/// every module exactly `module_pixels` by `module_pixels` pixels, so no
/// module edge falls between two printer dots. The image is as wide as the
/// code needs.
#[uniffi::export]
pub fn square_png(text: String, module_pixels: u32) -> Result<Vec<u8>, OqrError> {
    if module_pixels == 0 {
        return Err(OqrError::InvalidArgument(
            "A module must be at least 1 pixel wide".into(),
        ));
    }
    generate::presets::square_png(&text, module_pixels).map_err(OqrError::Generate)
}

/// One generated QR code.
#[derive(uniffi::Object)]
pub struct QrCode {
    inner: generate::QrCode,
}

impl QrCode {
    fn generate(request: &Request) -> Result<Arc<Self>, OqrError> {
        let inner = generate::QrCode::new(&request.input, request.image_data())
            .map_err(OqrError::Generate)?;
        Ok(Arc::new(Self { inner }))
    }
}

#[uniffi::export]
impl QrCode {
    /// Encodes `text` in the smallest code that holds it.
    #[uniffi::constructor(default(options))]
    pub fn new(text: String, options: QrOptions) -> Result<Arc<Self>, OqrError> {
        Self::generate(&options.into_request(InputData::Text(text))?)
    }

    /// Encodes arbitrary bytes.
    #[uniffi::constructor(default(options))]
    pub fn from_bytes(bytes: Vec<u8>, options: QrOptions) -> Result<Arc<Self>, OqrError> {
        Self::generate(&options.into_request(InputData::Bytes(bytes))?)
    }

    /// Generates from the complete input as JSON, which reaches every
    /// encoding and styling option: per part colors and corner radii,
    /// hand-picked segments, FNC1, structured append.
    ///
    /// ```json
    /// {"data": {"text": "hello"}, "encoding": {"errorCorrectionLevel": "high"}}
    /// ```
    ///
    /// `image` goes in the middle of the code, in the room the input's
    /// `image` entry gives it: `{"maxImageSize": 1, "imageMargin": 0.05}`
    /// when left out.
    #[uniffi::constructor(default(image = None))]
    pub fn from_json(
        input_json: String,
        image: Option<Arc<CenterImage>>,
    ) -> Result<Arc<Self>, OqrError> {
        Self::generate(&Request::from_json(&input_json, image)?)
    }

    /// The code as an SVG document in which one module is one unit.
    pub fn svg(&self) -> String {
        self.inner.svg().to_owned()
    }

    /// Width and height of the SVG in its own units, where a module is 1:
    /// the modules plus the padding on both sides.
    pub fn svg_size(&self) -> f32 {
        self.inner.svg_size()
    }

    /// The segments the message was encoded as, in order.
    pub fn segments(&self) -> Vec<EncodedSegment> {
        self.inner.segments().iter().map(Into::into).collect()
    }

    /// The code as a PNG of `size` by `size` pixels, 1 to 16384.
    pub fn png(&self, size: u32) -> Result<Vec<u8>, OqrError> {
        if size == 0 || size > MAX_PNG_SIZE {
            return Err(OqrError::InvalidArgument(format!(
                "The PNG size must be 1 to {MAX_PNG_SIZE} pixels, not {size}"
            )));
        }
        Ok(self.inner.to_png(Some(size)))
    }

    /// The symbol version, 1 to 40.
    pub fn version(&self) -> u8 {
        self.inner.version().into()
    }

    /// The level the code ended up with, which is higher than the one asked
    /// for when the version had room to spare.
    pub fn error_correction_level(&self) -> ErrorCorrectionLevel {
        self.inner.error_correction_level().into()
    }

    /// The mask pattern, 0 to 7.
    pub fn mask_pattern(&self) -> u8 {
        self.inner.mask_pattern().into()
    }

    /// Number of modules along one side of the code, without the quiet zone.
    pub fn module_count(&self) -> u8 {
        self.inner.module_count()
    }
}

/// One message spread over up to 16 QR codes of the same version with
/// Structured Append. Scanners that support it put the message back
/// together; the others read each code's own part.
#[derive(uniffi::Object)]
pub struct QrCodeSequence {
    symbols: Vec<Arc<QrCode>>,
    parity: u8,
}

impl QrCodeSequence {
    fn generate(request: &Request, symbol_count: u8) -> Result<Arc<Self>, OqrError> {
        if symbol_count == 0 || symbol_count > SequenceHeader::MAX_SYMBOLS {
            return Err(OqrError::InvalidArgument(format!(
                "A sequence has 1 to {} QR codes, not {symbol_count}",
                SequenceHeader::MAX_SYMBOLS
            )));
        }
        let sequence =
            generate::QrCodeSequence::new(&request.input, symbol_count, request.image_data())
                .map_err(OqrError::Generate)?;
        let parity = sequence.parity();
        let symbols = sequence
            .into_symbols()
            .into_iter()
            .map(|inner| Arc::new(QrCode { inner }))
            .collect();
        Ok(Arc::new(Self { symbols, parity }))
    }
}

#[uniffi::export]
impl QrCodeSequence {
    /// Splits `text` over `symbol_count` codes, 1 to 16. Scanners decode
    /// each code by itself, so the text is only cut between characters.
    #[uniffi::constructor(default(options))]
    pub fn new(text: String, symbol_count: u8, options: QrOptions) -> Result<Arc<Self>, OqrError> {
        Self::generate(&options.into_request(InputData::Text(text))?, symbol_count)
    }

    /// Splits arbitrary bytes over `symbol_count` codes, 1 to 16.
    #[uniffi::constructor(default(options))]
    pub fn from_bytes(
        bytes: Vec<u8>,
        symbol_count: u8,
        options: QrOptions,
    ) -> Result<Arc<Self>, OqrError> {
        Self::generate(
            &options.into_request(InputData::Bytes(bytes))?,
            symbol_count,
        )
    }

    /// Splits the message of the complete input as JSON, the one
    /// `QrCode.from_json` takes, over `symbol_count` codes, 1 to 16. Its
    /// `structuredAppend` is ignored: every code gets its own. `image` goes
    /// in the middle of every code.
    #[uniffi::constructor(default(image = None))]
    pub fn from_json(
        input_json: String,
        symbol_count: u8,
        image: Option<Arc<CenterImage>>,
    ) -> Result<Arc<Self>, OqrError> {
        Self::generate(&Request::from_json(&input_json, image)?, symbol_count)
    }

    /// The codes in the order scanners put them back together.
    pub fn symbols(&self) -> Vec<Arc<QrCode>> {
        self.symbols.clone()
    }

    /// The parity byte every code carries, which identifies the message:
    /// every byte of it XORed together.
    pub fn parity(&self) -> u8 {
        self.parity
    }
}

/// A position in the scanned image, in pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// Where a code sits in a message split over several codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct StructuredAppend {
    /// Position of this code in the sequence, starting at 0.
    pub index: u8,
    /// How many codes the sequence has, 1 to 16.
    pub total: u8,
    /// Every byte of the whole message XORed together, the same in every
    /// code of the sequence.
    pub parity: u8,
}

/// The FNC1 marker of a code whose message follows an industry data format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Fnc1 {
    /// FNC1 in first position: GS1 data.
    Gs1,
    /// FNC1 in second position: data in a format of an AIM member. The
    /// application indicator names the format: 0 to 99 for a two digit
    /// number, or 100 plus the ASCII code of a letter.
    Aim { application_indicator: u8 },
}

/// What a stretch of a code's data bit stream holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SegmentMode {
    Numeric,
    Alphanumeric,
    Byte,
    Kanji,
    Hanzi,
    Eci,
    Fnc1FirstPosition,
    Fnc1SecondPosition,
    StructuredAppend,
}

impl SegmentMode {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "NUMERIC" => Self::Numeric,
            "ALPHANUMERIC" => Self::Alphanumeric,
            "BYTE" => Self::Byte,
            "KANJI" => Self::Kanji,
            "HANZI" => Self::Hanzi,
            "ECI" => Self::Eci,
            "FNC1_FIRST_POSITION" => Self::Fnc1FirstPosition,
            "FNC1_SECOND_POSITION" => Self::Fnc1SecondPosition,
            "STRUCTURED_APPEND" => Self::StructuredAppend,
            _ => return None,
        })
    }
}

/// One stretch of a scanned code's data bit stream, from its mode indicator
/// to its last bit. The headers that carry no text (ECI, FNC1 and Structured
/// Append) are segments too, so together the segments cover every bit up to
/// the terminator.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScannedSegment {
    pub mode: SegmentMode,
    /// The text of a data segment or the charset name of an ECI. Empty for
    /// FNC1 and Structured Append, whose values are on the code.
    pub text: String,
    /// The first bit of the segment, which starts its mode indicator.
    pub start_bit: u32,
    /// The bit after the last one of the segment.
    pub end_bit: u32,
    /// The assignment number of an ECI segment.
    pub eci: Option<u32>,
    /// The application indicator of an FNC1 in second position.
    pub application_indicator: Option<u8>,
}

impl ScannedSegment {
    fn new(segment: &scan::decoder::Segment) -> Option<Self> {
        let mode = SegmentMode::from_name(segment.mode_name)?;
        let value = |wanted: SegmentMode| segment.value.filter(|_| mode == wanted);
        Some(Self {
            mode,
            text: scan::decode_bytes(&segment.data, segment.charset),
            start_bit: segment.start as u32,
            end_bit: segment.end as u32,
            eci: value(SegmentMode::Eci).map(|eci| eci as u32),
            application_indicator: value(SegmentMode::Fnc1SecondPosition)
                .map(|indicator| indicator as u8),
        })
    }
}

/// What a module of a code is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ModuleRole {
    Unset,
    Finder,
    Timing,
    Alignment,
    Format,
    Version,
    DarkModule,
    /// The zero bits that end the data.
    Terminator,
    /// Filler after the data, up to the code's capacity.
    Padding,
    ErrorCorrection,
    /// Bits left over once every codeword is placed.
    Remainder,
    /// Data of the segment at `index` of the code's `segments`.
    Segment {
        index: u16,
    },
}

impl From<u16> for ModuleRole {
    fn from(role: u16) -> Self {
        match role {
            1 => Self::Finder,
            2 => Self::Timing,
            3 => Self::Alignment,
            4 => Self::Format,
            5 => Self::Version,
            6 => Self::DarkModule,
            7 => Self::Terminator,
            8 => Self::Padding,
            9 => Self::ErrorCorrection,
            10 => Self::Remainder,
            SEGMENT_ROLE_BASE.. => Self::Segment {
                index: role - SEGMENT_ROLE_BASE,
            },
            _ => Self::Unset,
        }
    }
}

/// The modules of a scanned code as they were sampled from the image.
#[derive(Debug, uniffi::Object)]
pub struct ModuleGrid {
    dimension: u8,
    /// One bit a module, row by row, the first module in the lowest bit.
    packed_bits: Vec<u8>,
    /// One `scan::module_roles` value a module, row by row.
    roles: Vec<u16>,
}

impl ModuleGrid {
    fn new(decoded: &scan::decoder::DecodeResult) -> Arc<Self> {
        Arc::new(Self {
            dimension: (17 + 4 * decoded.qrcode_version) as u8,
            packed_bits: decoded.packed_bits.clone(),
            roles: scan::module_roles(decoded),
        })
    }

    fn index(&self, x: u8, y: u8) -> Result<usize, OqrError> {
        if x >= self.dimension || y >= self.dimension {
            return Err(OqrError::InvalidArgument(format!(
                "Module {x}, {y} is outside a code of {0} by {0} modules",
                self.dimension
            )));
        }
        Ok(usize::from(y) * usize::from(self.dimension) + usize::from(x))
    }
}

#[uniffi::export]
impl ModuleGrid {
    /// Number of modules along one side of the code.
    pub fn dimension(&self) -> u8 {
        self.dimension
    }

    /// Whether the module in column `x` of row `y` is dark, counting from
    /// the code's own top left corner.
    pub fn is_dark(&self, x: u8, y: u8) -> Result<bool, OqrError> {
        let index = self.index(x, y)?;
        Ok(self.packed_bits[index / 8] >> (index % 8) & 1 == 1)
    }

    /// What the module in column `x` of row `y` is for.
    pub fn role(&self, x: u8, y: u8) -> Result<ModuleRole, OqrError> {
        Ok(self.roles[self.index(x, y)?].into())
    }

    /// Every module as one bit, row by row: module `i` is bit `i % 8`,
    /// counted from the lowest, of byte `i / 8`.
    pub fn packed_bits(&self) -> Vec<u8> {
        self.packed_bits.clone()
    }
}

/// One QR code found in an image.
#[derive(Debug, Clone, uniffi::Record)]
pub struct ScannedCode {
    /// The message as text. Bytes in Shift JIS, GB18030 and other charsets
    /// are converted.
    pub text: String,
    /// The message as the bytes the code holds, before any charset
    /// conversion.
    pub bytes: Vec<u8>,
    /// The four corners of the code in the image: top left, top right,
    /// bottom right, bottom left, as the code itself is oriented.
    pub corners: Vec<Point>,
    /// The symbol version, 1 to 40.
    pub version: u8,
    /// The mask pattern, 0 to 7.
    pub mask: u8,
    pub error_correction_level: ErrorCorrectionLevel,
    /// Set when the code is one part of a message split over several codes.
    pub structured_append: Option<StructuredAppend>,
    /// Set when the code marks its message as GS1 or AIM formatted data.
    pub fnc1: Option<Fnc1>,
    /// The stretches of the data bit stream, in order.
    pub segments: Vec<ScannedSegment>,
    /// The sampled modules and what each one is for.
    pub modules: Arc<ModuleGrid>,
}

impl From<scan::Code> for ScannedCode {
    fn from(code: scan::Code) -> Self {
        let error_correction_level = match code.error_correction_level() {
            "L" => ErrorCorrectionLevel::Low,
            "Q" => ErrorCorrectionLevel::Quartile,
            "H" => ErrorCorrectionLevel::High,
            _ => ErrorCorrectionLevel::Medium,
        };
        Self {
            text: code.text(),
            bytes: code.bytes().to_vec(),
            corners: code.corners.iter().map(|&(x, y)| Point { x, y }).collect(),
            version: code.version(),
            mask: code.mask(),
            error_correction_level,
            structured_append: code.structured_append().map(|part| StructuredAppend {
                index: part.index,
                total: part.total,
                parity: part.parity,
            }),
            fnc1: code.fnc1().map(|fnc1| match fnc1 {
                scan::decoder::Fnc1::Gs1 => Fnc1::Gs1,
                scan::decoder::Fnc1::Aim(application_indicator) => Fnc1::Aim {
                    application_indicator,
                },
            }),
            segments: code
                .decoded
                .segments
                .iter()
                .filter_map(ScannedSegment::new)
                .collect(),
            modules: ModuleGrid::new(&code.decoded),
        }
    }
}

fn scanned(codes: Result<Vec<scan::Code>, String>) -> Result<Vec<ScannedCode>, OqrError> {
    Ok(codes
        .map_err(OqrError::Scan)?
        .into_iter()
        .map(ScannedCode::from)
        .collect())
}

/// How hard the scanner works on difficult, distorted, or empty frames.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, uniffi::Enum)]
pub enum Effort {
    /// Fast mode for live camera feeds and high-throughput scanning.
    Low,
    /// Near-maximum accuracy while skipping empty-frame full-frame sweeps and
    /// per-channel RGB re-scans.
    Medium,
    /// Maximum recall with every recovery pass enabled. This is the default.
    #[default]
    High,
}

impl From<Effort> for scan::Effort {
    fn from(effort: Effort) -> Self {
        match effort {
            Effort::Low => Self::Low,
            Effort::Medium => Self::Medium,
            Effort::High => Self::High,
        }
    }
}

/// Settings for a single scan call. Every field has a default, so only the
/// ones that differ need to be given.
#[derive(Debug, Clone, Default, uniffi::Record)]
pub struct ScanOptions {
    /// How hard the scanner works before giving up on a frame. Left out, it
    /// is `High`.
    #[uniffi(default = None)]
    pub effort: Option<Effort>,
}

impl ScanOptions {
    fn into_core(self) -> scan::ScanOptions {
        scan::ScanOptions {
            effort: self.effort.unwrap_or(Effort::High).into(),
        }
    }
}

/// Finds and reads the QR codes in images. Loading the networks takes a
/// moment, so make one scanner and reuse it for every frame. It can be
/// shared between threads.
#[derive(uniffi::Object)]
pub struct Scanner {
    inner: scan::Scanner,
}

#[uniffi::export]
impl Scanner {
    #[uniffi::constructor]
    pub fn new() -> Result<Arc<Self>, OqrError> {
        let inner = scan::Scanner::load().map_err(OqrError::ModelLoad)?;
        Ok(Arc::new(Self { inner }))
    }

    /// Scans an image of 4 bytes a pixel, red, green, blue then alpha, with
    /// rows packed one after another. Alpha is ignored.
    #[uniffi::method(default(options))]
    pub fn scan_rgba(
        &self,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        options: ScanOptions,
    ) -> Result<Vec<ScannedCode>, OqrError> {
        let (width, height) = (width as usize, height as usize);
        let expected = width
            .checked_mul(height)
            .and_then(|pixels| pixels.checked_mul(4));
        if width == 0 || height == 0 || expected != Some(pixels.len()) {
            return Err(OqrError::InvalidArgument(format!(
                "A {width} by {height} RGBA image is {} bytes, not {}",
                expected.map_or("too many".to_owned(), |bytes| bytes.to_string()),
                pixels.len()
            )));
        }
        let opts = options.into_core();
        scanned(self.inner.scan_rgba_with(&pixels, width, height, &opts))
    }

    /// Scans an image of 1 byte a pixel, such as the Y plane of a camera
    /// frame. Each row starts `row_stride` bytes after the one before it,
    /// which is `width` when rows have no padding. The last row may stop
    /// after its `width` pixels.
    #[uniffi::method(default(options))]
    pub fn scan_gray(
        &self,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        row_stride: u32,
        options: ScanOptions,
    ) -> Result<Vec<ScannedCode>, OqrError> {
        let (width, height, row_stride) = (width as usize, height as usize, row_stride as usize);
        if width == 0 || height == 0 {
            return Err(OqrError::InvalidArgument(format!(
                "The image is {width} by {height} pixels"
            )));
        }
        if row_stride < width {
            return Err(OqrError::InvalidArgument(format!(
                "The row stride {row_stride} is shorter than the width {width}"
            )));
        }
        let needed = row_stride
            .checked_mul(height - 1)
            .and_then(|bytes| bytes.checked_add(width));
        if needed.is_none_or(|needed| pixels.len() < needed) {
            return Err(OqrError::InvalidArgument(format!(
                "A {width} by {height} grayscale image with row stride {row_stride} needs {} bytes, not {}",
                needed.map_or("too many".to_owned(), |bytes| bytes.to_string()),
                pixels.len()
            )));
        }
        let opts = options.into_core();
        scanned(if row_stride == width {
            self.inner
                .scan_gray_with(&pixels[..width * height], width, height, &opts)
        } else {
            self.inner
                .scan_gray_strided_with(&pixels, width, height, row_stride, &opts)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(qr_code: &QrCode, size: u32) -> Vec<u8> {
        qr_code.inner.to_pixmap(Some(size)).data().to_vec()
    }

    fn gray(rgba: &[u8]) -> Vec<u8> {
        rgba.chunks_exact(4).map(|pixel| pixel[0]).collect()
    }

    #[test]
    fn text_round_trips_through_rgba() {
        let qr_code = QrCode::new("hello from oqr".into(), QrOptions::default()).unwrap();
        assert_eq!(qr_code.version(), 1);
        assert_eq!(qr_code.module_count(), 21);
        assert!(qr_code.mask_pattern() < 8);
        assert!(qr_code.svg().starts_with("<svg"));

        let scanner = Scanner::new().unwrap();
        let codes = scanner
            .scan_rgba(rgba(&qr_code, 400), 400, 400, ScanOptions::default())
            .unwrap();
        assert_eq!(codes.len(), 1);
        let code = &codes[0];
        assert_eq!(code.text, "hello from oqr");
        assert_eq!(code.bytes, b"hello from oqr");
        assert_eq!(code.corners.len(), 4);
        assert_eq!(code.version, qr_code.version());
        assert_eq!(code.mask, qr_code.mask_pattern());
        assert_eq!(
            code.error_correction_level,
            qr_code.error_correction_level()
        );
        assert_eq!(code.structured_append, None);
    }

    #[test]
    fn scanned_codes_carry_their_metadata() {
        let qr_code = QrCode::from_json(
            r#"{"data": {"segments": [{"numeric": "0109506000134352"}, {"text": "hello"}]}, "fnc1": "gs1", "style": {"base": "square"}}"#
                .into(),
            None,
        )
        .unwrap();
        let scanner = Scanner::new().unwrap();
        let codes = scanner
            .scan_rgba(rgba(&qr_code, 400), 400, 400, ScanOptions::default())
            .unwrap();
        let code = &codes[0];
        assert_eq!(code.fnc1, Some(Fnc1::Gs1));

        let modes: Vec<_> = code.segments.iter().map(|segment| segment.mode).collect();
        assert_eq!(
            modes,
            [
                SegmentMode::Fnc1FirstPosition,
                SegmentMode::Numeric,
                SegmentMode::Byte
            ]
        );
        assert_eq!(code.segments[1].text, "0109506000134352");
        assert_eq!(code.segments[2].text, "hello");
        assert_eq!(code.segments[0].start_bit, 0);
        for pair in code.segments.windows(2) {
            assert_eq!(pair[0].end_bit, pair[1].start_bit);
        }

        let modules = &code.modules;
        let last = modules.dimension() - 1;
        assert_eq!(modules.dimension(), qr_code.module_count());
        // A corner of a finder, and the ring of light modules inside it
        assert!(modules.is_dark(0, 0).unwrap());
        assert!(!modules.is_dark(1, 1).unwrap());
        assert_eq!(modules.role(0, 0).unwrap(), ModuleRole::Finder);
        assert_eq!(modules.role(10, 6).unwrap(), ModuleRole::Timing);
        assert_eq!(modules.role(8, last - 7).unwrap(), ModuleRole::DarkModule);
        // The data starts in the bottom right corner
        assert_eq!(
            modules.role(last, last).unwrap(),
            ModuleRole::Segment { index: 0 }
        );
        assert_eq!(
            modules.packed_bits().len(),
            usize::from(modules.dimension()).pow(2).div_ceil(8)
        );
        assert!(modules.is_dark(last + 1, 0).is_err());
        assert!(modules.role(0, last + 1).is_err());

        let aim = QrCode::from_json(
            r#"{"data": {"text": "hello"}, "fnc1": {"aim": 37}}"#.into(),
            None,
        );
        let codes = scanner
            .scan_rgba(rgba(&aim.unwrap(), 400), 400, 400, ScanOptions::default())
            .unwrap();
        assert_eq!(
            codes[0].fnc1,
            Some(Fnc1::Aim {
                application_indicator: 37
            })
        );
        assert_eq!(codes[0].segments[0].application_indicator, Some(37));
    }

    #[test]
    fn generated_codes_describe_themselves() {
        let qr_code = QrCode::new("0123456789012345 hello".into(), QrOptions::default()).unwrap();
        let segments = qr_code.segments();
        let modes: Vec<_> = segments.iter().map(|segment| segment.mode).collect();
        assert_eq!(
            modes,
            [EncodedSegmentMode::Numeric, EncodedSegmentMode::Byte]
        );
        assert_eq!(segments[0].text, "0123456789012345");
        assert_eq!(segments[1].text, " hello");
        // 4 bits of mode, 10 of count, then 5 groups of 3 digits and 1 digit
        assert_eq!(segments[0].bit_count, 4 + 10 + 5 * 10 + 4);
        // The rounded style has 1.5 modules of padding on every side
        assert_eq!(qr_code.svg_size(), f32::from(qr_code.module_count()) + 3.0);

        let png = square_png("hello".into(), 3).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let side = u32::from_be_bytes(png[16..20].try_into().unwrap());
        assert_eq!(side, (21 + 2 * 4) * 3);
        assert!(matches!(
            square_png("hello".into(), 0),
            Err(OqrError::InvalidArgument(_))
        ));
    }

    #[test]
    fn options_reach_the_encoder() {
        let qr_code = QrCode::new(
            "https://example.com/menu".into(),
            QrOptions {
                error_correction_level: Some(ErrorCorrectionLevel::High),
                auto_upgrade_error_correction_level: false,
                min_version: 5,
                mask_pattern: Some(3),
                auto_capitalize_domain: false,
                style: Some(Style::Rounded),
                background_padding: Some(4.0),
                ..QrOptions::default()
            },
        )
        .unwrap();
        assert_eq!(qr_code.version(), 5);
        assert_eq!(qr_code.error_correction_level(), ErrorCorrectionLevel::High);
        assert_eq!(qr_code.mask_pattern(), 3);

        let scanner = Scanner::new().unwrap();
        let codes = scanner
            .scan_rgba(rgba(&qr_code, 600), 600, 600, ScanOptions::default())
            .unwrap();
        assert_eq!(codes[0].text, "https://example.com/menu");
        for effort in [Effort::Low, Effort::Medium, Effort::High] {
            let codes = scanner
                .scan_rgba(
                    rgba(&qr_code, 600),
                    600,
                    600,
                    ScanOptions {
                        effort: Some(effort),
                    },
                )
                .unwrap();
            assert_eq!(codes[0].text, "https://example.com/menu");
        }
    }

    #[test]
    fn bytes_round_trip_through_strided_gray() {
        let message = vec![0x00, 0xff, 0x80, 0x7f, 0x1d];
        let qr_code = QrCode::from_bytes(message.clone(), QrOptions::default()).unwrap();
        let (width, height, row_stride) = (300, 300, 320);
        let packed = gray(&rgba(&qr_code, width as u32));
        let mut padded = Vec::new();
        for row in packed.chunks_exact(width) {
            padded.extend_from_slice(row);
            padded.resize(padded.len() + row_stride - width, 0);
        }
        // The last row of a camera plane often stops at its last pixel
        padded.truncate(row_stride * (height - 1) + width);

        let scanner = Scanner::new().unwrap();
        let from_padded = scanner
            .scan_gray(
                padded,
                width as u32,
                height as u32,
                row_stride as u32,
                ScanOptions::default(),
            )
            .unwrap();
        assert_eq!(from_padded[0].bytes, message);
        let from_packed = scanner
            .scan_gray(
                packed,
                width as u32,
                height as u32,
                width as u32,
                ScanOptions {
                    effort: Some(Effort::Low),
                },
            )
            .unwrap();
        assert_eq!(from_packed[0].bytes, message);
    }

    #[test]
    fn json_input_reaches_every_option() {
        let qr_code = QrCode::from_json(
            r##"{
                "data": {"segments": [{"numeric": "0123456789"}]},
                "encoding": {"errorCorrectionLevel": "quartile", "autoUpgradeErrorCorrectionLevel": false},
                "style": {"base": "square", "backgroundPadding": 2, "modules": {"color": "#1d4ed8"}}
            }"##
            .into(),
            None,
        )
        .unwrap();
        assert_eq!(
            qr_code.error_correction_level(),
            ErrorCorrectionLevel::Quartile
        );
        assert!(qr_code.svg().to_lowercase().contains("1d4ed8"));

        let png = qr_code.png(256).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn sequence_round_trips() {
        let message =
            "A message long enough to be worth splitting over several QR codes. ".repeat(4);
        let sequence = QrCodeSequence::new(message.clone(), 3, QrOptions::default()).unwrap();
        let symbols = sequence.symbols();
        assert_eq!(symbols.len(), 3);

        let scanner = Scanner::new().unwrap();
        let mut text = String::new();
        for (index, symbol) in symbols.iter().enumerate() {
            assert_eq!(symbol.version(), symbols[0].version());
            let codes = scanner
                .scan_rgba(rgba(symbol, 500), 500, 500, ScanOptions::default())
                .unwrap();
            assert_eq!(
                codes[0].structured_append,
                Some(StructuredAppend {
                    index: index as u8,
                    total: 3,
                    parity: sequence.parity(),
                })
            );
            text += &codes[0].text;
        }
        assert_eq!(text, message);
        assert_eq!(
            sequence.parity(),
            message.bytes().fold(0, |parity, byte| parity ^ byte)
        );

        let from_bytes = QrCodeSequence::from_bytes(vec![7; 40], 2, QrOptions::default()).unwrap();
        assert_eq!(from_bytes.symbols().len(), 2);
        let from_json =
            QrCodeSequence::from_json(r#"{"data": {"text": "hello there"}}"#.into(), 2, None);
        assert_eq!(from_json.unwrap().symbols().len(), 2);

        let count =
            |symbol_count| QrCodeSequence::new("hello".into(), symbol_count, QrOptions::default());
        assert!(matches!(count(0), Err(OqrError::InvalidArgument(_))));
        assert!(matches!(count(17), Err(OqrError::InvalidArgument(_))));
        assert!(matches!(count(6), Err(OqrError::Generate(_))));
    }

    const LOGO_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><circle cx="20" cy="20" r="20" fill="#1d4ed8"/></svg>"##;

    /// The alpha channel of `LOGO_SVG` at 40 by 40 pixels.
    fn logo_alpha() -> Vec<u8> {
        (0..40 * 40)
            .map(|pixel| {
                let (x, y) = ((pixel % 40) as f32 - 19.5, (pixel / 40) as f32 - 19.5);
                if x * x + y * y <= 400.0 { 255 } else { 0 }
            })
            .collect()
    }

    #[test]
    fn center_image_is_drawn_and_the_code_still_scans() {
        let logo = CenterImage::from_svg(LOGO_SVG.into(), logo_alpha(), 40, 40).unwrap();
        let text = "https://example.com/a-menu-with-a-logo-in-the-middle";
        let options = || QrOptions {
            error_correction_level: Some(ErrorCorrectionLevel::High),
            auto_capitalize_domain: false,
            ..QrOptions::default()
        };
        let plain = QrCode::new(text.into(), options()).unwrap();
        let qr_code = QrCode::new(
            text.into(),
            QrOptions {
                image: Some(logo.clone()),
                ..options()
            },
        )
        .unwrap();
        assert!(qr_code.svg().contains("1d4ed8"));
        assert!(!plain.svg().contains("1d4ed8"));

        let scanner = Scanner::new().unwrap();
        let codes = scanner
            .scan_rgba(rgba(&qr_code, 600), 600, 600, ScanOptions::default())
            .unwrap();
        assert_eq!(codes[0].text, text);

        let input_json = format!(
            r#"{{"data": {{"text": "{text}"}}, "encoding": {{"errorCorrectionLevel": "high"}}}}"#
        );
        let from_json = QrCode::from_json(input_json.clone(), Some(logo.clone())).unwrap();
        assert!(from_json.svg().contains("1d4ed8"));
        let fraction = probe_image_size(input_json.clone(), from_json.version(), logo.clone());
        let fraction = fraction.unwrap();
        assert!(fraction > 0.0 && fraction <= 1.0, "{fraction}");
        assert!(matches!(
            probe_image_size(input_json, 41, logo.clone()),
            Err(OqrError::InvalidArgument(_))
        ));

        let sequence = QrCodeSequence::new(
            text.repeat(3),
            2,
            QrOptions {
                image: Some(logo.clone()),
                ..options()
            },
        )
        .unwrap();
        assert!(
            sequence
                .symbols()
                .iter()
                .all(|symbol| symbol.svg().contains("1d4ed8"))
        );

        let by_url = CenterImage::from_url("https://example.com/logo.png".into(), 40, 40, None);
        let linked = QrCode::new(
            text.into(),
            QrOptions {
                image: Some(by_url.unwrap()),
                max_image_size: 0.2,
                ..options()
            },
        )
        .unwrap();
        assert!(linked.svg().contains("https://example.com/logo.png"));

        let invalid = |result: Result<Arc<CenterImage>, OqrError>| {
            matches!(result, Err(OqrError::InvalidArgument(_)))
        };
        assert!(invalid(CenterImage::from_svg(
            LOGO_SVG.into(),
            vec![255; 10],
            40,
            40
        )));
        assert!(invalid(CenterImage::from_url(
            "logo.png".into(),
            0,
            40,
            None
        )));
        assert!(matches!(
            QrCode::new(
                text.into(),
                QrOptions {
                    image: Some(logo),
                    image_margin: 0.8,
                    ..options()
                },
            ),
            Err(OqrError::InvalidArgument(_))
        ));
    }

    #[test]
    fn bad_arguments_are_errors() {
        let invalid = |result: Result<Arc<QrCode>, OqrError>| {
            matches!(result, Err(OqrError::InvalidArgument(_)))
        };
        let with = |options: QrOptions| QrCode::new("hi".into(), options);
        assert!(invalid(with(QrOptions {
            min_version: 41,
            ..QrOptions::default()
        })));
        assert!(invalid(with(QrOptions {
            mask_pattern: Some(8),
            ..QrOptions::default()
        })));
        assert!(invalid(with(QrOptions {
            background_padding: Some(f32::NAN),
            ..QrOptions::default()
        })));
        assert!(invalid(QrCode::from_json("{}".into(), None)));
        assert!(matches!(
            QrCode::from_bytes(vec![0; 3000], QrOptions::default()),
            Err(OqrError::Generate(_))
        ));

        let qr_code = with(QrOptions::default()).unwrap();
        assert!(qr_code.png(0).is_err());
        assert!(qr_code.png(MAX_PNG_SIZE + 1).is_err());
    }

    #[test]
    fn short_buffers_are_errors() {
        let scanner = Scanner::new().unwrap();
        let invalid = |result: Result<Vec<ScannedCode>, OqrError>| {
            matches!(result, Err(OqrError::InvalidArgument(_)))
        };
        let opts = ScanOptions::default();
        assert!(invalid(scanner.scan_rgba(vec![0; 399], 10, 10, opts.clone())));
        assert!(invalid(scanner.scan_rgba(vec![], 0, 0, opts.clone())));
        assert!(invalid(scanner.scan_gray(vec![0; 99], 10, 10, 10, opts.clone())));
        assert!(invalid(scanner.scan_gray(vec![0; 100], 10, 10, 9, opts.clone())));
        assert!(invalid(scanner.scan_gray(vec![0; 117], 10, 10, 12, opts.clone())));
        assert!(invalid(scanner.scan_gray(vec![0; 100], 10, 10, 0, opts.clone())));
        assert!(invalid(scanner.scan_gray(vec![0; 16], 0, 4, 4, opts.clone())));
        assert!(invalid(scanner.scan_gray(
            vec![0; 16],
            u32::MAX,
            u32::MAX,
            u32::MAX,
            opts.clone(),
        )));
        assert!(
            scanner
                .scan_gray(vec![0; 118], 10, 10, 12, opts)
                .unwrap()
                .is_empty()
        );
    }
}
