//! The images a scanner takes, borrowed from the caller and checked when they
//! are made.

use crate::scan::ScanError;

/// Grayscale pixels of one byte each, such as the Y plane of a camera frame.
#[derive(Clone, Copy)]
pub struct GrayImage<'a> {
    pub(super) pixels: &'a [u8],
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) stride: usize,
}

impl<'a> GrayImage<'a> {
    /// Pixels whose rows follow one another without padding.
    pub fn new(pixels: &'a [u8], width: usize, height: usize) -> Result<Self, ScanError> {
        check_size(width, height)?;
        check_len("grayscale", pixels.len(), width, height, 1)?;
        Ok(Self {
            pixels,
            width,
            height,
            stride: width,
        })
    }

    /// Pixels whose rows start `stride` bytes after one another. The last row
    /// may stop after its `width` pixels.
    pub fn with_stride(
        pixels: &'a [u8],
        width: usize,
        height: usize,
        stride: usize,
    ) -> Result<Self, ScanError> {
        check_size(width, height)?;
        if stride < width {
            return Err(ScanError::InvalidImage(format!(
                "The row stride {stride} is shorter than the width {width}"
            )));
        }
        let needed = stride
            .checked_mul(height - 1)
            .and_then(|bytes| bytes.checked_add(width));
        if needed.is_none_or(|needed| pixels.len() < needed) {
            return Err(ScanError::InvalidImage(format!(
                "A {width} by {height} grayscale image with row stride {stride} needs {} bytes, not {}",
                byte_count(needed),
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            width,
            height,
            stride,
        })
    }
}

/// Pixels of four bytes each: red, green, blue, then alpha, which is ignored.
#[derive(Clone, Copy)]
pub struct RgbaImage<'a> {
    pub(super) pixels: &'a [u8],
    pub(super) width: usize,
    pub(super) height: usize,
}

impl<'a> RgbaImage<'a> {
    /// Pixels whose rows follow one another without padding.
    pub fn new(pixels: &'a [u8], width: usize, height: usize) -> Result<Self, ScanError> {
        check_size(width, height)?;
        check_len("RGBA", pixels.len(), width, height, 4)?;
        Ok(Self {
            pixels,
            width,
            height,
        })
    }
}

/// An image to scan. [`Scanner::scan`](crate::scan::Scanner::scan) takes a
/// [`GrayImage`] or an [`RgbaImage`] directly.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum Image<'a> {
    Gray(GrayImage<'a>),
    Rgba(RgbaImage<'a>),
}

impl<'a> From<GrayImage<'a>> for Image<'a> {
    fn from(image: GrayImage<'a>) -> Self {
        Self::Gray(image)
    }
}

impl<'a> From<RgbaImage<'a>> for Image<'a> {
    fn from(image: RgbaImage<'a>) -> Self {
        Self::Rgba(image)
    }
}

fn check_size(width: usize, height: usize) -> Result<(), ScanError> {
    if width == 0 || height == 0 {
        return Err(ScanError::InvalidImage(format!(
            "The image is {width} by {height} pixels"
        )));
    }
    Ok(())
}

fn check_len(
    kind: &str,
    len: usize,
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
) -> Result<(), ScanError> {
    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(bytes_per_pixel));
    if expected != Some(len) {
        return Err(ScanError::InvalidImage(format!(
            "A {width} by {height} {kind} image is {} bytes, not {len}",
            byte_count(expected)
        )));
    }
    Ok(())
}

fn byte_count(bytes: Option<usize>) -> String {
    bytes.map_or_else(|| "too many".to_owned(), |bytes| bytes.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_must_match_the_dimensions() {
        assert!(GrayImage::new(&[0; 12], 4, 3).is_ok());
        assert!(GrayImage::new(&[0; 11], 4, 3).is_err());
        assert!(GrayImage::new(&[], 0, 3).is_err());
        assert!(RgbaImage::new(&[0; 48], 4, 3).is_ok());
        assert!(RgbaImage::new(&[0; 47], 4, 3).is_err());
        assert!(RgbaImage::new(&[0; 4], usize::MAX, 4).is_err());
        // the last row may stop early, and no earlier
        assert!(GrayImage::with_stride(&[0; 16], 4, 3, 6).is_ok());
        assert!(GrayImage::with_stride(&[0; 15], 4, 3, 6).is_err());
        assert!(GrayImage::with_stride(&[0; 100], 4, 3, 3).is_err());
        assert!(GrayImage::with_stride(&[0; 4], 4, 3, usize::MAX).is_err());
    }
}
