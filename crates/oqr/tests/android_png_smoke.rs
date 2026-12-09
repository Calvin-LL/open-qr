// Host-side mirror of src/android.rs generate_png: same config, then a
// decode round-trip so we know the PNGs the Android app prints will scan.
use oqr::generate::canvas::color::Color;
use oqr::generate::error_correction::ErrorCorrectionLevel;
use oqr::generate::qr_code::{
    ModuleRectNeighborStyle, QrCode, ShapeStylingInput, ShapeStylingInputWithRotation,
};
use oqr::generate::version::Version;
use oqr::generate::{
    EncodingOptions, GenerateQrCodeInput, InputData, Segmentation, Style, SvgOptions,
};

#[test]
fn android_config_round_trips() {
    let content = "https://shop.example.com/t/749f195899c32db4fc8e4112dedba2f7";
    let black = |radius: f32| ShapeStylingInput::new(Color::BLACK, radius, radius, radius, radius);
    let black_with_rotation = |radius: f32, rotate: bool| {
        ShapeStylingInputWithRotation::new(Color::BLACK, radius, radius, radius, radius, rotate)
    };
    let qr_code = QrCode::new(
        &GenerateQrCodeInput {
            data: InputData::Text(content.to_string()),
            fnc1: None,
            structured_append: None,
            encoding: EncodingOptions {
                min_version: Version::V1,
                error_correction_level: ErrorCorrectionLevel::M,
                auto_upgrade_error_correction_level: true,
                mask_pattern: None,
                segmentation: Segmentation::Optimal,
                url_case: oqr::generate::UrlCase::Preserve,
                shift_jis: oqr::generate::ShiftJis::Never,
                kanji_mode: oqr::generate::KanjiMode::Auto,
            },
            style: Style {
                finder_outer: black_with_rotation(2.8, true),
                finder_inner: black_with_rotation(0.8, true),
                alignment_outer: black_with_rotation(2.0, false),
                alignment_inner: black_with_rotation(0.4, false),
                alignment_center_outer: black(2.0),
                alignment_center_inner: black(0.4),
                modules: black(0.4),
                modules_neighbor_style: ModuleRectNeighborStyle::Individual,
                background: ShapeStylingInput::new(Color::WHITE, 4.0, 4.0, 4.0, 4.0),
                background_padding: 1.5,
                round_bottom_right: true,
            },
            svg: SvgOptions {
                with_overlay: false,
                minify: false,
                assume_default_colors: false,
            },
            image: None,
        },
        None,
    )
    .unwrap();
    let png = qr_code.to_png(Some(420));
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));

    // Decode with rxing (a ZXing port, the algorithm family real scanners
    // run). rqrr is too strict for rounded module styling.
    let pixmap = tiny_skia::Pixmap::decode_png(&png).unwrap();
    let width = pixmap.width() as usize;
    let height = pixmap.height() as usize;
    let mut luma = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let pixel = pixmap.pixel(x as u32, y as u32).unwrap();
            luma.push(
                ((pixel.red() as u16 + pixel.green() as u16 + pixel.blue() as u16) / 3) as u8,
            );
        }
    }
    let result = rxing::helpers::detect_in_luma(
        luma,
        width as u32,
        height as u32,
        Some(rxing::BarcodeFormat::QR_CODE),
    )
    .unwrap();
    assert_eq!(result.getText(), content);
}
