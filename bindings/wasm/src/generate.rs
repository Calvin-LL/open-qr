use oqr::generate::{
    self, ErrorCorrectionLevel, GenerateQrCodeInput, HumanReadableSegment, ImageData, MaskPattern,
    ResultRects, Version, presets,
};
use serde::{Serialize, Serializer};
use std::cell::RefCell;
use tsify::Tsify;
use wasm_bindgen::prelude::*;

thread_local! {
    /// The image drawn in the middle of codes whose input has an `image`.
    static IMAGE_DATA: RefCell<Option<ImageData>> = const { RefCell::new(None) };
}

/// Sets the center image from a URL the SVG will link to. `alpha_data` is
/// the alpha channel of the image, one byte per pixel, which decides the
/// modules the image hides.
#[wasm_bindgen(js_name = setImage)]
pub fn set_image(file_url: &str, alpha_data: &[u8], width: u16, height: u16) {
    IMAGE_DATA.set(Some(ImageData::new(
        file_url,
        Some(alpha_data),
        width,
        height,
    )));
}

/// Sets the center image from SVG markup, which is inlined into the code.
#[wasm_bindgen(js_name = setImageSvg)]
pub fn set_image_svg(svg: &str, alpha_data: &[u8], width: u16, height: u16) {
    IMAGE_DATA.set(Some(ImageData::new_svg(svg, alpha_data, width, height)));
}

#[wasm_bindgen(js_name = removeImage)]
pub fn remove_image() {
    IMAGE_DATA.set(None);
}

/// The largest image width achievable at exactly the given version, as a
/// fraction of the version's pixel size. Only the fields of the input that
/// affect scannability are used; styling that only affects looks is ignored.
/// Errors when the data does not fit in the given version.
#[wasm_bindgen(js_name = probeImageSize)]
pub fn probe_image_size(input: GenerateQrCodeInput, version: u8) -> Result<f32, String> {
    let version = Version::try_from(version).map_err(|error| error.to_string())?;
    IMAGE_DATA.with_borrow(|image_data| {
        generate::QrCode::probe_max_image_fraction(&input, version, image_data.as_ref())
    })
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

/// How a code was encoded and where its parts sit in the SVG.
#[derive(Tsify, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeDetails {
    segments: Vec<HumanReadableSegment>,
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
    /// Only when the call asked for details.
    #[tsify(optional)]
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<QrCodeDetails>,
}

impl QrCode {
    fn new(qr_code: &generate::QrCode, details: bool) -> Self {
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
            details: details.then(|| QrCodeDetails {
                segments: qr_code.segments().to_vec(),
                svg_size: qr_code.svg_size(),
                statistics: qr_code.statistics().to_vec(),
                rects: qr_code.rects().clone(),
            }),
        }
    }
}

/// The symbols of one message spread over several QR codes with Structured
/// Append, in the order readers put them back together.
#[derive(Tsify, Serialize)]
#[tsify(into_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeSequence {
    symbols: Vec<QrCode>,
    /// The byte every symbol carries to identify the message: every byte of
    /// it XORed together.
    parity: u8,
}

#[derive(Tsify, Serialize)]
#[tsify(into_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeWithPng {
    qr_code: QrCode,
    #[tsify(type = "Uint8Array")]
    #[serde(serialize_with = "serialize_typed_array")]
    png: Vec<u8>,
}

/// serde-wasm-bindgen turns a byte buffer into a `Uint8Array` only when it
/// is serialized as bytes; a plain `Vec<u8>` becomes an array of numbers.
fn serialize_typed_array<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(bytes)
}

fn generate(input: &GenerateQrCodeInput) -> Result<generate::QrCode, String> {
    IMAGE_DATA.with_borrow(|image_data| generate::QrCode::new(input, image_data.as_ref()))
}

/// Generates one code. `details` adds how it was encoded and where its
/// parts sit in the SVG.
#[wasm_bindgen(js_name = generateQrCode)]
pub fn generate_qr_code(input: GenerateQrCodeInput, details: bool) -> Result<QrCode, String> {
    Ok(QrCode::new(&generate(&input)?, details))
}

/// Splits the message of `input` over `symbol_count` QR codes (at most 16)
/// of the same version with Structured Append. `input.structuredAppend` is
/// ignored: every symbol gets its own.
#[wasm_bindgen(js_name = generateQrCodeSequence)]
pub fn generate_qr_code_sequence(
    input: GenerateQrCodeInput,
    symbol_count: u8,
    details: bool,
) -> Result<QrCodeSequence, String> {
    let sequence = IMAGE_DATA.with_borrow(|image_data| {
        generate::QrCodeSequence::new(&input, symbol_count, image_data.as_ref())
    })?;
    Ok(QrCodeSequence {
        symbols: sequence
            .symbols()
            .iter()
            .map(|symbol| QrCode::new(symbol, details))
            .collect(),
        parity: sequence.parity(),
    })
}

/// The code together with a PNG rendering `image_size` pixels wide, or at
/// the SVG's own size when left out.
#[wasm_bindgen(js_name = generateQrCodeWithPng)]
pub fn generate_qr_code_with_png(
    input: GenerateQrCodeInput,
    image_size: Option<u32>,
    details: bool,
) -> Result<QrCodeWithPng, String> {
    let qr_code = generate(&input)?;
    Ok(QrCodeWithPng {
        png: qr_code.to_png(image_size),
        qr_code: QrCode::new(&qr_code, details),
    })
}

/// A PNG rendering of the SVG of a code, `image_size` pixels wide, or at
/// the SVG's own size when left out.
#[wasm_bindgen(js_name = svgToPng)]
pub fn svg_to_png(svg: &str, image_size: Option<u32>) -> Vec<u8> {
    generate::svg_to_png(svg, image_size)
}

/// Renders `text` as a plain PNG for low resolution printers, such as
/// thermal label printers: black square modules, a 4 module quiet zone, and
/// every module exactly `module_pixels` by `module_pixels` pixels, so no
/// module edge falls between two printer dots. The image is as wide as the
/// code needs.
#[wasm_bindgen(js_name = squarePng)]
pub fn square_png(text: &str, module_pixels: u32) -> Result<Vec<u8>, String> {
    if module_pixels == 0 {
        return Err("A module must be at least 1 pixel wide".to_owned());
    }
    presets::square_png(text, module_pixels)
}
