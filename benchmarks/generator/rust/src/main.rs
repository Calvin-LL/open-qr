//! Encodes every payload of the corpus with Open QR and with other Rust QR code
//! generators, and prints what each one produced as JSON on stdout.
//!
//! Usage: `open-qr-generator-bench <corpus.json> [--no-timing]`

use open_qr::generate::{
    EncodingOptions, ErrorCorrectionLevel, GenerateQrCodeInput, InputData, QrCode, Segmentation,
    Style,
};
use open_qr::scan::Scanner;
use serde::{Deserialize, Serialize};
use std::hint::black_box;
use std::time::{Duration, Instant};

const LEVELS: [char; 4] = ['L', 'M', 'Q', 'H'];
/// Pixels per module of the images handed to the decoders.
const DECODE_SCALE: u32 = 8;

#[derive(Deserialize)]
struct Corpus {
    payloads: Vec<Payload>,
}

#[derive(Deserialize)]
struct Payload {
    id: String,
    text: String,
}

/// What one library made of one payload at one level.
struct Symbol {
    version: u8,
    /// The level the symbol really has, which is above the requested one
    /// when the library raises it to fill spare room.
    ec_level: char,
}

struct Library {
    id: &'static str,
    name: &'static str,
    /// Name of the crate in Cargo.toml, to look up its version.
    package: &'static str,
    mode: &'static str,
    /// Encodes to a module matrix. `None` for Open QR, which has no public call
    /// that stops before drawing.
    encode: Option<fn(&str, char) -> Option<Symbol>>,
    /// Encodes and writes an SVG string, returning the symbol.
    svg: Option<fn(&str, char) -> Option<Symbol>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryInfo {
    id: &'static str,
    name: &'static str,
    language: &'static str,
    version: String,
    mode: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResultRow<'a> {
    payload: &'a str,
    level: char,
    library: &'static str,
    /// 1 to 40, absent when the payload does not fit.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ec_level: Option<char>,
    /// Median nanoseconds to encode to a module matrix.
    #[serde(skip_serializing_if = "Option::is_none")]
    encode_ns: Option<u64>,
    /// Median nanoseconds to encode and write an SVG string.
    #[serde(skip_serializing_if = "Option::is_none")]
    svg_ns: Option<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verification<'a> {
    payload: &'a str,
    level: char,
    library: &'static str,
    /// The text the symbol must decode to.
    expected: String,
    /// Whether Open QR wrote the host of the URL in upper case.
    url_uppercased: bool,
    open_qr_scanner: Decoded,
    rxing: Decoded,
    rqrr: Decoded,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Decoded {
    ok: bool,
    /// What came out instead, when it is not the expected text.
    #[serde(skip_serializing_if = "Option::is_none")]
    got: Option<String>,
}

impl Decoded {
    fn new(result: Result<String, String>, expected: &str) -> Self {
        match result {
            Ok(text) if text == expected => Self {
                ok: true,
                got: None,
            },
            Ok(text) => Self {
                ok: false,
                got: Some(text),
            },
            Err(error) => Self {
                ok: false,
                got: Some(format!("error: {error}")),
            },
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Output<'a> {
    runner: &'static str,
    timing: &'static str,
    /// Pixels per module of the images handed to the decoders.
    decode_scale: u32,
    decoders: Vec<LibraryInfo>,
    libraries: Vec<LibraryInfo>,
    results: Vec<ResultRow<'a>>,
    verification: Vec<Verification<'a>>,
}

fn open_qr_level(level: char) -> ErrorCorrectionLevel {
    match level {
        'L' => ErrorCorrectionLevel::L,
        'M' => ErrorCorrectionLevel::M,
        'Q' => ErrorCorrectionLevel::Q,
        _ => ErrorCorrectionLevel::H,
    }
}

fn open_qr_level_name(level: ErrorCorrectionLevel) -> char {
    match level {
        ErrorCorrectionLevel::L => 'L',
        ErrorCorrectionLevel::M => 'M',
        ErrorCorrectionLevel::Q => 'Q',
        ErrorCorrectionLevel::H => 'H',
    }
}

fn open_qr_input(text: &str, level: char, auto_capitalize_domain: bool) -> GenerateQrCodeInput {
    GenerateQrCodeInput {
        encoding: EncodingOptions {
            error_correction_level: open_qr_level(level),
            auto_upgrade_error_correction_level: true,
            auto_capitalize_domain,
            ..EncodingOptions::default()
        },
        // the other generators draw plain squares, so Open QR is timed drawing
        // the same and not its rounded default
        style: Style::square(),
        ..GenerateQrCodeInput::new(InputData::text(text))
    }
}

fn open_qr_symbol(qr_code: &QrCode) -> Symbol {
    Symbol {
        version: qr_code.version() as u8,
        ec_level: open_qr_level_name(qr_code.error_correction_level()),
    }
}

fn open_qr_default(text: &str, level: char) -> Option<Symbol> {
    let qr_code = QrCode::new(&open_qr_input(text, level, true), None).ok()?;
    black_box(qr_code.svg());
    Some(open_qr_symbol(&qr_code))
}

fn open_qr_preserve(text: &str, level: char) -> Option<Symbol> {
    let qr_code = QrCode::new(&open_qr_input(text, level, false), None).ok()?;
    black_box(qr_code.svg());
    Some(open_qr_symbol(&qr_code))
}

/// What a generator with no mixed encoding makes: the whole text in the one
/// densest mode that holds every character, exactly as given.
fn open_qr_single_mode(text: &str, level: char) -> Option<Symbol> {
    let mut input = open_qr_input(text, level, false);
    input.encoding.segmentation = Segmentation::Uniform;
    let qr_code = QrCode::new(&input, None).ok()?;
    black_box(qr_code.svg());
    Some(open_qr_symbol(&qr_code))
}

/// Open QR's defaults plus Byte segments in whichever ECI charset makes the
/// symbol smaller, which is off by default because many readers ignore ECIs.
fn open_qr_auto_eci(text: &str, level: char) -> Option<Symbol> {
    let mut input = open_qr_input(text, level, true);
    input.encoding.auto_eci = true;
    let qr_code = QrCode::new(&input, None).ok()?;
    black_box(qr_code.svg());
    Some(open_qr_symbol(&qr_code))
}

fn qrcode_level(level: char) -> qrcode::EcLevel {
    match level {
        'L' => qrcode::EcLevel::L,
        'M' => qrcode::EcLevel::M,
        'Q' => qrcode::EcLevel::Q,
        _ => qrcode::EcLevel::H,
    }
}

fn qrcode_symbol(code: &qrcode::QrCode, level: char) -> Option<Symbol> {
    match code.version() {
        qrcode::Version::Normal(version) => Some(Symbol {
            version: version as u8,
            ec_level: level,
        }),
        qrcode::Version::Micro(_) => None,
    }
}

fn qrcode_encode(text: &str, level: char) -> Option<Symbol> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode_level(level)).ok()?;
    qrcode_symbol(&code, level)
}

fn qrcode_svg(text: &str, level: char) -> Option<Symbol> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode_level(level)).ok()?;
    black_box(code.render::<qrcode::render::svg::Color>().build());
    qrcode_symbol(&code, level)
}

