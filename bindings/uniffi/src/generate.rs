use crate::{BitMatrix, ErrorCorrectionLevel, Fnc1, OpenQrError, SegmentMode, StructuredAppend};
use open_qr::generate::{self, Color, GenerateError, MaskPattern, Version};

impl From<GenerateError> for OpenQrError {
    fn from(error: GenerateError) -> Self {
        let message = error.to_string();
        match error {
            GenerateError::InvalidOption(_) | GenerateError::InvalidImage(_) => {
                Self::InvalidArgument(message)
            }
            _ => Self::Generate(message),
        }
    }
}

/// A ready-made style to start from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum StyleBase {
    /// Rounded finders and modules on a rounded white background with a 1.5
    /// module quiet zone: the calvin.sh QR tool's defaults.
    Rounded,
    /// Black square modules on a white background with a 4 module quiet
    /// zone.
    Square,
}

/// What to change in how one part of the code is drawn. A field left out
/// keeps the value of the base style.
#[derive(Debug, Clone, Default, PartialEq, uniffi::Record)]
pub struct ShapeStyle {
    /// A hex color: `#rgb`, `#rrggbb` or `#rrggbbaa`.
    pub color: Option<String>,
    /// The radius of every corner without one of its own, in modules.
    pub radius: Option<f32>,
    pub top_left_radius: Option<f32>,
    pub top_right_radius: Option<f32>,
    pub bottom_right_radius: Option<f32>,
    pub bottom_left_radius: Option<f32>,
    /// Turn the shape with the corner of the code it is in, so that the
    /// same corner of every finder points outward. Only the finders and the
    /// alignment patterns that are not in the middle have it.
    pub rotate: Option<bool>,
}

/// How modules that touch are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ModuleNeighborStyle {
    /// Every module by itself.
    Individual,
    /// Touching modules as one shape whose inside corners are rounded too.
    CombinedCurved,
    /// Touching modules as one shape, rounded only on its outside corners.
    CombinedFlat,
}

/// How each part of the code is drawn: a base style and what to change in
/// it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Style {
    pub base: StyleBase,
    /// The outer ring of the three finders.
    pub finder_outer: Option<ShapeStyle>,
    /// The dot in the middle of the three finders.
    pub finder_inner: Option<ShapeStyle>,
    /// The outer ring of the alignment patterns.
    pub alignment_outer: Option<ShapeStyle>,
    /// The dot in the middle of the alignment patterns.
    pub alignment_inner: Option<ShapeStyle>,
    /// The outer ring of the alignment pattern in the middle of the code.
    pub alignment_center_outer: Option<ShapeStyle>,
    /// The dot of the alignment pattern in the middle of the code.
    pub alignment_center_inner: Option<ShapeStyle>,
    pub modules: Option<ShapeStyle>,
    pub modules_neighbor_style: Option<ModuleNeighborStyle>,
    pub background: Option<ShapeStyle>,
    /// Modules of background around the code.
    pub background_padding: Option<f32>,
    /// Leave out the modules of the bottom right corner that a rounded
    /// finder would have left out had there been one.
    pub round_bottom_right: Option<bool>,
}

fn color(hex: Option<String>) -> Result<Option<Color>, GenerateError> {
    hex.map(|hex| Color::from_hex(&hex)).transpose()
}

impl TryFrom<ShapeStyle> for generate::ShapeStyleOverrides {
    type Error = GenerateError;

    fn try_from(style: ShapeStyle) -> Result<Self, GenerateError> {
        Ok(Self {
            color: color(style.color)?,
            radius: style.radius,
            top_left_radius: style.top_left_radius,
            top_right_radius: style.top_right_radius,
            bottom_right_radius: style.bottom_right_radius,
            bottom_left_radius: style.bottom_left_radius,
        })
    }
}

impl TryFrom<ShapeStyle> for generate::RotatingShapeStyleOverrides {
    type Error = GenerateError;

    fn try_from(style: ShapeStyle) -> Result<Self, GenerateError> {
        Ok(Self {
            color: color(style.color)?,
            radius: style.radius,
            top_left_radius: style.top_left_radius,
            top_right_radius: style.top_right_radius,
            bottom_right_radius: style.bottom_right_radius,
            bottom_left_radius: style.bottom_left_radius,
            rotate: style.rotate,
        })
    }
}

impl TryFrom<Style> for generate::StyleOverrides {
    type Error = GenerateError;

