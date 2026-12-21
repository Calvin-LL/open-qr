//! Drawing SVG as pixels: the PNG of a code, and where an SVG image is
//! opaque. The bindings call these on plain SVG text, because their codes
//! are plain values without methods.

use crate::generate::{GenerateError, QrCode};
#[cfg(feature = "text")]
use std::sync::{Arc, OnceLock};
#[cfg(feature = "text")]
use usvg::fontdb::Database;

/// Pixels along the longer side of the rendering that says which parts of an
/// SVG image are opaque.
const SVG_ALPHA_SIZE: f32 = 256.0;

/// The first of `candidates` that is installed, or else any installed font.
#[cfg(feature = "text")]
fn installed(fonts: &Database, candidates: &[&str]) -> Option<String> {
    let families: Vec<&String> = fonts
        .faces()
        .flat_map(|face| face.families.iter().map(|(family, _)| family))
        .collect();
    candidates
        .iter()
        .find(|name| families.iter().any(|family| family == *name))
        .map(|name| (*name).to_owned())
        .or_else(|| families.first().map(|family| (*family).clone()))
}

/// The fonts of the system, read once. Every generic family, and so every
/// font that is not installed, falls back to one that is.
#[cfg(feature = "text")]
fn system_fonts() -> Arc<Database> {
    static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = Database::new();
            fonts.load_system_fonts();
            // fontdb does not know where these two keep their fonts
            #[cfg(target_os = "android")]
            fonts.load_fonts_dir("/system/fonts");
            // a simulator keeps the fonts of its iOS under its own root
            #[cfg(target_os = "ios")]
            fonts.load_fonts_dir(format!(
                "{}/System/Library/Fonts",
                std::env::var("IPHONE_SIMULATOR_ROOT").unwrap_or_default()
            ));

            let sans = [
                "Helvetica",
                "Arial",
                "Roboto",
                "Segoe UI",
                "Noto Sans",
                "DejaVu Sans",
                "Liberation Sans",
            ];
            let serif = [
                "Times New Roman",
                "Times",
                "Noto Serif",
                "DejaVu Serif",
                "Liberation Serif",
            ];
            let monospace = [
                "Menlo",
                "Courier New",
                "Consolas",
                "Droid Sans Mono",
                "DejaVu Sans Mono",
                "Liberation Mono",
            ];
            if let Some(family) = installed(&fonts, &sans) {
                fonts.set_sans_serif_family(family.clone());
                fonts.set_cursive_family(family.clone());
                fonts.set_fantasy_family(family);
            }
            if let Some(family) = installed(&fonts, &serif) {
                fonts.set_serif_family(family);
            }
            if let Some(family) = installed(&fonts, &monospace) {
                fonts.set_monospace_family(family);
            }
            Arc::new(fonts)
        })
        .clone()
}

/// How SVG is read: with the system's fonts when the `text` feature is on,
/// and with none otherwise, which leaves text out.
fn options() -> usvg::Options<'static> {
    #[cfg(feature = "text")]
    return usvg::Options {
        fontdb: system_fonts(),
        ..Default::default()
    };
    #[cfg(not(feature = "text"))]
    usvg::Options::default()
}

fn render_svg(svg: &str, size: u32) -> Result<tiny_skia::Pixmap, GenerateError> {
    let max = QrCode::MAX_IMAGE_SIZE;
    if !(1..=max).contains(&size) {
        return Err(GenerateError::InvalidOption(format!(
            "The image size must be 1 to {max} pixels, not {size}"
        )));
    }
    let tree = usvg::Tree::from_data(svg.as_bytes(), &options()).map_err(|error| {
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
    let tree = usvg::Tree::from_str(svg, &options())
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
            "The SVG image draws nothing. Text in it may need to be converted to paths".into(),
        ));
    }
    Ok((alpha, width, height))
}

#[cfg(all(test, feature = "text"))]
mod tests {
    use super::*;

    #[test]
    fn text_is_drawn_even_in_a_font_that_is_not_installed() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><text y="15" font-family="No Such Font">QR</text></svg>"#;
        let (alpha, width, height) = svg_alpha(svg).unwrap();
        assert_eq!((width, height), (256, 128));
        assert!(alpha.contains(&255));
    }
}
