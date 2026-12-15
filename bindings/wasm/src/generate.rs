use oqr::generate::{
    self, ErrorCorrectionLevel, GenerateQrCodeInput, HumanReadableSegment, ImageData, MaskPattern,
    ResultRects, SegmentKind, StructuredAppend, Version,
};
use serde::{Deserialize, Serialize, Serializer};
use tsify::Tsify;
use wasm_bindgen::prelude::*;

/// The image in the middle of a code: either a `url` the SVG links to or
/// `svg` markup that is inlined into it.
#[derive(Tsify, Deserialize)]
#[tsify(from_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    #[tsify(optional)]
    url: Option<String>,
    #[tsify(optional)]
    svg: Option<String>,
    width: u16,
    height: u16,
}

impl Image {
    /// `alpha` is the alpha channel of the image, one byte per pixel, which
    /// decides the modules the image hides.
    fn into_data(self, alpha: Option<Vec<u8>>) -> Result<ImageData, String> {
        let Self {
            url,
            svg,
            width,
            height,
        } = self;
        if let Some(alpha) = &alpha
            && alpha.len() != usize::from(width) * usize::from(height)
        {
            return Err(format!(
                "The alpha channel of a {width} by {height} image is {} bytes, not {}",
                usize::from(width) * usize::from(height),
                alpha.len()
            ));
        }
        match (url, svg, alpha) {
            (Some(url), None, alpha) => Ok(ImageData::new(&url, alpha.as_deref(), width, height)),
            (None, Some(svg), Some(alpha)) => Ok(ImageData::new_svg(&svg, &alpha, width, height)),
            (None, Some(_), None) => Err("An SVG image needs its alpha channel".to_owned()),
            _ => Err("An image has either a url or svg".to_owned()),
        }
    }
}

fn image_data(image: Option<Image>, alpha: Option<Vec<u8>>) -> Result<Option<ImageData>, String> {
    image.map(|image| image.into_data(alpha)).transpose()
}

/// The modules of a code, one byte each, row by row: the module in column
/// `x` of row `y` is `data[y * dimension + x]`, 1 when dark and 0 when
/// light.
#[derive(Tsify, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitMatrix {
    /// Number of modules along one side.
    dimension: u8,
    #[tsify(type = "Uint8Array")]
    #[serde(serialize_with = "serialize_typed_array")]
    data: Vec<u8>,
}

/// One stretch of the data of a code.
#[derive(Tsify, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodedSegment {
    mode: SegmentKind,
    /// The text of a data segment (bytes that are not UTF-8 show as U+FFFD),
    /// the assignment number of an ECI, the application indicator of an AIM
    /// FNC1, or the position of a structured append symbol.
    text: String,
    /// How many bits the segment takes, with its mode indicator and
    /// character count.
    bit_count: u16,
}

impl From<&HumanReadableSegment> for EncodedSegment {
    fn from(segment: &HumanReadableSegment) -> Self {
        Self {
            mode: segment.mode(),
            text: segment.data().to_owned(),
            bit_count: segment.bit_size(),
        }
    }
}

/// How a code was encoded and where its parts sit in the SVG.
#[derive(Tsify, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeDetails {
    segments: Vec<EncodedSegment>,
    /// Width and height of the SVG in its own units, where a module is 1.
    svg_size: f32,
    /// How many modules each part of the code takes.
    #[tsify(type = "[Extract<SourceExternal, string> | `segment_${number}`, number][]")]
    statistics: Vec<(String, u16)>,
    /// Where every finder, alignment pattern, module and image sits in the
    /// SVG, for drawing over or around them.
    rects: ResultRects,
}

/// One generated QR code.
#[derive(Tsify, Serialize)]
#[tsify(into_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct QrCode {
    /// The code as an SVG document in which one module is one unit.
    svg: String,
    /// The code as plain modules, without the styling, the padding or the
    /// image.
    bit_matrix: BitMatrix,
    version: Version,
    error_correction_level: ErrorCorrectionLevel,
    mask_pattern: MaskPattern,
    /// Set when the code is one part of a message split over several codes.
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    structured_append: Option<StructuredAppend>,
    /// Only when the call asked for details.
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<QrCodeDetails>,
}

impl QrCode {
    fn new(
        qr_code: &generate::QrCode,
        structured_append: Option<StructuredAppend>,
        details: bool,
    ) -> Self {
        let modules = qr_code.modules();
        Self {
            svg: qr_code.svg().to_owned(),
            bit_matrix: BitMatrix {
                dimension: modules.size(),
                data: (0..modules.size())
                    .flat_map(|y| (0..modules.size()).map(move |x| (x, y)))
                    .map(|(x, y)| u8::from(modules.get(x, y)))
                    .collect(),
            },
            version: qr_code.version(),
            error_correction_level: qr_code.error_correction_level(),
            mask_pattern: qr_code.mask_pattern(),
            structured_append,
            details: details.then(|| QrCodeDetails {
                segments: qr_code.segments().iter().map(Into::into).collect(),
                svg_size: qr_code.svg_size(),
                statistics: qr_code.statistics().to_vec(),
                rects: qr_code.rects().clone(),
            }),
        }
    }
}

/// The codes of a sequence. Tsify cannot return a bare `Vec` of them.
#[derive(Tsify, Serialize)]
#[tsify(into_wasm_abi)]
pub struct QrCodes(Vec<QrCode>);

/// serde-wasm-bindgen turns a byte buffer into a `Uint8Array` only when it
/// is serialized as bytes; a plain `Vec<u8>` becomes an array of numbers.
fn serialize_typed_array<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

/// Generates one code. `image` and its `alpha` channel go in the middle of
/// it when the input has an `image`. `details` adds how the code was encoded
/// and where its parts sit in the SVG.
#[wasm_bindgen(js_name = generateQrCode)]
pub fn generate_qr_code(
    input: GenerateQrCodeInput,
    image: Option<Image>,
    alpha: Option<Vec<u8>>,
    details: bool,
) -> Result<QrCode, String> {
    let image = image_data(image, alpha)?;
    let qr_code = generate::QrCode::new(&input, image.as_ref())?;
    Ok(QrCode::new(&qr_code, input.structured_append, details))
}

/// Splits the message of `input` over `count` QR codes (at most 16) of the
/// same version with Structured Append. `input.structuredAppend` is ignored:
/// every code gets its own.
#[wasm_bindgen(js_name = generateQrCodeSequence)]
pub fn generate_qr_code_sequence(
    input: GenerateQrCodeInput,
    count: u8,
    image: Option<Image>,
    alpha: Option<Vec<u8>>,
    details: bool,
) -> Result<QrCodes, String> {
    let image = image_data(image, alpha)?;
    let sequence = generate::QrCodeSequence::new(&input, count, image.as_ref())?;
    let codes = sequence.symbols().iter().zip(0..).map(|(code, index)| {
        let header = StructuredAppend {
            index,
            total: count,
            parity: sequence.parity(),
        };
        QrCode::new(code, Some(header), details)
    });
    Ok(QrCodes(codes.collect()))
}

/// A PNG rendering of the SVG of a code, `size` pixels wide, or at the SVG's
/// own size when left out.
#[wasm_bindgen(js_name = svgToPng)]
pub fn svg_to_png(svg: &str, size: Option<u32>) -> Vec<u8> {
    generate::qr_code::svg_to_png(svg, size)
}