    fn try_from(style: Style) -> Result<Self, GenerateError> {
        let rotating = |part: Option<ShapeStyle>| part.map(TryInto::try_into).transpose();
        let shape = |part: Option<ShapeStyle>| part.map(TryInto::try_into).transpose();
        Ok(Self {
            base: match style.base {
                StyleBase::Rounded => generate::StyleBase::Rounded,
                StyleBase::Square => generate::StyleBase::Square,
            },
            finder_outer: rotating(style.finder_outer)?,
            finder_inner: rotating(style.finder_inner)?,
            alignment_outer: rotating(style.alignment_outer)?,
            alignment_inner: rotating(style.alignment_inner)?,
            alignment_center_outer: shape(style.alignment_center_outer)?,
            alignment_center_inner: shape(style.alignment_center_inner)?,
            modules: shape(style.modules)?,
            modules_neighbor_style: style.modules_neighbor_style.map(|style| match style {
                ModuleNeighborStyle::Individual => generate::ModuleNeighborStyle::Individual,
                ModuleNeighborStyle::CombinedCurved => {
                    generate::ModuleNeighborStyle::CombinedCurved
                }
                ModuleNeighborStyle::CombinedFlat => generate::ModuleNeighborStyle::CombinedFlat,
            }),
            background: shape(style.background)?,
            background_padding: style.background_padding,
            round_bottom_right: style.round_bottom_right,
        })
    }
}

/// How the SVG is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct SvgOptions {
    /// Add a transparent overlay that names every part of the code.
    pub with_overlay: bool,
    /// Write the SVG without whitespace it does not need.
    pub minify: bool,
    /// Leave out the fill and stroke of shapes drawn in the SVG defaults,
    /// black fill and no stroke.
    pub assume_default_colors: bool,
}

/// How text is split into segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Segmentation {
    /// Mix modes so the text takes as few bits as possible.
    Optimal,
    /// One segment, in the densest mode that holds every character.
    Uniform,
}

/// Whether text may use Kanji mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum KanjiMode {
    /// Kanji mode wherever it makes the code smaller.
    Auto,
    /// Japanese text as UTF-8 bytes.
    Never,
}

/// One hand-picked stretch of a message.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum InputSegment {
    Auto { text: String },
    Numeric { text: String },
    Alphanumeric { text: String },
    Kanji { text: String },
    Hanzi { text: String },
    Byte { bytes: Vec<u8> },
    Eci { assignment_number: u32 },
}

impl From<InputSegment> for generate::InputSegment {
    fn from(segment: InputSegment) -> Self {
        match segment {
            InputSegment::Auto { text } => Self::Auto(text),
            InputSegment::Numeric { text } => Self::Numeric(text),
            InputSegment::Alphanumeric { text } => Self::Alphanumeric(text),
            InputSegment::Kanji { text } => Self::Kanji(text),
            InputSegment::Hanzi { text } => Self::Hanzi(text),
            InputSegment::Byte { bytes } => Self::Byte(bytes),
            InputSegment::Eci { assignment_number } => Self::Eci(assignment_number),
        }
    }
}

/// The message of a code.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum QrData {
    Text { text: String },
    Bytes { bytes: Vec<u8> },
    Segments { segments: Vec<InputSegment> },
}

impl From<QrData> for generate::QrData {
    fn from(data: QrData) -> Self {
        match data {
            QrData::Text { text } => text.into(),
            QrData::Bytes { bytes } => bytes.into(),
            QrData::Segments { segments } => {
                Self::Segments(segments.into_iter().map(Into::into).collect())
            }
        }
    }
}

/// The alpha channel of an image, one byte a pixel, row by row.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AlphaChannel {
    pub alpha: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

/// Where the image in the middle of a code comes from.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ImageSource {
    /// SVG markup, which is copied into the code's SVG. Without `alpha` it
    /// is rendered to learn where it is opaque.
    Svg {
        svg: String,
        alpha: Option<AlphaChannel>,
    },
    /// Pixels of 4 bytes each: red, green, blue, then alpha, not
    /// premultiplied.
    Rgba {
        pixels: Vec<u8>,
        width: u16,
        height: u16,
    },
    /// An image the code's SVG links to. Without `alpha` the whole rectangle
    /// hides the modules under it.
    Url {
        url: String,
        width: u16,
        height: u16,
        alpha: Option<Vec<u8>>,
    },
}

/// An image for the middle of a code, such as a logo.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CenterImage {
    pub source: ImageSource,
    /// The widest the image may be, as a fraction of the code's width
    /// without its padding, 0 to 1.
    pub max_size: f32,
    /// Clear space on every side of the image, as a fraction of the code's
    /// width without its padding, 0 to 0.5.
    pub margin: f32,
}

