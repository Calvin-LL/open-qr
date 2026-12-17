//! Text goes in a charset behind an ECI only when asked for, and only when
//! the code gets smaller or sturdier for it.

use open_qr::generate::{KanjiMode, QrCode, SegmentMode, Version};
use open_qr::scan::{RgbaImage, Scanner};

fn generate(text: &str, auto_eci: bool) -> QrCode {
    QrCode::builder(text)
        .auto_upgrade_error_correction_level(false)
        .auto_eci(auto_eci)
        .build()
        .unwrap()
}

fn modes(qr_code: &QrCode) -> Vec<SegmentMode> {
    let segments = qr_code.segments().iter();
    segments.map(|segment| segment.mode).collect()
}

/// The text as this crate's scanner and as rxing read it.
fn read(qr_code: &QrCode) -> [String; 2] {
    let pixels = qr_code.to_rgba(600).unwrap();
    let image = RgbaImage::new(&pixels, 600, 600).unwrap();
    let codes = Scanner::load().unwrap().scan(image).unwrap();
    assert_eq!(codes.len(), 1);

    let luma = pixels.chunks_exact(4).map(|pixel| pixel[1]).collect();
    let rxing = rxing::helpers::detect_in_luma_with_hints(
        luma,
        600,
        600,
        Some(rxing::BarcodeFormat::QR_CODE),
        &mut rxing::DecodeHints::default(),
    )
    .unwrap();
    [codes[0].text(), rxing.getText().to_string()]
}

#[test]
fn a_few_kanji_between_other_text_take_two_bytes_each() {
    let text = "本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024";
    let utf8 = generate(text, false);
    let smallest = generate(text, true);
    assert_eq!(utf8.version(), Version::V4);
    assert_eq!(smallest.version(), Version::V3);
    assert!(modes(&smallest).contains(&SegmentMode::Eci));
    assert!(!modes(&utf8).contains(&SegmentMode::Eci));
    for read in read(&smallest) {
        assert_eq!(read, text);
    }
}

#[test]
fn utf8_when_no_charset_gains_anything() {
    for text in [
        "plain ASCII text",
        "漢字とかな",
        "emoji 🙂 and 漢字 cannot both be Shift JIS",
        "café",
    ] {
        let utf8 = generate(text, false);
        let smallest = generate(text, true);
        assert_eq!(utf8.svg(), smallest.svg(), "{text}");
    }
}

#[test]
fn half_width_katakana_and_ascii_take_one_byte_each() {
    let text = "ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ abc ｶﾀｶﾅ";
    let utf8 = generate(text, false);
    let smallest = generate(text, true);
    assert!(smallest.version() < utf8.version());
    for read in read(&smallest) {
        assert_eq!(read, text);
    }
}

/// The ECI assignment numbers in the code.
fn ecis(qr_code: &QrCode) -> Vec<u32> {
    let segments = qr_code.segments().iter();
    segments
        .filter(|segment| segment.mode == SegmentMode::Eci)
        .map(|segment| segment.text.parse().unwrap())
        .collect()
}

#[test]
fn every_charset_is_picked_for_text_it_suits_and_reads_back() {
    // text that only fits the one charset, long enough for the saving to
    // drop a version, and the ECI it should come with
    let cases = [
        ("àéèùâêîôûçëïü ÀÉÈÙ déjà señor niño año mañana façade", 3),
        ("Zażółć gęślą jaźń ŁÓDŹ Škoda Dvořák čřžýáíé ěščřž ůú", 4),
        ("ĉĝĥĵŝŭ ĈĜĤĴŜŬ eĥoŝanĝo ĉiuĵaŭde ĉĝĥĵŝŭ ĈĜĤĴŜŬ", 5),
        ("Привет, мир! Москва, Санкт-Петербург, Новосибирск", 7),
        ("مرحبا بالعالم، القاهرة، الرياض، بغداد، دمشق", 8),
        ("Καλημέρα κόσμε, Αθήνα, Θεσσαλονίκη, Πάτρα, Ηράκλειο", 9),
        ("שלום עולם, ירושלים, תל אביב, חיפה, באר שבע", 10),
        ("İstanbul, güneş, şeker, ağaç, çiçek, ığdır, Åse, São", 11),
        ("สวัสดีชาวโลก กรุงเทพมหานคร เชียงใหม่ ภูเก็ต", 13),
        ("本日のおすすめ:抹茶ラテ 550円 (税込) 注文番号 A-1024", 20),
        ("Prix: 12,50 € chez Œuvre, „Zitat“, déjà vu, façade", 23),
        ("你好 world 北京 2026 上海 abc 广州 xyz 深圳 q", 29),
        ("안녕하세요세계서울부산대구인천광주대전울산", 25),
    ];
    for (text, eci) in cases {
        let utf8 = generate(text, false);
        let smallest = generate(text, true);
        assert!(ecis(&utf8).is_empty(), "{text}");
        assert_eq!(ecis(&smallest), [eci], "{text}");
        assert!(smallest.version() < utf8.version(), "{text}");
        for read in read(&smallest) {
            assert_eq!(read, text, "ECI {eci}");
        }
    }
}

#[test]
fn kanji_mode_can_be_turned_off() {
    let text = "東京都千代田区丸の内一丁目九番一号";
    let generate = |kanji_mode| QrCode::builder(text).kanji_mode(kanji_mode).build();
    let with_kanji = generate(KanjiMode::Auto).unwrap();
    let utf8 = generate(KanjiMode::Never).unwrap();
    assert_eq!(modes(&with_kanji), [SegmentMode::Kanji]);
    assert_eq!(modes(&utf8), [SegmentMode::Byte]);
    assert!(utf8.version() > with_kanji.version());
    for read in read(&utf8) {
        assert_eq!(read, text);
    }
}
