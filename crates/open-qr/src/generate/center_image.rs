//! The image in the middle of a code.

use crate::generate::{GenerateError, image_data::ImageData};
use base64::{Engine, prelude::BASE64_STANDARD};

/// Pixels along the longer side of the rendering that says which parts of an
/// SVG image are opaque.
const SVG_ALPHA_SIZE: f32 = 256.0;

/// An image for the middle of a code, such as a logo. The modules under its
/// opaque pixels are left out, and it is drawn only as large as the code can
/// take and still scan, so a higher error correction level leaves it more
/// room. A small code at a low level may have no room at all: the image is
/// then left out, and [`Rects::image`](crate::generate::Rects::image) is
/// `None`.
#[derive(Debug, Clone)]
pub struct CenterImage {
    pub(crate) data: ImageData,
    pub(crate) max_size: f32,
    pub(crate) margin: f32,
}

impl CenterImage {
    fn new(data: ImageData) -> Self {
        Self {
            data,
            max_size: 1.0,
            margin: 0.05,
        }
    }

    /// An image given as SVG markup, which is copied into the code's SVG.
    ///
    /// The SVG is rendered once to learn where it is opaque. That rendering
    /// has no fonts, so convert text to paths, or give the alpha channel
    /// yourself with [`CenterImage::from_svg_with_alpha`].
    pub fn from_svg(svg: &str) -> Result<Self, GenerateError> {
        let tree = resvg::usvg::Tree::from_str(svg, &Default::default())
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
        Ok(Self::new(ImageData::new_svg(svg, &alpha, width, height)))
    }

    /// Like [`CenterImage::from_svg`], with the alpha channel of the image
    /// at `width` by `height` pixels, one byte a pixel, row by row.
    pub fn from_svg_with_alpha(
        svg: &str,
        alpha: &[u8],
        width: u16,
        height: u16,
    ) -> Result<Self, GenerateError> {
        check_size(width, height)?;
        check_alpha(alpha, width, height)?;
        Ok(Self::new(ImageData::new_svg(svg, alpha, width, height)))
    }

    /// An image given as `width` by `height` pixels of 4 bytes each: red,
    /// green, blue, then alpha, not premultiplied. It is copied into the
    /// code's SVG as a PNG.
    pub fn from_rgba(rgba: &[u8], width: u16, height: u16) -> Result<Self, GenerateError> {
        check_size(width, height)?;
        let expected = usize::from(width) * usize::from(height) * 4;
        if rgba.len() != expected {
            return Err(GenerateError::InvalidImage(format!(
                "A {width} by {height} RGBA image is {expected} bytes, not {}",
                rgba.len()
            )));
        }
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, width.into(), height.into());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(rgba))
            .map_err(|error| GenerateError::InvalidImage(error.to_string()))?;
        let url = format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png));
        let alpha: Vec<u8> = rgba.chunks_exact(4).map(|pixel| pixel[3]).collect();
        Ok(Self::new(ImageData::new(&url, Some(&alpha), width, height)))
    }

    /// An image the code's SVG links to by URL, `width` by `height` pixels.
    /// The whole rectangle hides the modules under it. PNG renderings leave
    /// the image out unless it is a data URL.
    pub fn from_url(url: &str, width: u16, height: u16) -> Result<Self, GenerateError> {
        check_size(width, height)?;
        Ok(Self::new(ImageData::new(url, None, width, height)))
    }

    /// Like [`CenterImage::from_url`], with the alpha channel of the image,
    /// one byte a pixel, row by row.
    pub fn from_url_with_alpha(
        url: &str,
        alpha: &[u8],
        width: u16,
        height: u16,
    ) -> Result<Self, GenerateError> {
        check_size(width, height)?;
        check_alpha(alpha, width, height)?;
        Ok(Self::new(ImageData::new(url, Some(alpha), width, height)))
    }

    /// The widest the image may be, as a fraction of the code's width
    /// without its padding, 0 to 1. It is drawn smaller when the code would
    /// not scan otherwise. The default is 1.
    pub fn max_size(mut self, max_size: f32) -> Self {
        self.max_size = max_size;
        self
    }

    /// Clear space on every side of the image, as a fraction of the code's
    /// width without its padding, 0 to 0.5. The default is 0.05.
    pub fn margin(mut self, margin: f32) -> Self {
        self.margin = margin;
        self
    }

    pub(crate) fn validate(&self) -> Result<(), GenerateError> {
        for (name, value, max) in [
            ("largest image size", self.max_size, 1.0),
            ("image margin", self.margin, 0.5),
        ] {
            if !(0.0..=max).contains(&value) {
                return Err(GenerateError::InvalidOption(format!(
                    "The {name} must be 0 to {max} of the code's width, not {value}"
                )));
            }
        }
        Ok(())
    }
}

fn check_size(width: u16, height: u16) -> Result<(), GenerateError> {
    if width == 0 || height == 0 {
        return Err(GenerateError::InvalidImage(format!(
            "The image is {width} by {height} pixels"
        )));
    }
    Ok(())
}

fn check_alpha(alpha: &[u8], width: u16, height: u16) -> Result<(), GenerateError> {
    let expected = usize::from(width) * usize::from(height);
    if alpha.len() != expected {
        return Err(GenerateError::InvalidImage(format!(
            "The alpha channel of a {width} by {height} image is {expected} bytes, not {}",
            alpha.len()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{ErrorCorrectionLevel, QrCode};

    const LOGO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 20"><rect width="20" height="20" fill="red"/></svg>"#;

    #[test]
    fn an_svg_is_rendered_to_learn_where_it_is_opaque() {
        let image = CenterImage::from_svg(LOGO).unwrap();
        assert_eq!((image.data.width(), image.data.height()), (256, 128));
        // the left half is drawn, the right half is not
        let runs = image.data.opaque_runs(255);
        assert_eq!(runs.len(), 128);
        assert!(runs.iter().all(|&(_, start, end)| (start, end) == (0, 127)));

        let qr_code = QrCode::builder("https://example.com")
            .min_error_correction_level(ErrorCorrectionLevel::High)
            .image(image)
            .build();
        assert!(qr_code.unwrap().rects().image.is_some());
    }

    #[test]
    fn rgba_pixels_are_drawn_in_the_code() {
        let image = CenterImage::from_rgba(&[0, 128, 0, 255].repeat(300 * 300), 300, 300);
        let qr_code = QrCode::builder("https://example.com")
            .min_error_correction_level(ErrorCorrectionLevel::High)
            .image(image.unwrap())
            .build()
            .unwrap();
        assert!(qr_code.svg().contains("data:image/png;base64,"));
        let pixels = qr_code.to_rgba(101).unwrap();
        assert_eq!(pixels[(50 * 101 + 50) * 4..][..4], [0, 128, 0, 255]);
    }

    #[test]
    fn malformed_images_are_errors() {
        assert!(CenterImage::from_svg("not an svg").is_err());
        let empty = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"/>"#;
        assert!(CenterImage::from_svg(empty).is_err());
        assert!(CenterImage::from_svg_with_alpha(LOGO, &[255; 9], 4, 2).is_err());
        assert!(CenterImage::from_url_with_alpha("a.png", &[255; 9], 4, 2).is_err());
        assert!(CenterImage::from_url("a.png", 0, 2).is_err());
        assert!(CenterImage::from_rgba(&[0; 31], 4, 2).is_err());
        for image in [
            CenterImage::from_svg(LOGO).unwrap().max_size(1.1),
            CenterImage::from_svg(LOGO).unwrap().margin(f32::NAN),
        ] {
            assert!(QrCode::builder("a").image(image).build().is_err());
        }
    }
}