impl TryFrom<CenterImage> for generate::CenterImage {
    type Error = GenerateError;

    fn try_from(image: CenterImage) -> Result<Self, GenerateError> {
        let source = match image.source {
            ImageSource::Svg { svg, alpha: None } => Self::from_svg(&svg),
            ImageSource::Svg {
                svg,
                alpha:
                    Some(AlphaChannel {
                        alpha,
                        width,
                        height,
                    }),
            } => Self::from_svg_with_alpha(&svg, &alpha, width, height),
            ImageSource::Rgba {
                pixels,
                width,
                height,
            } => Self::from_rgba(&pixels, width, height),
            ImageSource::Url {
                url,
                width,
                height,
                alpha: None,
            } => Self::from_url(&url, width, height),
            ImageSource::Url {
                url,
                width,
                height,
                alpha: Some(alpha),
            } => Self::from_url_with_alpha(&url, &alpha, width, height),
        }?;
        Ok(source.max_size(image.max_size).margin(image.margin))
    }
}

/// How to encode and draw a code.
#[derive(Debug, Clone, uniffi::Record)]
pub struct QrOptions {
    pub min_error_correction_level: ErrorCorrectionLevel,
    pub auto_upgrade_error_correction_level: bool,
    /// The smallest version to use, 1 to 40.
    pub min_version: u8,
    /// The mask pattern, 0 to 7. Left out, the one with the lowest penalty
    /// score is used.
    pub mask_pattern: Option<u8>,
    pub auto_capitalize_domain: bool,
    pub segmentation: Segmentation,
    pub auto_eci: bool,
    pub kanji_mode: KanjiMode,
    pub fnc1: Option<Fnc1>,
    /// `generate_qr_code_sequence` gives every code its own and ignores
    /// this.
    pub structured_append: Option<StructuredAppend>,
    pub style: Style,
    pub svg: SvgOptions,
    pub image: Option<CenterImage>,
}

fn builder(data: QrData, options: QrOptions) -> Result<generate::QrCodeBuilder, OpenQrError> {
    let min_version = Version::try_from(options.min_version)?;
    let mut builder = generate::QrCode::builder(data)
        .min_error_correction_level(options.min_error_correction_level.into())
        .auto_upgrade_error_correction_level(options.auto_upgrade_error_correction_level)
        .min_version(min_version)
        .auto_capitalize_domain(options.auto_capitalize_domain)
        .segmentation(match options.segmentation {
            Segmentation::Optimal => generate::Segmentation::Optimal,
            Segmentation::Uniform => generate::Segmentation::Uniform,
        })
        .auto_eci(options.auto_eci)
        .kanji_mode(match options.kanji_mode {
            KanjiMode::Auto => generate::KanjiMode::Auto,
            KanjiMode::Never => generate::KanjiMode::Never,
        })
        .style(generate::StyleOverrides::try_from(options.style)?)
        .svg_options(generate::SvgOptions {
            with_overlay: options.svg.with_overlay,
            minify: options.svg.minify,
            assume_default_colors: options.svg.assume_default_colors,
        });
    if let Some(mask_pattern) = options.mask_pattern {
        let mask_pattern = MaskPattern::try_from(mask_pattern)?;
        builder = builder.mask_pattern(mask_pattern);
    }
    if let Some(fnc1) = options.fnc1 {
        builder = builder.fnc1(fnc1.into());
    }
    if let Some(structured_append) = options.structured_append {
        builder = builder.structured_append(structured_append.into());
    }
    if let Some(image) = options.image {
        builder = builder.image(image.try_into()?);
    }
    Ok(builder)
}

/// One segment a message was encoded as.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EncodedSegment {
    pub mode: SegmentMode,
    /// The text of a data segment (bytes that are not UTF-8 show as U+FFFD),
    /// the assignment number of an ECI, the application indicator of an AIM
    /// FNC1, or the position of a structured append code, such as `1/3`.
    pub text: String,
    /// The bits the segment takes in the code, with its mode indicator and
    /// character count.
    pub bit_count: u16,
}

