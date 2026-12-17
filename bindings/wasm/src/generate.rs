use open_qr::generate::{
    self, CenterImage, EncodedSegment, ErrorCorrectionLevel, GenerateError, MaskPattern,
    QrCodeBuilder, Rects, StructuredAppend, Version,
};
use serde::{Deserialize, Serialize, Serializer};
use tsify::Tsify;
use wasm_bindgen::prelude::*;

/// The image in the middle of a code: `svg` markup, a `url` the SVG links
/// to, or pixels when it has neither.
#[derive(Tsify, Deserialize)]
#[tsify(from_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    #[tsify(optional)]
    svg: Option<String>,
    #[tsify(optional)]
    url: Option<String>,
    #[tsify(optional)]
    width: Option<u16>,
    #[tsify(optional)]
    height: Option<u16>,
    #[tsify(optional)]
    max_size: Option<f32>,
    #[tsify(optional)]
    margin: Option<f32>,
}

impl Image {
    /// `bytes` is the alpha channel of an SVG or a linked image, one byte a
    /// pixel, or the RGBA pixels of an image that is neither.
    fn into_center_image(self, bytes: Option<Vec<u8>>) -> Result<CenterImage, GenerateError> {
        let size = || {
            self.width.zip(self.height).ok_or_else(|| {
                GenerateError::InvalidImage("The image needs its width and height".to_owned())
            })
        };
        let mut image = match (&self.svg, &self.url, bytes) {
            (Some(svg), None, None) => CenterImage::from_svg(svg),
            (Some(svg), None, Some(alpha)) => {
                let (width, height) = size()?;
                CenterImage::from_svg_with_alpha(svg, &alpha, width, height)
            }
            (None, Some(url), None) => {
                let (width, height) = size()?;
                CenterImage::from_url(url, width, height)
            }
            (None, Some(url), Some(alpha)) => {
                let (width, height) = size()?;
                CenterImage::from_url_with_alpha(url, &alpha, width, height)
            }
            (None, None, Some(rgba)) => {
                let (width, height) = size()?;
                CenterImage::from_rgba(&rgba, width, height)
            }
            _ => Err(GenerateError::InvalidImage(
                "An image has one of svg, url or pixels".to_owned(),
            )),
        }?;
        if let Some(max_size) = self.max_size {
            image = image.max_size(max_size);
        }
        if let Some(margin) = self.margin {
            image = image.margin(margin);
        }
        Ok(image)
    }
}

/// The modules of a code, one byte each, row by row: the module in column
/// `x` of row `y` is `data[y * size + x]`, 1 when dark and 0 when light.
#[derive(Tsify, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitMatrix {
    /// Number of modules along one side.
    size: u8,
    #[tsify(type = "Uint8Array")]
    #[serde(serialize_with = "serialize_typed_array")]
    data: Vec<u8>,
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
    rects: Rects,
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
    matrix: BitMatrix,
    version: Version,
    /// The level the code ended up with, which is higher than the one asked
    /// for when the version had room to spare.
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
    fn new(qr_code: &generate::QrCode, details: bool) -> Self {
        let matrix = qr_code.matrix();
        Self {
            svg: qr_code.svg().to_owned(),
            matrix: BitMatrix {
                size: matrix.size(),
                data: matrix.rows().flatten().map(u8::from).collect(),
            },
            version: qr_code.version(),
            error_correction_level: qr_code.error_correction_level(),
            mask_pattern: qr_code.mask_pattern(),
            structured_append: qr_code.structured_append(),
            details: details.then(|| QrCodeDetails {
                segments: qr_code.segments().to_vec(),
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

fn with_image(
    builder: QrCodeBuilder,
    image: Option<Image>,
    image_bytes: Option<Vec<u8>>,
) -> Result<QrCodeBuilder, GenerateError> {
    Ok(match image {
        Some(image) => builder.image(image.into_center_image(image_bytes)?),
        None => builder,
    })
}

/// Generates one code. `image_bytes` is what `Image::into_center_image`
/// takes. `details` adds how the code was encoded and where its parts sit in
/// the SVG.
#[wasm_bindgen(js_name = generateQrCode)]
pub fn generate_qr_code(
    builder: QrCodeBuilder,
    image: Option<Image>,
    image_bytes: Option<Vec<u8>>,
    details: bool,
) -> Result<QrCode, JsError> {
    let qr_code = with_image(builder, image, image_bytes)?.build()?;
    Ok(QrCode::new(&qr_code, details))
}

/// Splits the message over `count` QR codes (at most 16) of the same version
/// with Structured Append.
#[wasm_bindgen(js_name = generateQrCodeSequence)]
pub fn generate_qr_code_sequence(
    builder: QrCodeBuilder,
    count: u8,
    image: Option<Image>,
    image_bytes: Option<Vec<u8>>,
    details: bool,
) -> Result<QrCodes, JsError> {
    let sequence = with_image(builder, image, image_bytes)?.build_sequence(count)?;
    let codes = sequence.codes().iter();
    Ok(QrCodes(
        codes.map(|code| QrCode::new(code, details)).collect(),
    ))
}

/// The SVG of a code as a PNG of `size` by `size` pixels.
#[wasm_bindgen(js_name = svgToPng)]
pub fn svg_to_png(svg: &str, size: u32) -> Result<Vec<u8>, JsError> {
    Ok(generate::svg_to_png(svg, size)?)
}
