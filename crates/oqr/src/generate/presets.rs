//! Ready-made QR code renderings for callers that cannot pass the full
//! styling input, such as the Android apps that reach this crate over JNI.

mod deflate;

use crate::generate::{
    canvas::{PixelCanvas, color::Color},
    error_correction::ErrorCorrectionLevel,
    input::{EncodingOptions, GenerateQrCodeInput, InputData, Style},
    presets::deflate::ScanlineZlibEncoder,
    qr_code::{QrCode, QrEncoding, ShapeStylingInput, ShapeStylingInputWithRotation},
};

/// Modules of white space the QR standard asks for around a code.
const QUIET_ZONE_MODULES: u32 = 4;

fn black(radius: f32) -> ShapeStylingInput {
    ShapeStylingInput::new(Color::BLACK, radius, radius, radius, radius)
}

fn black_with_rotation(radius: f32, rotate: bool) -> ShapeStylingInputWithRotation {
    ShapeStylingInputWithRotation::new(Color::BLACK, radius, radius, radius, radius, rotate)
}

/// The look of the calvin.sh QR tool's defaults: overall corner radius 40
/// with background padding 1.5.
pub fn rounded_style() -> Style {
    Style {
        finder_outer: black_with_rotation(2.8, true),
        finder_inner: black_with_rotation(0.8, true),
        alignment_outer: black_with_rotation(2.0, false),
        alignment_inner: black_with_rotation(0.4, false),
        alignment_center_outer: black(2.0),
        alignment_center_inner: black(0.4),
        modules: black(0.4),
        background: ShapeStylingInput::new(Color::WHITE, 4.0, 4.0, 4.0, 4.0),
        background_padding: 1.5,
        round_bottom_right: true,
        ..Style::default()
    }
}

fn rounded_png_with(
    content: &str,
    size: u32,
    encoding: EncodingOptions,
) -> Result<Vec<u8>, String> {
    let qr_code = QrCode::new(
        &GenerateQrCodeInput {
            encoding,
            style: rounded_style(),
            ..GenerateQrCodeInput::new(InputData::text(content))
        },
        None,
    )?;
    Ok(qr_code.to_png(Some(size)))
}

/// Renders `content` as a black-on-white QR code PNG of roughly `size` by
/// `size` pixels. Encoding modes are mixed per segment so the resulting code
/// is as small as possible, and the corner radii mirror the calvin.sh QR
/// tool's defaults.
pub fn rounded_png(content: &str, size: u32) -> Result<Vec<u8>, String> {
    rounded_png_with(content, size, EncodingOptions::default())
}

/// Renders `content` the way the calvin.sh QR tool does before any setting
/// is changed: the look of `rounded_png`, in the smallest version that holds
/// the text at the lowest error correction level, with the level then raised
/// as far as that version has room for.
pub fn calvin_sh_png(content: &str, size: u32) -> Result<Vec<u8>, String> {
    rounded_png_with(
        content,
        size,
        EncodingOptions {
            error_correction_level: ErrorCorrectionLevel::L,
            ..EncodingOptions::default()
        },
    )
}

/// Renders `content` as a plain QR code PNG for low resolution printers, such
/// as thermal label printers: square modules, a full quiet zone, and every
/// module exactly `module_pixels` by `module_pixels` pixels, so no module
/// edge falls between two printer dots. The image is as wide as the code
/// needs, which depends on how much `content` holds.
pub fn square_png(content: &str, module_pixels: u32) -> Result<Vec<u8>, String> {
    let modules = QrEncoding::new(
        &InputData::text(content),
        None,
        None,
        &EncodingOptions::default(),
    )?
    .into_masked_modules();
    let scale = module_pixels.max(1);
    let side = (u32::from(modules.size()) + 2 * QUIET_ZONE_MODULES)
        .checked_mul(scale)
        .filter(|&side| side <= i32::MAX as u32)
        .ok_or("QR image dimensions exceed the PNG limit")?;
    // The PNG writer tracks the total uncompressed frame length in a usize.
    (side.div_ceil(8) as usize)
        .checked_mul(side as usize)
        .ok_or("QR image is too large to encode on this platform")?;

    let mut png = Vec::new();
    write_square_png(&modules, scale, side, &mut png).map_err(|error| error.to_string())?;
    Ok(png)
}

/// Clears `len` consecutive MSB-first bits starting at bit offset `start` in `row`.
#[inline]
fn clear_bit_run(row: &mut [u8], start: usize, len: usize) {
    let end = start + len;
    let first_byte = start >> 3;
    let last_byte = (end - 1) >> 3;
    let first_mask = 0xffu8 >> (start & 7);
    let last_shift = (8 - (end & 7)) & 7;
    let last_mask = 0xffu8 << last_shift;
    if first_byte == last_byte {
        row[first_byte] &= !(first_mask & last_mask);
    } else {
        row[first_byte] &= !first_mask;
        row[first_byte + 1..last_byte].fill(0x00);
        row[last_byte] &= !last_mask;
    }
}