fn qr_code_encode(text: &str, level: char) -> Option<Symbol> {
    let ec_level = match level {
        'L' => qr_code::EcLevel::L,
        'M' => qr_code::EcLevel::M,
        'Q' => qr_code::EcLevel::Q,
        _ => qr_code::EcLevel::H,
    };
    let code = qr_code::QrCode::with_error_correction_level(text, ec_level).ok()?;
    match code.version() {
        qr_code::Version::Normal(version) => Some(Symbol {
            version: version as u8,
            ec_level: level,
        }),
        qr_code::Version::Micro(_) => None,
    }
}

fn fast_qr_build(text: &str, level: char) -> Option<fast_qr::QRCode> {
    let ecl = match level {
        'L' => fast_qr::ECL::L,
        'M' => fast_qr::ECL::M,
        'Q' => fast_qr::ECL::Q,
        _ => fast_qr::ECL::H,
    };
    fast_qr::QRBuilder::new(text).ecl(ecl).build().ok()
}

fn fast_qr_symbol(code: &fast_qr::QRCode, level: char) -> Symbol {
    Symbol {
        version: ((code.size - 17) / 4) as u8,
        ec_level: level,
    }
}

fn fast_qr_encode(text: &str, level: char) -> Option<Symbol> {
    Some(fast_qr_symbol(&fast_qr_build(text, level)?, level))
}

fn fast_qr_svg(text: &str, level: char) -> Option<Symbol> {
    let code = fast_qr_build(text, level)?;
    black_box(fast_qr::convert::svg::SvgBuilder::default().to_str(&code));
    Some(fast_qr_symbol(&code, level))
}

