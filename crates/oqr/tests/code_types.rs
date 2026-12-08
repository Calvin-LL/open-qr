// Every kind of QR code the generator makes, read back with an independent
// decoder (rxing).
use oqr::generate::qr_code::QrCode;
use oqr::generate::{
    Fnc1, GenerateQrCodeInput, InputData, InputSegment, StructuredAppend, structured_append_inputs,
};
use rxing::{RXingResult, RXingResultMetadataType, RXingResultMetadataValue};

fn generate(input: &GenerateQrCodeInput) -> QrCode {
    QrCode::new(input, None).unwrap()
}

fn segments(segments: Vec<InputSegment>) -> GenerateQrCodeInput {
    GenerateQrCodeInput::new(InputData::Segments(segments))
}

fn scan(qr_code: &QrCode) -> RXingResult {
    let pixmap = qr_code.to_pixmap(Some(qr_code.module_count() as u32 * 12));
    let luma = pixmap
        .pixels()
        .iter()
        .map(|pixel| ((pixel.red() as u16 + pixel.green() as u16 + pixel.blue() as u16) / 3) as u8)
        .collect();
    rxing::helpers::detect_in_luma_with_hints(
        luma,
        pixmap.width(),
        pixmap.height(),
        Some(rxing::BarcodeFormat::QR_CODE),
        &mut rxing::DecodeHints::default().with(rxing::DecodeHintValue::TryHarder(true)),
    )
    .unwrap()
}

fn scan_text(input: &GenerateQrCodeInput) -> String {
    scan(&generate(input)).getText().to_string()
}