/// One generated QR code.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct QrCode {
    /// The code as an SVG document in which one module is one unit.
    pub svg: String,
    /// Width and height of the SVG in its own units.
    pub svg_size: f32,
    /// The code as plain modules, without the styling, the padding or the
    /// image.
    pub matrix: BitMatrix,
    /// The symbol version, 1 to 40.
    pub version: u8,
    /// The level the code ended up with.
    pub error_correction_level: ErrorCorrectionLevel,
    /// The mask pattern, 0 to 7.
    pub mask_pattern: u8,
    /// The segments the message was encoded as, in order.
    pub segments: Vec<EncodedSegment>,
}

impl From<&generate::QrCode> for QrCode {
    fn from(qr_code: &generate::QrCode) -> Self {
        Self {
            svg: qr_code.svg().to_owned(),
            svg_size: qr_code.svg_size(),
            matrix: qr_code.matrix().into(),
            version: qr_code.version().into(),
            error_correction_level: qr_code.error_correction_level().into(),
            mask_pattern: qr_code.mask_pattern().into(),
            segments: qr_code
                .segments()
                .iter()
                .map(|segment| EncodedSegment {
                    mode: segment.mode.into(),
                    text: segment.text.clone(),
                    bit_count: segment.bit_count,
                })
                .collect(),
        }
    }
}

/// One message spread over several QR codes with Structured Append.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct QrCodeSequence {
    /// The codes in the order scanners put them back together.
    pub codes: Vec<QrCode>,
    /// Every byte of the message XORed together, which every code carries.
    pub parity: u8,
}

/// Encodes `data` in the smallest code that holds it.
#[uniffi::export]
pub fn generate_qr_code(data: QrData, options: QrOptions) -> Result<QrCode, OpenQrError> {
    Ok((&builder(data, options)?.build()?).into())
}

/// Splits `data` over `count` codes, 1 to 16, of the same version.
#[uniffi::export]
pub fn generate_qr_code_sequence(
    data: QrData,
    count: u8,
    options: QrOptions,
) -> Result<QrCodeSequence, OpenQrError> {
    let sequence = builder(data, options)?.build_sequence(count)?;
    Ok(QrCodeSequence {
        codes: sequence.codes().iter().map(Into::into).collect(),
        parity: sequence.parity(),
    })
}

