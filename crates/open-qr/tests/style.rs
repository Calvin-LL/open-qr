//! A style read from JSON names a base and only what it changes.
#![cfg(feature = "generate")]

use open_qr::generate::{GenerateQrCodeInput, QrCode, Style};

fn svg_of(style_json: &str) -> String {
    let json = format!(r#"{{"data": {{"text": "hello"}}, "style": {style_json}}}"#);
    let input: GenerateQrCodeInput = serde_json::from_str(&json).unwrap();
    QrCode::new(&input, None).unwrap().svg().to_owned()
}

fn svg_with(style: Style) -> String {
    let input: GenerateQrCodeInput =
        serde_json::from_str(r#"{"data": {"text": "hello"}}"#).unwrap();
    QrCode::new(&GenerateQrCodeInput { style, ..input }, None)
        .unwrap()
        .svg()
        .to_owned()
}

#[test]
fn an_empty_style_is_the_default() {
    assert_eq!(svg_of("{}"), svg_with(Style::default()));
    assert_eq!(svg_of("null"), svg_with(Style::default()));
    assert_eq!(svg_of(r#"{"base": "rounded"}"#), svg_with(Style::default()));
}

#[test]
fn the_base_can_be_the_plain_code() {
    assert_eq!(svg_of(r#"{"base": "square"}"#), svg_with(Style::square()));
    assert_ne!(svg_with(Style::square()), svg_with(Style::default()));
}

#[test]
fn one_field_of_one_part_changes_only_that() {
    let blue = svg_of(r##"{"modules": {"color": "#1d4ed8"}}"##);
    let default = svg_with(Style::default());
    assert_ne!(blue, default);
    assert_eq!(blue.replace("#1d4ed8", "#000000").len(), default.len());
    assert!(blue.to_lowercase().contains("1d4ed8"));

    // the same override with every field of the part spelled out
    let spelled_out = svg_of(
        r##"{"modules": {"color": "#1d4ed8", "topLeftRadius": 0.4, "topRightRadius": 0.4,
            "bottomRightRadius": 0.4, "bottomLeftRadius": 0.4}}"##,
    );
    assert_eq!(blue, spelled_out);
}

#[test]
fn parts_are_overridden_on_top_of_the_base() {
    let rounded_finders = svg_of(
        r#"{"base": "square", "finderOuter": {"topLeftRadius": 2.8, "topRightRadius": 2.8,
            "bottomRightRadius": 2.8, "bottomLeftRadius": 2.8}, "backgroundPadding": 2}"#,
    );
    assert_ne!(rounded_finders, svg_with(Style::square()));
    assert_ne!(rounded_finders, svg_with(Style::default()));
}

#[test]
fn unknown_bases_are_errors() {
    let json = r#"{"data": {"text": "hello"}, "style": {"base": "wavy"}}"#;
    assert!(serde_json::from_str::<GenerateQrCodeInput>(json).is_err());
}