/// The modes of the segments the generator reports, in order.
fn segment_modes(qr_code: &QrCode) -> Vec<String> {
    serde_json::to_value(qr_code).unwrap()["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|segment| segment["mode"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn text_mixes_numeric_alphanumeric_kanji_and_byte() {
    let text = "0123456789012345 HELLO WORLD 漢字とかな lower case";
    let qr_code = generate(&GenerateQrCodeInput::new(InputData::text(text)));
    let modes = segment_modes(&qr_code);
    for mode in ["numeric", "alphanumeric", "kanji", "byte"] {
        assert!(
            modes.iter().any(|found| found == mode),
            "{mode} in {modes:?}"
        );
    }
    assert_eq!(scan(&qr_code).getText(), text);
}

#[test]
fn explicit_segments_of_every_iso_mode() {
    let input = segments(vec![
        InputSegment::Numeric("00420".into()),
        InputSegment::Alphanumeric("AC-42 $%*+./:".into()),
        InputSegment::Kanji("点茗".into()),
        InputSegment::Byte("bytes!".into()),
        InputSegment::Text("12345678text".into()),
    ]);
    assert_eq!(
        segment_modes(&generate(&input)),
        [
            "numeric",
            "alphanumeric",
            "kanji",
            "byte",
            "numeric",
            "byte"
        ]
    );
    assert_eq!(
        scan_text(&input),
        "00420AC-42 $%*+./:点茗bytes!12345678text"
    );
}

#[test]
fn raw_bytes() {
    let text = "Grüße, 世界 🌍";
    let input = GenerateQrCodeInput::new(InputData::Bytes(text.as_bytes().to_vec()));
    assert_eq!(segment_modes(&generate(&input)), ["byte"]);
    assert_eq!(scan_text(&input), text);
}

#[test]
fn nonstandard_hanzi() {
    let text = "中文二维码，你好！";
    let input = segments(vec![InputSegment::NonstandardHanzi(text.into())]);
    assert_eq!(segment_modes(&generate(&input)), ["hanzi"]);
    assert_eq!(scan_text(&input), text);
}

#[test]
fn eci_names_the_character_set_of_byte_segments() {
    // "café" in ISO-8859-1, which is not valid UTF-8
    let latin1 = segments(vec![
        InputSegment::Eci(3),
        InputSegment::Byte(vec![b'c', b'a', b'f', 0xe9]),
    ]);
    assert_eq!(segment_modes(&generate(&latin1)), ["eci", "byte"]);
    assert_eq!(scan_text(&latin1), "café");

    // one, two and three codeword designators; 26 is UTF-8, and the
    // character set can change mid-symbol
    let mixed = segments(vec![
        InputSegment::Eci(26),
        InputSegment::Byte("Café 東京 ".into()),
        InputSegment::Eci(3),
        InputSegment::Byte(vec![0xfc, 0xdf]),
    ]);
    assert_eq!(scan_text(&mixed), "Café 東京 üß");

    for assignment_number in [899, 16_383, 16_384, 999_999] {
        let qr_code = generate(&segments(vec![
            InputSegment::Eci(assignment_number),
            InputSegment::Byte(b"abc".to_vec()),
        ]));
        let segments = serde_json::to_value(&qr_code).unwrap()["segments"].clone();
        assert_eq!(segments[0]["data"], assignment_number.to_string());
        assert_eq!(
            segments[0]["bitSize"],
            if assignment_number <= 16_383 {
                4 + 16
            } else {
                4 + 24
            }
        );
    }
}

fn symbology_identifier(result: &RXingResult) -> String {
    match result
        .getRXingResultMetadata()
        .get(&RXingResultMetadataType::SYMBOLOGY_IDENTIFIER)
    {
        Some(RXingResultMetadataValue::SymbologyIdentifier(identifier)) => identifier.clone(),
        other => panic!("no symbology identifier: {other:?}"),
    }
}

#[test]
fn fnc1_gs1() {
    // (01) GTIN, (10) lot, a separator, (21) serial. No percent sign: rxing
    // mishandles the escaped one, which the unit tests cover bit by bit.
    let text = "010950110153000310ABC\u{1d}2112345";
    let input = GenerateQrCodeInput {
        fnc1: Some(Fnc1::Gs1),
        ..GenerateQrCodeInput::new(InputData::text(text))
    };
    let qr_code = generate(&input);
    // the separator stays in alphanumeric mode
    assert_eq!(
        segment_modes(&qr_code),
        ["fnc1", "numeric", "alphanumeric", "numeric"]
    );
    let result = scan(&qr_code);
    assert_eq!(result.getText(), text);
    assert_eq!(symbology_identifier(&result), "]Q3");

    // the same message as hand-picked segments, with the separator in a
    // byte segment
    let by_hand = GenerateQrCodeInput {
        fnc1: Some(Fnc1::Gs1),
        ..segments(vec![
            InputSegment::Numeric("010950110153000310".into()),
            InputSegment::Alphanumeric("ABC".into()),
            InputSegment::Byte(vec![0x1d]),
            InputSegment::Numeric("2112345".into()),
        ])
    };
    assert_eq!(scan_text(&by_hand), text);
}

#[test]
fn fnc1_aim() {
    let input = GenerateQrCodeInput {
        fnc1: Some(Fnc1::Aim(37)),
        ..GenerateQrCodeInput::new(InputData::text("AA1234BBB112text text text"))
    };
    let qr_code = generate(&input);
    assert_eq!(segment_modes(&qr_code)[0], "fnc1");
    let result = scan(&qr_code);
    assert!(result.getText().ends_with("AA1234BBB112text text text"));
    assert_eq!(symbology_identifier(&result), "]Q5");
}

/// The index and the total of the structured append header. rxing files
/// the total under its parity key and does not report the parity itself,
/// which the unit tests cover.
fn structured_append_of(result: &RXingResult) -> (i32, i32) {
    let metadata = result.getRXingResultMetadata();
    match (
        metadata.get(&RXingResultMetadataType::STRUCTURED_APPEND_SEQUENCE),
        metadata.get(&RXingResultMetadataType::STRUCTURED_APPEND_PARITY),
    ) {
        (
            Some(RXingResultMetadataValue::StructuredAppendSequence(sequence)),
            Some(RXingResultMetadataValue::StructuredAppendParity(parity)),
        ) => (*sequence, *parity),
        other => panic!("no structured append metadata: {other:?}"),
    }
}

#[test]
fn structured_append_header_on_a_single_symbol() {
    let input = GenerateQrCodeInput {
        structured_append: Some(StructuredAppend {
            index: 2,
            total: 16,
            parity: 0xa5,
        }),
        ..GenerateQrCodeInput::new(InputData::text("third of sixteen"))
    };
    let qr_code = generate(&input);
    assert_eq!(segment_modes(&qr_code), ["structured-append", "byte"]);
    let result = scan(&qr_code);
    assert_eq!(result.getText(), "third of sixteen");
    assert_eq!(structured_append_of(&result), (2, 16));
}

#[test]
fn structured_append_splits_a_message_over_symbols() {
    let text = "Structured append ➡ 🚄 12345678901234567890 SPLITS A MESSAGE over several \
                symbols, and readers put them back together 🌱."
        .repeat(3);
    let input = GenerateQrCodeInput::new(InputData::text(text.clone()));
    let single_version = serde_json::to_value(generate(&input)).unwrap()["version"].clone();

    for symbol_count in [1u8, 2, 3, 16] {
        let inputs = structured_append_inputs(&input, symbol_count).unwrap();
        assert_eq!(inputs.len(), symbol_count as usize);

        // no Kanji segments here, so the parity is that of the UTF-8
        let parity = text.bytes().fold(0, |parity, byte| parity ^ byte);
        let mut joined = String::new();
        let mut versions = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            let qr_code = generate(input);
            versions.push(serde_json::to_value(&qr_code).unwrap()["version"].clone());
            let result = scan(&qr_code);
            assert_eq!(
                input.structured_append,
                Some(StructuredAppend {
                    index: index as u8,
                    total: symbol_count,
                    parity,
                })
            );
            assert!(!segment_modes(&qr_code).contains(&"kanji".to_owned()));
            assert_eq!(
                structured_append_of(&result),
                (index as i32, symbol_count as i32)
            );
            joined.push_str(result.getText());
        }
        assert_eq!(joined, text, "{symbol_count} symbols");
        // every symbol of a sequence is the same size
        assert!(versions.iter().all(|version| *version == versions[0]));
        if symbol_count > 1 {
            assert!(versions[0].as_u64() < single_version.as_u64());
        }
    }
}

