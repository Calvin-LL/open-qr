//! The host of a web address goes in upper case only when the code
//! gets smaller or sturdier for it.

use open_qr::generate::{
    EncodingOptions, ErrorCorrectionLevel, GenerateQrCodeInput, InputData, QrCode, Version,
};
use open_qr::scan::Scanner;

fn generate(text: &str, encoding: EncodingOptions) -> QrCode {
    QrCode::new(
        &GenerateQrCodeInput {
            encoding,
            ..GenerateQrCodeInput::new(InputData::text(text))
        },
        None,
    )
    .unwrap()
}

fn read(qr_code: &QrCode) -> String {
    let pixmap = qr_code.to_pixmap(Some(600));
    let codes = Scanner::load()
        .unwrap()
        .scan_rgba(
            pixmap.data(),
            pixmap.width() as usize,
            pixmap.height() as usize,
            &Default::default(),
        )
        .unwrap();
    assert_eq!(codes.len(), 1);
    codes[0].text()
}

fn preserve() -> EncodingOptions {
    EncodingOptions {
        auto_capitalize_domain: false,
        ..EncodingOptions::default()
    }
}

#[test]
fn upper_case_when_the_code_gets_smaller() {
    let text = "https://example.com";
    let as_given = generate(text, preserve());
    let smallest = generate(text, EncodingOptions::default());
    assert_eq!(as_given.version(), Version::V2);
    assert_eq!(smallest.version(), Version::V1);
    assert_eq!(read(&as_given), text);
    assert_eq!(read(&smallest), "https://EXAMPLE.COM");
}

#[test]
fn upper_case_when_the_same_size_gains_error_correction() {
    let text = "https://example.com/a";
    let pinned = |auto_capitalize_domain| EncodingOptions {
        min_version: Version::V2,
        error_correction_level: ErrorCorrectionLevel::L,
        auto_capitalize_domain,
        ..EncodingOptions::default()
    };
    let as_given = generate(text, pinned(false));
    let smallest = generate(text, pinned(true));
    assert_eq!(as_given.version(), smallest.version());
    assert!(smallest.error_correction_level() > as_given.error_correction_level());
    assert_eq!(read(&smallest), "https://EXAMPLE.COM/a");
}

#[test]
fn as_given_when_upper_case_gains_nothing() {
    // the long lower case path decides the version and level either way
    let text = "https://example.com/a/long/lower-case/path/that/sets/the/size/of/the/code";
    let as_given = generate(text, preserve());
    let smallest = generate(text, EncodingOptions::default());
    assert_eq!(as_given.version(), smallest.version());
    assert_eq!(
        as_given.error_correction_level(),
        smallest.error_correction_level()
    );
    assert_eq!(as_given.svg(), smallest.svg());
    assert_eq!(read(&smallest), text);
}

#[test]
fn upper_case_when_the_text_fits_no_other_way() {
    // at level M version 40 holds 2331 bytes but 3391 alphanumeric characters
    let text = format!("https://{}.example.com", "a".repeat(3000));
    let input = |encoding| GenerateQrCodeInput {
        encoding,
        ..GenerateQrCodeInput::new(InputData::text(text.as_str()))
    };
    assert!(QrCode::new(&input(preserve()), None).is_err());
    assert!(QrCode::new(&input(EncodingOptions::default()), None).is_ok());
}

#[test]
fn only_whole_text_web_addresses_change() {
    for text in [
        "mailto:me@example.com",
        "visit https://example.com",
        "myapp://example.com",
    ] {
        let as_given = generate(text, preserve());
        let smallest = generate(text, EncodingOptions::default());
        assert_eq!(as_given.svg(), smallest.svg(), "{text}");
    }
}
