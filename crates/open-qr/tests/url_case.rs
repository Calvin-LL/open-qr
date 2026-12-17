//! The host of a web address goes in upper case only when the code
//! gets smaller or sturdier for it.

use open_qr::generate::{ErrorCorrectionLevel, GenerateError, QrCode, Version};
use open_qr::scan::{RgbaImage, Scanner};

fn as_given(text: &str) -> QrCode {
    QrCode::builder(text)
        .auto_capitalize_domain(false)
        .build()
        .unwrap()
}

fn read(qr_code: &QrCode) -> String {
    let pixels = qr_code.to_rgba(600).unwrap();
    let image = RgbaImage::new(&pixels, 600, 600).unwrap();
    let codes = Scanner::load().unwrap().scan(image).unwrap();
    assert_eq!(codes.len(), 1);
    codes[0].text()
}

#[test]
fn upper_case_when_the_code_gets_smaller() {
    let text = "https://example.com";
    let as_given = as_given(text);
    let smallest = QrCode::new(text).unwrap();
    assert_eq!(as_given.version(), Version::V2);
    assert_eq!(smallest.version(), Version::V1);
    assert_eq!(read(&as_given), text);
    assert_eq!(read(&smallest), "https://EXAMPLE.COM");
}

#[test]
fn upper_case_when_the_same_size_gains_error_correction() {
    let text = "https://example.com/a";
    let pinned = |auto_capitalize| {
        QrCode::builder(text)
            .min_version(Version::V2)
            .auto_capitalize_domain(auto_capitalize)
            .build()
            .unwrap()
    };
    let as_given = pinned(false);
    let smallest = pinned(true);
    assert_eq!(as_given.version(), smallest.version());
    assert!(smallest.error_correction_level() > as_given.error_correction_level());
    assert_eq!(read(&smallest), "https://EXAMPLE.COM/a");
}

#[test]
fn as_given_when_upper_case_gains_nothing() {
    // the long lower case path decides the version and level either way
    let text = "https://example.com/a/long/lower-case/path/that/sets/the/size/of/the/code";
    let as_given = as_given(text);
    let smallest = QrCode::new(text).unwrap();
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
    let builder = QrCode::builder(text).min_error_correction_level(ErrorCorrectionLevel::Medium);
    assert!(builder.build().is_ok());
    assert_eq!(
        builder.auto_capitalize_domain(false).build().unwrap_err(),
        GenerateError::DataTooLarge { codes: 1 }
    );
}

#[test]
fn only_whole_text_web_addresses_change() {
    for text in [
        "mailto:me@example.com",
        "visit https://example.com",
        "myapp://example.com",
    ] {
        let as_given = as_given(text);
        let smallest = QrCode::new(text).unwrap();
        assert_eq!(as_given.svg(), smallest.svg(), "{text}");
    }
}