#[test]
fn structured_append_repeats_the_eci_in_every_symbol() {
    let input = GenerateQrCodeInput {
        fnc1: None,
        ..segments(vec![
            InputSegment::Eci(3),
            InputSegment::Byte(vec![0xe9; 40]),
            InputSegment::Numeric("1234567890".repeat(4)),
        ])
    };
    let inputs = structured_append_inputs(&input, 4).unwrap();
    let mut joined = String::new();
    for input in &inputs {
        let qr_code = generate(input);
        assert_eq!(segment_modes(&qr_code)[..2], ["structured-append", "eci"]);
        joined.push_str(scan(&qr_code).getText());
    }
    assert_eq!(joined, "é".repeat(40) + &"1234567890".repeat(4));
}

#[test]
fn invalid_input_is_an_error() {
    let error = |input: GenerateQrCodeInput| QrCode::new(&input, None).unwrap_err();

    assert!(error(segments(vec![InputSegment::Numeric("12a".into())])).contains("Numeric"));
    assert!(
        error(segments(vec![InputSegment::Alphanumeric("abc".into())])).contains("Alphanumeric")
    );
    assert!(error(segments(vec![InputSegment::Kanji("abc".into())])).contains("Kanji"));
    assert!(error(segments(vec![InputSegment::NonstandardHanzi("龍".into())])).contains("Hanzi"));
    assert!(
        error(segments(vec![
            InputSegment::Eci(1_000_000),
            InputSegment::Byte(vec![1])
        ]))
        .contains("ECI")
    );
    assert!(error(segments(vec![InputSegment::Eci(26)])).contains("no data"));
    assert!(error(GenerateQrCodeInput::new(InputData::Bytes(vec![]))).contains("empty"));
    assert!(error(GenerateQrCodeInput::new(InputData::Bytes(vec![0; 2954]))).contains("too large"));
    for (index, total) in [(0, 0), (2, 2), (0, 17)] {
        let input = GenerateQrCodeInput {
            structured_append: Some(StructuredAppend {
                index,
                total,
                parity: 0,
            }),
            ..GenerateQrCodeInput::new(InputData::text("x"))
        };
        assert!(error(input).to_lowercase().contains("structured append"));
    }

    let two_characters = GenerateQrCodeInput::new(InputData::text("🌀🌀"));
    assert_eq!(
        structured_append_inputs(&two_characters, 2).unwrap().len(),
        2
    );
    assert!(structured_append_inputs(&two_characters, 3).is_err());
    assert!(structured_append_inputs(&two_characters, 17).is_err());
    let too_large = GenerateQrCodeInput::new(InputData::Bytes(vec![0; 2954 * 2]));
    assert!(
        structured_append_inputs(&too_large, 2)
            .unwrap_err()
            .contains("2 QR codes")
    );
    assert_eq!(structured_append_inputs(&too_large, 3).unwrap().len(), 3);
}

#[test]
fn input_reads_from_json_with_defaults() {
    let input: GenerateQrCodeInput = serde_json::from_str(
        r#"{
            "data": { "segments": [{ "eci": 26 }, { "byte": [104, 105] }, { "text": "123" }] },
            "fnc1": { "aim": 37 },
            "structuredAppend": { "index": 0, "total": 2, "parity": 7 },
            "encoding": { "minVersion": 4, "segmentation": "uniform" },
            "style": { "backgroundPadding": 2 }
        }"#,
    )
    .unwrap();
    assert_eq!(input.fnc1, Some(Fnc1::Aim(37)));
    let qr_code = generate(&input);
    assert_eq!(serde_json::to_value(&qr_code).unwrap()["version"], 4);
    assert_eq!(
        segment_modes(&qr_code),
        ["structured-append", "eci", "fnc1", "byte", "numeric"]
    );

    let hanzi: GenerateQrCodeInput =
        serde_json::from_str(r#"{ "data": { "segments": [{ "nonstandard-hanzi": "中文" }] } }"#)
            .unwrap();
    assert_eq!(segment_modes(&generate(&hanzi)), ["hanzi"]);

    let gs1: GenerateQrCodeInput =
        serde_json::from_str(r#"{ "data": { "text": "0101234567890128" }, "fnc1": "gs1" }"#)
            .unwrap();
    assert_eq!(gs1.fnc1, Some(Fnc1::Gs1));
}