fn write_square_png(
    modules: &PixelCanvas,
    scale: u32,
    side: u32,
    output: &mut Vec<u8>,
) -> Result<(), png::EncodingError> {
    let mut encoder = png::Encoder::new(output, side, side);
    encoder.set_color(png::ColorType::Grayscale);
    encoder.set_depth(png::BitDepth::One);
    let mut writer = encoder.write_header()?;

    let row_bytes = side.div_ceil(8) as usize;
    let mut scanline = vec![0xffu8; 1 + row_bytes];
    scanline[0] = 0; // PNG FilterType::NoFilter

    let mut zlib = ScanlineZlibEncoder::new(row_bytes * modules.size() as usize / 2 + 64);
    let quiet_rows = QUIET_ZONE_MODULES * scale;
    zlib.write_repeated_scanline(&scanline, quiet_rows);

    let scale_usize = scale as usize;
    let quiet_px = QUIET_ZONE_MODULES as usize * scale_usize;
    for row in modules.rows() {
        scanline[1..].fill(0xff);
        for (col, module) in row.iter().enumerate() {
            if module.unwrap().value {
                clear_bit_run(
                    &mut scanline[1..],
                    quiet_px + col * scale_usize,
                    scale_usize,
                );
            }
        }
        zlib.write_repeated_scanline(&scanline, scale);
    }

    scanline[1..].fill(0xff);
    zlib.write_repeated_scanline(&scanline, quiet_rows);

    let compressed = zlib.finish();
    for chunk in compressed.chunks(i32::MAX as usize) {
        writer.write_chunk(png::chunk::IDAT, chunk)?;
    }
    writer.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_png(png: &[u8]) -> (tiny_skia::Pixmap, String) {
        let pixmap = tiny_skia::Pixmap::decode_png(png).unwrap();
        let luma: Vec<u8> = pixmap.pixels().iter().map(|pixel| pixel.red()).collect();
        let mut image = rqrr::PreparedImage::prepare_from_greyscale(
            pixmap.width() as usize,
            pixmap.height() as usize,
            |x, y| luma[y * pixmap.width() as usize + x],
        );
        let grids = image.detect_grids();
        assert_eq!(grids.len(), 1);
        let (_, content) = grids[0].decode().unwrap();
        (pixmap, content)
    }

    #[test]
    fn square_png_is_whole_pixels_per_module() {
        let content = "OO1K7Q2M9XR4T";
        let module_pixels = 4;
        let (pixmap, decoded) = decode_png(&square_png(content, module_pixels).unwrap());

        assert_eq!(decoded, content);
        // Version 1 is 21 modules, plus the 4 module quiet zone on each side
        assert_eq!(pixmap.width(), (21 + 8) * module_pixels);
        assert_eq!(pixmap.height(), pixmap.width());
        // No module edge lands between pixels, so nothing is antialiased
        for pixel in pixmap.pixels() {
            assert!(
                (pixel.red() == 0 || pixel.red() == 255) && pixel.alpha() == 255,
                "found a blended pixel: {pixel:?}"
            );
        }
        // The quiet zone is white all the way around
        let quiet = (QUIET_ZONE_MODULES * module_pixels) as usize;
        let width = pixmap.width() as usize;
        for (index, pixel) in pixmap.pixels().iter().enumerate() {
            let (x, y) = (index % width, index / width);
            if x < quiet || y < quiet || x >= width - quiet || y >= width - quiet {
                assert_eq!(pixel.red(), 255);
            }
        }
    }

    #[test]
    fn square_png_repeats_modules_across_byte_boundaries() {
        let content = "https://example.com/inventory/items/749f195899c32db4fc8e4112dedba2f7";
        let at_scale =
            |scale| tiny_skia::Pixmap::decode_png(&square_png(content, scale).unwrap()).unwrap();
        let single = at_scale(1);
        assert_eq!(at_scale(0), single);
        for scale in [3, 8, 11] {
            let scaled = at_scale(scale);
            assert_eq!(scaled.width(), single.width() * scale);
            assert_eq!(scaled.height(), single.height() * scale);
            for y in 0..scaled.height() {
                for x in 0..scaled.width() {
                    assert_eq!(scaled.pixel(x, y), single.pixel(x / scale, y / scale));
                }
            }
        }
    }

    #[test]
    fn square_png_rejects_unrepresentable_dimensions() {
        assert!(square_png("1", u32::MAX).is_err());
    }

    #[test]
    fn square_png_decodes_identically_with_png_decoder_across_scales_and_sizes() {
        let large_mixed =
            "ORDER 1234567890: https://example.com/fulfillment/".repeat(16) + "終点9876543210";
        let cases: &[(&str, &[u32])] = &[
            ("OO1K7Q2M9XR4T", &[1, 2, 3, 4, 5, 7, 8, 16]),
            (
                "https://example.com/inventory/items/749f195899c32db4fc8e4112dedba2f7",
                &[1, 3, 4, 8, 11],
            ),
            (&large_mixed, &[1, 4]),
        ];

        for &(content, scales) in cases {
            let single_bytes = square_png(content, 1).unwrap();
            let single = tiny_skia::Pixmap::decode_png(&single_bytes).unwrap();
            for &scale in scales {
                let png_bytes = square_png(content, scale).unwrap();
                // Verify standard `png::Decoder` accepts the zlib/DEFLATE stream cleanly.
                let decoder = png::Decoder::new(std::io::Cursor::new(&png_bytes));
                let mut reader = decoder.read_info().unwrap();
                let mut frame = vec![0u8; reader.output_buffer_size()];
                let info = reader.next_frame(&mut frame).unwrap();
                assert_eq!(info.width, single.width() * scale);
                assert_eq!(info.height, single.height() * scale);
                assert_eq!(info.color_type, png::ColorType::Grayscale);
                assert_eq!(info.bit_depth, png::BitDepth::One);

                // Also verify `tiny_skia` pixel output matches exact upscaling of scale=1.
                let pixmap = tiny_skia::Pixmap::decode_png(&png_bytes).unwrap();
                assert_eq!(pixmap.width(), single.width() * scale);
                assert_eq!(pixmap.height(), single.height() * scale);
                for y in 0..pixmap.height() {
                    for x in 0..pixmap.width() {
                        assert_eq!(pixmap.pixel(x, y), single.pixel(x / scale, y / scale));
                    }
                }
            }
        }
    }
}
