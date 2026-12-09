use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use oqr::generate::canvas::color::Color;
use oqr::generate::error_correction::ErrorCorrectionLevel;
use oqr::generate::presets::square_png;
use oqr::generate::qr_code::{
    ImageConfig, ModuleRectNeighborStyle, QrCode, ShapeStylingInput, ShapeStylingInputWithRotation,
};
use oqr::generate::version::Version;
use oqr::generate::{
    EncodingOptions, GenerateQrCodeInput, ImageData, InputData, Segmentation, Style, SvgOptions,
};
use std::hint::black_box;

fn black(radius: f32) -> ShapeStylingInput {
    ShapeStylingInput::new(Color::BLACK, radius, radius, radius, radius)
}

fn black_with_rotation(radius: f32, rotate: bool) -> ShapeStylingInputWithRotation {
    ShapeStylingInputWithRotation::new(Color::BLACK, radius, radius, radius, radius, rotate)
}

fn generate(content: &str, neighbor_style: ModuleRectNeighborStyle) -> QrCode {
    QrCode::new(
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
                modules_neighbor_style: neighbor_style,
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
    .unwrap()
}

fn generate_with_image(content: &str, image: &ImageData) -> QrCode {
    let image_config: ImageConfig =
        serde_json::from_str(r#"{"maxImageSize":1.0,"imageMargin":0.0}"#).unwrap();
    QrCode::new(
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
            image: Some(image_config),
        },
        Some(image),
    )
    .unwrap()
}

fn benchmark_generation(criterion: &mut Criterion) {
    let cases = [
        ("short_numeric", "01234567".to_string()),
        (
            "url",
            "https://shop.example.com/t/749f195899c32db4fc8e4112dedba2f7".to_string(),
        ),
        (
            "large_mixed",
            "ORDER 1234567890: https://example.com/fulfillment/".repeat(16) + "終点9876543210",
        ),
    ];
    let mut group = criterion.benchmark_group("qr_generation");
    for (name, content) in cases {
        group.throughput(Throughput::Bytes(content.len() as u64));
        for (style_name, style) in [
            ("payload", ModuleRectNeighborStyle::Individual),
            ("combined_flat", ModuleRectNeighborStyle::CombinedFlat),
            ("combined_curved", ModuleRectNeighborStyle::CombinedCurved),
        ] {
            group.bench_with_input(
                BenchmarkId::new(style_name, name),
                &content,
                |bencher, content| {
                    bencher.iter(|| black_box(generate(black_box(content), style)));
                },
            );
        }
    }
    let image_content = "https://shop.example.com/t/749f195899c32db4fc8e4112dedba2f7";
    let image = ImageData::new_svg(
        include_str!("../src/generate/fixtures/wifi-svg-url.svg"),
        include_bytes!("../src/generate/fixtures/wifi-svg-alpha.bin"),
        193,
        150,
    );
    group.throughput(Throughput::Bytes(image_content.len() as u64));
    group.bench_function(BenchmarkId::new("payload", "url_with_image"), |bencher| {
        bencher.iter(|| black_box(generate_with_image(black_box(image_content), &image)));
    });
    group.finish();
}

fn benchmark_square_png(criterion: &mut Criterion) {
    let mut group = criterion.benchmark_group("square_png");
    for (name, content) in [
        ("inventory_label", "OO1K7Q2M9XR4T"),
        (
            "url",
            "https://example.com/inventory/items/749f195899c32db4fc8e4112dedba2f7",
        ),
    ] {
        group.bench_function(name, |bencher| {
            bencher.iter(|| square_png(black_box(content), 4).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, benchmark_generation, benchmark_square_png);
criterion_main!(benches);