/// The SVG of a code as a PNG of `size` by `size` pixels, 1 to 16384.
#[uniffi::export]
pub fn svg_to_png(svg: String, size: u32) -> Result<Vec<u8>, OpenQrError> {
    Ok(generate::svg_to_png(&svg, size)?)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn text(text: &str) -> QrData {
        QrData::Text { text: text.into() }
    }

    pub fn options() -> QrOptions {
        QrOptions {
            min_error_correction_level: ErrorCorrectionLevel::Low,
            auto_upgrade_error_correction_level: true,
            min_version: 1,
            mask_pattern: None,
            auto_capitalize_domain: true,
            segmentation: Segmentation::Optimal,
            auto_eci: false,
            kanji_mode: KanjiMode::Auto,
            fnc1: None,
            structured_append: None,
            style: style(StyleBase::Rounded),
            svg: SvgOptions {
                with_overlay: false,
                minify: false,
                assume_default_colors: false,
            },
            image: None,
        }
    }

    pub fn style(base: StyleBase) -> Style {
        Style {
            base,
            finder_outer: None,
            finder_inner: None,
            alignment_outer: None,
            alignment_inner: None,
            alignment_center_outer: None,
            alignment_center_inner: None,
            modules: None,
            modules_neighbor_style: None,
            background: None,
            background_padding: None,
            round_bottom_right: None,
        }
    }

    fn is_invalid<T>(result: Result<T, OpenQrError>) -> bool {
        matches!(result, Err(OpenQrError::InvalidArgument(_)))
    }

    #[test]
    fn options_reach_the_encoder() {
        let qr_code = generate_qr_code(
            text("https://example.com/menu"),
            QrOptions {
                min_error_correction_level: ErrorCorrectionLevel::Quartile,
                auto_upgrade_error_correction_level: false,
                min_version: 5,
                mask_pattern: Some(3),
                auto_capitalize_domain: false,
                ..options()
            },
        )
        .unwrap();
        assert_eq!(qr_code.version, 5);
        assert_eq!(qr_code.matrix.size, 37);
        assert_eq!(
            qr_code.error_correction_level,
            ErrorCorrectionLevel::Quartile
        );
        assert_eq!(qr_code.mask_pattern, 3);
        // The rounded style has 1.5 modules of padding on every side
        assert_eq!(qr_code.svg_size, 37.0 + 3.0);
        let [segment] = &qr_code.segments[..] else {
            panic!("{:?}", qr_code.segments)
        };
        assert_eq!(segment.mode, SegmentMode::Byte);
        assert_eq!(segment.text, "https://example.com/menu");
        assert_eq!(segment.bit_count, 4 + 8 + 24 * 8);

        let part = QrOptions {
            structured_append: Some(StructuredAppend {
                index: 1,
                total: 3,
                parity: 9,
            }),
            ..options()
        };
        let part = generate_qr_code(text("hello"), part).unwrap();
        assert_eq!(part.segments[0].mode, SegmentMode::StructuredAppend);
    }

    #[test]
    fn styles_reach_the_svg() {
        let with = |style| generate_qr_code(text("hello"), QrOptions { style, ..options() });
        let blue = with(Style {
            modules: Some(ShapeStyle {
                color: Some("#1d4ed8".into()),
                radius: Some(0.5),
                ..ShapeStyle::default()
            }),
            finder_outer: Some(ShapeStyle {
                rotate: Some(false),
                ..ShapeStyle::default()
            }),
            background_padding: Some(2.0),
            ..style(StyleBase::Square)
        })
        .unwrap();
        assert_eq!(blue.svg_size, 21.0 + 2.0 * 2.0);
        assert!(blue.svg.to_lowercase().contains("1d4ed8"));

        assert!(is_invalid(with(Style {
            modules: Some(ShapeStyle {
                color: Some("blue".into()),
                ..ShapeStyle::default()
            }),
            ..style(StyleBase::Rounded)
        })));
        assert!(is_invalid(with(Style {
            background_padding: Some(-1.0),
            ..style(StyleBase::Rounded)
        })));
    }

    #[test]
    fn images_reach_the_svg() {
        const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><circle cx="20" cy="20" r="20" fill="#1d4ed8"/></svg>"##;
        let with = |source, margin| {
            generate_qr_code(
                text("https://example.com/menu"),
                QrOptions {
                    min_error_correction_level: ErrorCorrectionLevel::High,
                    image: Some(CenterImage {
                        source,
                        max_size: 1.0,
                        margin,
                    }),
                    ..options()
                },
            )
        };
        let svg = |alpha| ImageSource::Svg {
            svg: LOGO.into(),
            alpha,
        };
        let channel = |bytes| {
            Some(AlphaChannel {
                alpha: vec![255; bytes],
                width: 40,
                height: 40,
            })
        };
        let rgba = |bytes| ImageSource::Rgba {
            pixels: vec![255; bytes],
            width: 40,
            height: 40,
        };
        let url = |alpha| ImageSource::Url {
            url: "https://example.com/logo.png".into(),
            width: 40,
            height: 40,
            alpha,
        };
        assert!(with(svg(None), 0.05).unwrap().svg.contains("1d4ed8"));
        let given = with(svg(channel(1600)), 0.05).unwrap();
        assert!(given.svg.contains("1d4ed8"));
        let pixels = with(rgba(6400), 0.05).unwrap();
        assert!(pixels.svg.contains("data:image/png"));
        assert!(with(url(None), 0.05).unwrap().svg.contains("logo.png"));

        assert!(is_invalid(with(svg(channel(10)), 0.05)));
        assert!(is_invalid(with(rgba(10), 0.05)));
        assert!(is_invalid(with(url(Some(vec![255; 10])), 0.05)));
        assert!(is_invalid(with(svg(None), 0.8)));
    }

    #[test]
    fn errors_tell_bad_arguments_from_bad_messages() {
        let hi = |options| generate_qr_code(text("hi"), options);
        assert!(is_invalid(hi(QrOptions {
            min_version: 41,
            ..options()
        })));
        assert!(is_invalid(hi(QrOptions {
            mask_pattern: Some(8),
            ..options()
        })));
        let bytes = QrData::Bytes {
            bytes: vec![0; 3000],
        };
        assert!(matches!(
            generate_qr_code(bytes, options()),
            Err(OpenQrError::Generate(_))
        ));

        let split = |count| generate_qr_code_sequence(text("hello"), count, options());
        assert_eq!(split(2).unwrap().codes.len(), 2);
        assert!(is_invalid(split(0)));
        assert!(is_invalid(split(17)));
        assert!(matches!(split(6), Err(OpenQrError::Generate(_))));

        let svg = hi(options()).unwrap().svg;
        assert_eq!(
            svg_to_png(svg.clone(), 64).unwrap()[..8],
            *b"\x89PNG\r\n\x1a\n"
        );
        assert!(is_invalid(svg_to_png(svg, 0)));
    }
}