fn qrcodegen_encode(text: &str, level: char) -> Option<Symbol> {
    let ecc = match level {
        'L' => qrcodegen::QrCodeEcc::Low,
        'M' => qrcodegen::QrCodeEcc::Medium,
        'Q' => qrcodegen::QrCodeEcc::Quartile,
        _ => qrcodegen::QrCodeEcc::High,
    };
    let code = qrcodegen::QrCode::encode_text(text, ecc).ok()?;
    Some(Symbol {
        version: code.version().value(),
        ec_level: match code.error_correction_level() {
            qrcodegen::QrCodeEcc::Low => 'L',
            qrcodegen::QrCodeEcc::Medium => 'M',
            qrcodegen::QrCodeEcc::Quartile => 'Q',
            qrcodegen::QrCodeEcc::High => 'H',
        },
    })
}

fn rxing_with_hints(text: &str, level: char, hints: &rxing::EncodeHints) -> Option<Symbol> {
    use rxing::qrcode::common::ErrorCorrectionLevel as Level;
    let ec_level = match level {
        'L' => Level::L,
        'M' => Level::M,
        'Q' => Level::Q,
        _ => Level::H,
    };
    let code =
        rxing::qrcode::encoder::qrcode_encoder::encode_with_hints(text, ec_level, hints).ok()?;
    Some(Symbol {
        version: code.getVersion().as_ref()?.getVersionNumber() as u8,
        ec_level: level,
    })
}

fn rxing_encode(text: &str, level: char) -> Option<Symbol> {
    rxing_with_hints(text, level, &rxing::EncodeHints::default())
}

fn rxing_compact_encode(text: &str, level: char) -> Option<Symbol> {
    let hints = rxing::EncodeHints {
        QrCompact: Some("true".to_string()),
        ..rxing::EncodeHints::default()
    };
    rxing_with_hints(text, level, &hints)
}

const LIBRARIES: [Library; 10] = [
    Library {
        id: "open-qr",
        name: "Open QR",
        package: "open-qr",
        mode: "defaults: optimal mixed-mode segmentation, autoCapitalizeDomain on, level raised when the version has room",
        encode: None,
        svg: Some(open_qr_default),
    },
    Library {
        id: "open-qr-preserve",
        name: "Open QR, text as given",
        package: "open-qr",
        mode: "as Open QR, with autoCapitalizeDomain off so every character is encoded as given",
        encode: None,
        svg: Some(open_qr_preserve),
    },
    Library {
        id: "open-qr-auto-eci",
        name: "Open QR, ECIs on",
        package: "open-qr",
        mode: "as Open QR, with autoEci: Byte segments in another charset than UTF-8, declared by an ECI, when that makes the symbol smaller",
        encode: None,
        svg: Some(open_qr_auto_eci),
    },
    Library {
        id: "open-qr-single-mode",
        name: "Open QR, single mode",
        package: "open-qr",
        mode: "as Open QR with the text as given, but Segmentation::Uniform: one segment in the densest mode that holds every character, the baseline for what mixed encoding saves",
        encode: None,
        svg: Some(open_qr_single_mode),
    },
    Library {
        id: "rust-qrcode",
        name: "qrcode (Rust)",
        package: "qrcode",
        mode: "QrCode::with_error_correction_level, which splits the text into mixed-mode segments itself",
        encode: Some(qrcode_encode),
        svg: Some(qrcode_svg),
    },
    Library {
        id: "rust-qr_code",
        name: "qr_code (Rust)",
        package: "qr_code",
        mode: "QrCode::with_error_correction_level (a fork of qrcode)",
        encode: Some(qr_code_encode),
        svg: None,
    },
    Library {
        id: "rust-fast_qr",
        name: "fast_qr (Rust)",
        package: "fast_qr",
        mode: "QRBuilder with automatic mode and version",
        encode: Some(fast_qr_encode),
        svg: Some(fast_qr_svg),
    },
    Library {
        id: "rust-qrcodegen",
        name: "qrcodegen (Rust)",
        package: "qrcodegen",
        mode: "QrCode::encode_text, which also raises the level when the version has room. The Rust crate has no QrSegmentAdvanced",
        encode: Some(qrcodegen_encode),
        svg: None,
    },
    Library {
        id: "rust-rxing",
        name: "rxing (Rust port of ZXing)",
        package: "rxing",
        mode: "qrcode_encoder::encode with default hints (one segment)",
        encode: Some(rxing_encode),
        svg: None,
    },
    Library {
        id: "rust-rxing-compact",
        name: "rxing, QR_COMPACT",
        package: "rxing",
        mode: "qrcode_encoder::encode_with_hints with the QR_COMPACT hint, which turns on ZXing's MinimalEncoder",
        encode: Some(rxing_compact_encode),
        svg: None,
    },
];

