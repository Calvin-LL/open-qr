//! Japanese text goes in Shift JIS bytes only when the code gets smaller or
//! sturdier for it.

use oqr::generate::{
    EncodingOptions, ErrorCorrectionLevel, GenerateQrCodeInput, InputData, KanjiMode, QrCode,
    ShiftJis, Version,
};
use oqr::scan::Scanner;

fn generate(text: &str, shift_jis: ShiftJis) -> QrCode {
    QrCode::new(
        &GenerateQrCodeInput {
            encoding: EncodingOptions {
                error_correction_level: ErrorCorrectionLevel::L,
                auto_upgrade_error_correction_level: false,
                shift_jis,
                ..EncodingOptions::default()
            },
            ..GenerateQrCodeInput::new(InputData::text(text))
        },
        None,
    )
    .unwrap()
}

fn modes(qr_code: &QrCode) -> Vec<String> {
    serde_json::to_value(qr_code).unwrap()["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["mode"].as_str().unwrap().to_owned())
        .collect()
}

/// The text as this crate's scanner and as rxing read it.
fn read(qr_code: &QrCode) -> [String; 2] {
    let pixmap = qr_code.to_pixmap(Some(600));
    let (width, height) = (pixmap.width(), pixmap.height());
    let codes = Scanner::load()
        .unwrap()
        .scan_rgba(pixmap.data(), width as usize, height as usize)
        .unwrap();
    assert_eq!(codes.len(), 1);

    let luma = pixmap.pixels().iter().map(|pixel| pixel.green()).collect();
    let rxing = rxing::helpers::detect_in_luma_with_hints(
        luma,
        width,
        height,
        Some(rxing::BarcodeFormat::QR_CODE),
        &mut rxing::DecodeHints::default(),
    )
    .unwrap();
    [codes[0].text(), rxing.getText().to_string()]
}

#[test]
fn a_few_kanji_between_other_text_take_two_bytes_each() {
    let text = "本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024";
    let utf8 = generate(text, ShiftJis::Never);
    let smallest = generate(text, ShiftJis::WhenSmaller);
    assert_eq!(utf8.version(), Version::V4);
    assert_eq!(smallest.version(), Version::V3);
    assert!(modes(&smallest).contains(&"eci".to_owned()));
    assert!(!modes(&utf8).contains(&"eci".to_owned()));
    for read in read(&smallest) {
        assert_eq!(read, text);
    }
}

#[test]
fn utf8_when_shift_jis_gains_nothing() {
    for text in [
        "plain ASCII text",
        "漢字とかな",
        "emoji 🙂 and 漢字 cannot both be Shift JIS",
        "café",
    ] {
        let utf8 = generate(text, ShiftJis::Never);
        let smallest = generate(text, ShiftJis::WhenSmaller);
        assert_eq!(utf8.svg(), smallest.svg(), "{text}");
    }
}

#[test]
fn half_width_katakana_and_ascii_take_one_byte_each() {
    let text = "ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ";
    let utf8 = generate(text, ShiftJis::Never);
    let smallest = generate(text, ShiftJis::WhenSmaller);
    assert!(smallest.version() < utf8.version());
    for read in read(&smallest) {
        assert_eq!(read, text);
    }
}

#[test]
fn kanji_mode_can_be_turned_off() {
    let text = "東京都千代田区丸の内一丁目九番一号";
    let input = |kanji_mode| GenerateQrCodeInput {
        encoding: EncodingOptions {
            kanji_mode,
            ..EncodingOptions::default()
        },
        ..GenerateQrCodeInput::new(InputData::text(text))
    };
    let with_kanji = QrCode::new(&input(KanjiMode::Auto), None).unwrap();
    let utf8 = QrCode::new(&input(KanjiMode::Never), None).unwrap();
    assert_eq!(modes(&with_kanji), ["kanji"]);
    assert_eq!(modes(&utf8), ["byte"]);
    assert!(utf8.version() > with_kanji.version());
    for read in read(&utf8) {
        assert_eq!(read, text);
    }
}
