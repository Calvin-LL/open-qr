//! Drawing SVG as pixels: the PNG of a code, and where an SVG image is
//! opaque. The bindings call these on plain SVG text, because their codes
//! are plain values without methods.

use crate::generate::{GenerateError, QrCode};

/// Pixels along the longer side of the rendering that says which parts of an
/// SVG image are opaque.
const SVG_ALPHA_SIZE: f32 = 256.0;

fn render_svg(svg: &str, size: u32) -> Result<tiny_skia::Pixmap, GenerateError> {
    let max = QrCode::MAX_IMAGE_SIZE;
    if !(1..=max).contains(&size) {
        return Err(GenerateError::InvalidOption(format!(
            "The image size must be 1 to {max} pixels, not {size}"
        )));
    }
    let tree =
        usvg::Tree::from_data(svg.as_bytes(), &usvg::Options::default()).map_err(|error| {
            GenerateError::InvalidImage(format!("The SVG cannot be drawn: {error}"))
        })?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or_else(|| {
        GenerateError::InvalidOption(format!("{size} pixels do not fit in memory"))
    })?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

/// A PNG of the SVG of a code (`QrCode::svg`), `size` pixels wide and high.
pub fn svg_to_png(svg: &str, size: u32) -> Result<Vec<u8>, GenerateError> {
    render_svg(svg, size)?.encode_png().map_err(|error| {
        GenerateError::InvalidOption(format!("The PNG cannot be written: {error}"))
    })
}

/// The SVG of a code as `size` by `size` pixels of 4 bytes each: red, green,
/// blue, then alpha, not premultiplied.
pub(crate) fn svg_to_rgba(svg: &str, size: u32) -> Result<Vec<u8>, GenerateError> {
    let pixmap = render_svg(svg, size)?;
    Ok(pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect())
}

/// The alpha channel of an SVG image, one byte a pixel, row by row, with its
/// width and height. The longer side is 256 pixels.
pub fn svg_alpha(svg: &str) -> Result<(Vec<u8>, u16, u16), GenerateError> {
    let tree = usvg::Tree::from_str(svg, &Default::default())
        .map_err(|error| GenerateError::InvalidImage(format!("Invalid SVG image: {error}")))?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = SVG_ALPHA_SIZE / width.max(height);
    let pixels = |length: f32| ((length * scale).round() as u16).max(1);
    let (width, height) = (pixels(width), pixels(height));
    let mut pixmap = tiny_skia::Pixmap::new(width.into(), height.into())
        .expect("both sides are 1 to 256 pixels");
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let alpha: Vec<u8> = pixmap.pixels().iter().map(|pixel| pixel.alpha()).collect();
    if alpha.iter().all(|&alpha| alpha == 0) {
        return Err(GenerateError::InvalidImage(
            "The SVG image draws nothing. Text in it needs to be converted to paths".into(),
        ));
    }
    Ok((alpha, width, height))
}