/// The version of a crate pinned in this package's Cargo.toml.
fn pinned_version(package: &str) -> String {
    if package == "open-qr" {
        return open_qr_version();
    }
    let manifest = include_str!("../Cargo.toml");
    manifest
        .lines()
        .skip_while(|line| !line.contains("compared-crates-start"))
        .take_while(|line| !line.contains("compared-crates-end"))
        .find_map(|line| {
            let (name, rest) = line.split_once(" = ")?;
            if name != package {
                return None;
            }
            let start = rest.find("\"=")? + 2;
            let end = start + rest[start..].find('"')?;
            Some(rest[start..end].to_string())
        })
        .unwrap_or_else(|| panic!("{package} is not pinned in Cargo.toml"))
}

/// The version of the Open QR crate in this checkout.
fn open_qr_version() -> String {
    let manifest = include_str!("../../../../Cargo.toml");
    manifest
        .lines()
        .skip_while(|line| !line.starts_with("[workspace.package]"))
        .find_map(|line| line.strip_prefix("version = "))
        .map(|version| version.trim_matches('"').to_string())
        .expect("the workspace has a version")
}

/// Median run time of `run` in nanoseconds.
fn median_ns(mut run: impl FnMut()) -> u64 {
    const WARM_UP: usize = 3;
    const MIN_SAMPLES: usize = 25;
    const MAX_SAMPLES: usize = 2000;
    const BUDGET: Duration = Duration::from_millis(20);

    for _ in 0..WARM_UP {
        run();
    }
    let mut samples = Vec::with_capacity(MAX_SAMPLES);
    let started = Instant::now();
    while samples.len() < MIN_SAMPLES || (samples.len() < MAX_SAMPLES && started.elapsed() < BUDGET)
    {
        let sample_started = Instant::now();
        run();
        samples.push(sample_started.elapsed().as_nanos() as u64);
    }
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// `text` with the host of an http or https URL in upper case,
/// written here again on purpose so the check does not lean on Open QR's own
/// code. `None` when `text` is not such a URL.
fn uppercase_host(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let scheme_len = if lower.starts_with("https://") {
        5
    } else if lower.starts_with("http://") {
        4
    } else {
        return None;
    };
    let authority_start = scheme_len + 3;
    let authority_end = text[authority_start..]
        .find(['/', '?', '#'])
        .map_or(text.len(), |offset| authority_start + offset);
    let host_start = text[authority_start..authority_end]
        .rfind('@')
        .map_or(authority_start, |at| authority_start + at + 1);
    Some(format!(
        "{}{}{}",
        &text[..host_start],
        text[host_start..authority_end].to_ascii_uppercase(),
        &text[authority_end..]
    ))
}

fn decode_with_rxing(luma: &[u8], size: u32) -> Result<String, String> {
    let mut hints = rxing::DecodeHints {
        TryHarder: Some(true),
        ..rxing::DecodeHints::default()
    };
    rxing::helpers::detect_in_luma_with_hints(
        luma.to_vec(),
        size,
        size,
        Some(rxing::BarcodeFormat::QR_CODE),
        &mut hints,
    )
    .map(|result| result.getText().to_string())
    .map_err(|error| error.to_string())
}

fn decode_with_rqrr(luma: &[u8], size: u32) -> Result<String, String> {
    let size = size as usize;
    let mut image =
        rqrr::PreparedImage::prepare_from_greyscale(size, size, |x, y| luma[y * size + x]);
    let grids = image.detect_grids();
    let grid = grids.first().ok_or("no code found")?;
    grid.decode()
        .map(|(_, text)| text)
        .map_err(|error| error.to_string())
}

/// Draws the symbol and reads it back with Open QR's scanner and with two
/// decoders that share no code with Open QR.
fn verify<'a>(
    scanner: &Scanner,
    payload: &'a Payload,
    level: char,
    library: &'static str,
    auto_capitalize_domain: bool,
) -> Option<Verification<'a>> {
    let qr_code = QrCode::new(
        &open_qr_input(&payload.text, level, auto_capitalize_domain),
        None,
    )
    .ok()?;
    // 4 modules of quiet zone on each side
    let size = (qr_code.module_count() as u32 + 8) * DECODE_SCALE;
    let pixmap = qr_code.to_pixmap(Some(size));
    let scanned = scanner
        .scan_rgba(
            pixmap.data(),
            size as usize,
            size as usize,
            &Default::default(),
        )
        .and_then(|codes| match codes.as_slice() {
            [code] => Ok(code.text()),
            codes => Err(format!("{} codes found", codes.len())),
        });
    let luma: Vec<u8> = pixmap
        .data()
        .chunks_exact(4)
        .map(|pixel| {
            ((pixel[0] as u32 * 299 + pixel[1] as u32 * 587 + pixel[2] as u32 * 114) / 1000) as u8
        })
        .collect();

    // Upper case is only allowed in the default column, and only as the
    // host of a URL. Anything else must come back as given.
    let uppercased = auto_capitalize_domain
        .then(|| uppercase_host(&payload.text))
        .flatten();
    let rxing = decode_with_rxing(&luma, size);
    let url_uppercased = uppercased.as_ref().is_some_and(|upper| {
        *upper != payload.text
            && [&scanned, &rxing]
                .iter()
                .any(|text| text.as_ref() == Ok(upper))
    });
    let expected = match uppercased {
        Some(upper) if url_uppercased => upper,
        _ => payload.text.clone(),
    };
    Some(Verification {
        payload: &payload.id,
        level,
        library,
        url_uppercased,
        open_qr_scanner: Decoded::new(scanned, &expected),
        rxing: Decoded::new(rxing, &expected),
        rqrr: Decoded::new(decode_with_rqrr(&luma, size), &expected),
        expected,
    })
}

