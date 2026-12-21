use open_qr::generate;
use wasm_bindgen::prelude::*;

/// Where an SVG image is opaque: its alpha channel, one byte a pixel, row by
/// row.
#[wasm_bindgen(getter_with_clone)]
pub struct SvgAlpha {
    pub data: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

/// The SVG of a code as a PNG of `size` by `size` pixels.
#[wasm_bindgen(js_name = svgToPng)]
pub fn svg_to_png(svg: &str, size: u32) -> Result<Vec<u8>, JsError> {
    Ok(generate::svg_to_png(svg, size)?)
}

/// Renders an SVG image to learn where it is opaque.
#[wasm_bindgen(js_name = svgAlpha)]
pub fn svg_alpha(svg: &str) -> Result<SvgAlpha, JsError> {
    let (data, width, height) = generate::svg_alpha(svg)?;
    Ok(SvgAlpha {
        data,
        width,
        height,
    })
}
