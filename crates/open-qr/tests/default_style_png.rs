//! A PNG in the default style, read back with an independent decoder (rxing,
//! a ZXing port, the algorithm family most scanners run).
#![cfg(feature = "generate")]

use open_qr::generate::{ErrorCorrectionLevel, GenerateError, QrCode};

#[test]
fn a_png_in_the_default_style_scans() {
    let content = "https://shop.example.com/t/749f195899c32db4fc8e4112dedba2f7";
    let qr_code = QrCode::builder(content)
        .min_error_correction_level(ErrorCorrectionLevel::Medium)
        .auto_capitalize_domain(false)
        .build()
        .unwrap();
    let png = qr_code.to_png(420).unwrap();
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

    let pixmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let luma = pixmap
        .pixels()
        .iter()
        .map(|pixel| ((pixel.red() as u16 + pixel.green() as u16 + pixel.blue() as u16) / 3) as u8)
        .collect();
    let result = rxing::helpers::detect_in_luma(
        luma,
        pixmap.width(),
        pixmap.height(),
        Some(rxing::BarcodeFormat::QR_CODE),
    )
    .unwrap();
    assert_eq!(result.getText(), content);
}

#[test]
fn image_sizes_out_of_range_are_errors() {
    let qr_code = QrCode::new("hello").unwrap();
    for size in [0, QrCode::MAX_IMAGE_SIZE + 1] {
        assert!(matches!(
            qr_code.to_png(size),
            Err(GenerateError::InvalidOption(_))
        ));
        assert!(qr_code.to_rgba(size).is_err());
    }
    assert_eq!(qr_code.to_rgba(1).unwrap().len(), 4);
}