fn library_info(
    id: &'static str,
    name: &'static str,
    package: &str,
    mode: &'static str,
) -> LibraryInfo {
    LibraryInfo {
        id,
        name,
        language: "Rust",
        version: pinned_version(package),
        mode,
    }
}

fn main() {
    let mut corpus_path = None;
    let mut timing = true;
    for argument in std::env::args().skip(1) {
        match argument.as_str() {
            "--no-timing" => timing = false,
            _ => corpus_path = Some(argument),
        }
    }
    let corpus_path =
        corpus_path.expect("usage: open-qr-generator-bench <corpus.json> [--no-timing]");
    let corpus: Corpus = serde_json::from_str(
        &std::fs::read_to_string(&corpus_path).expect("the corpus can be read"),
    )
    .expect("the corpus is valid JSON");

    let mut results = Vec::new();
    for payload in &corpus.payloads {
        for level in LEVELS {
            for library in &LIBRARIES {
                let text = payload.text.as_str();
                let symbol = match (library.encode, library.svg) {
                    (Some(encode), _) => encode(text, level),
                    (None, Some(svg)) => svg(text, level),
                    (None, None) => unreachable!("every library encodes"),
                };
                let fits = symbol.is_some();
                let time = |run: Option<fn(&str, char) -> Option<Symbol>>| {
                    let run = run.filter(|_| timing && fits)?;
                    Some(median_ns(|| {
                        black_box(run(black_box(text), level));
                    }))
                };
                results.push(ResultRow {
                    payload: &payload.id,
                    level,
                    library: library.id,
                    version: symbol.as_ref().map(|symbol| symbol.version),
                    ec_level: symbol.as_ref().map(|symbol| symbol.ec_level),
                    encode_ns: time(library.encode),
                    svg_ns: time(library.svg),
                });
            }
        }
        eprintln!("encoded {}", payload.id);
    }

    let scanner = Scanner::load().expect("the scanner loads");
    let mut verification = Vec::new();
    for payload in &corpus.payloads {
        for level in LEVELS {
            for (library, auto_capitalize_domain) in
                [("open-qr", true), ("open-qr-preserve", false)]
            {
                verification.extend(verify(
                    &scanner,
                    payload,
                    level,
                    library,
                    auto_capitalize_domain,
                ));
            }
        }
        eprintln!("verified {}", payload.id);
    }

    let output = Output {
        runner: "rust",
        timing: "Median wall time of one call, at least 25 calls after 3 warm-up calls, single thread, release build. encodeNs: text to module matrix. svgNs: text to SVG string. Open QR has no public call that stops at the module matrix, so it only has svgNs.",
        decode_scale: DECODE_SCALE,
        decoders: vec![
            library_info(
                "open-qr-scanner",
                "open_qr::scan::Scanner",
                "open-qr",
                "scan_rgba on the rendered symbol",
            ),
            library_info(
                "rxing",
                "rxing",
                "rxing",
                "helpers::detect_in_luma_with_hints, TryHarder",
            ),
            library_info(
                "rqrr",
                "rqrr",
                "rqrr",
                "PreparedImage::detect_grids and Grid::decode",
            ),
        ],
        libraries: LIBRARIES
            .iter()
            .map(|library| library_info(library.id, library.name, library.package, library.mode))
            .collect(),
        results,
        verification,
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&output).expect("the output serializes")
    );
}
