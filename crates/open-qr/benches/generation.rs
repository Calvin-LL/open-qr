use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use open_qr::generate::{
    CenterImage, ErrorCorrectionLevel, ModuleNeighborStyle, QrCode, QrCodeBuilder, Style,
};
use std::hint::black_box;

fn builder(content: &str) -> QrCodeBuilder {
    QrCode::builder(content)
        .min_error_correction_level(ErrorCorrectionLevel::Medium)
        .auto_capitalize_domain(false)
}

fn generate(content: &str, modules_neighbor_style: ModuleNeighborStyle) -> QrCode {
    builder(content)
        .style(Style {
            modules_neighbor_style,
            ..Style::default()
        })
        .build()
        .unwrap()
}

fn generate_with_image(content: &str, image: &CenterImage) -> QrCode {
    builder(content).image(image.clone()).build().unwrap()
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
            ("payload", ModuleNeighborStyle::Individual),
            ("combined_flat", ModuleNeighborStyle::CombinedFlat),
            ("combined_curved", ModuleNeighborStyle::CombinedCurved),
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
    let image = CenterImage::from_svg_with_alpha(
        include_str!("../src/generate/fixtures/wifi-svg-url.svg"),
        include_bytes!("../src/generate/fixtures/wifi-svg-alpha.bin"),
        193,
        150,
    )
    .unwrap()
    .margin(0.0);
    group.throughput(Throughput::Bytes(image_content.len() as u64));
    group.bench_function(BenchmarkId::new("payload", "url_with_image"), |bencher| {
        bencher.iter(|| black_box(generate_with_image(black_box(image_content), &image)));
    });
    group.finish();
}

criterion_group!(benches, benchmark_generation);
criterion_main!(benches);
