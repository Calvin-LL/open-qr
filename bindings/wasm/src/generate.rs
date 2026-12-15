use oqr::generate::{GenerateQrCodeInput, ImageData, QrCode, QrCodeSequence, Version, presets};
use serde::{Deserialize, Serialize};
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
        QrCode::probe_max_image_fraction(&input, version, image_data.as_ref())
    })
}

#[wasm_bindgen(js_name = generateQrCode)]
pub fn generate_qr_code(input: GenerateQrCodeInput) -> Result<QrCode, String> {
    IMAGE_DATA.with_borrow(|image_data| QrCode::new(&input, image_data.as_ref()))
}

/// Splits the message of `input` over `symbol_count` QR codes (at most 16)
/// of the same version with Structured Append. `input.structuredAppend` is
/// ignored: every symbol gets its own.
#[wasm_bindgen(js_name = generateQrCodeSequence)]
pub fn generate_qr_code_sequence(
    input: GenerateQrCodeInput,
    symbol_count: u8,
) -> Result<QrCodeSequence, String> {
    IMAGE_DATA
        .with_borrow(|image_data| QrCodeSequence::new(&input, symbol_count, image_data.as_ref()))
}

#[derive(Tsify, Serialize, Deserialize)]
#[tsify(into_wasm_abi)]
#[serde(rename_all = "camelCase")]
pub struct QrCodeWithPng {
    qr_code: QrCode,
    #[tsify(type = "Uint8Array")]
    #[serde(with = "serde_bytes_as_typed_array")]
    png: Vec<u8>,
}

/// serde-wasm-bindgen turns a byte buffer into a `Uint8Array` only when it
/// is serialized as bytes; a plain `Vec<u8>` becomes an array of numbers.
mod serde_bytes_as_typed_array {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bytes(bytes)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<u8>, D::Error> {
        Vec::<u8>::deserialize(deserializer)
    }
}

/// The code together with a PNG rendering `image_size` pixels wide, or at
/// the SVG's own size when left out.
#[wasm_bindgen(js_name = generateQrCodeWithPng)]
pub fn generate_qr_code_with_png(
    input: GenerateQrCodeInput,
    image_size: Option<u32>,
) -> Result<QrCodeWithPng, String> {
    let qr_code = generate_qr_code(input)?;
    let png = qr_code.to_png(image_size);
    Ok(QrCodeWithPng { qr_code, png })
}

/// A PNG rendering of a code that was already generated, such as a symbol
/// of a sequence, `image_size` pixels wide, or at the SVG's own size when
/// left out.
#[wasm_bindgen(js_name = qrCodeToPng)]
pub fn qr_code_to_png(qr_code: QrCode, image_size: Option<u32>) -> Vec<u8> {
    qr_code.to_png(image_size)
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
