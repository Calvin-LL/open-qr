// Every kind of QR code the generator makes, read back with an independent
// decoder (rxing).
use open_qr::generate::{
    Fnc1, GenerateError, InputSegment, QrCode, QrCodeBuilder, QrCodeSequence, SegmentMode,
    StructuredAppend,
};
use rxing::{RXingResult, RXingResultMetadataType, RXingResultMetadataValue};

fn scan(qr_code: &QrCode) -> RXingResult {
    let size = qr_code.module_count() as u32 * 12;
    let pixels = qr_code.to_rgba(size).unwrap();
    let luma = pixels.chunks_exact(4).map(|pixel| pixel[1]).collect();
    rxing::helpers::detect_in_luma_with_hints(
        luma,
        size,
        size,
        Some(rxing::BarcodeFormat::QR_CODE),
        &mut rxing::DecodeHints::default().with(rxing::DecodeHintValue::TryHarder(true)),
    )
    .unwrap()
}

fn scan_text(qr_code: &QrCode) -> String {
    scan(qr_code).getText().to_string()
}

/// The modes of the segments the generator reports, in order.
fn segment_modes(qr_code: &QrCode) -> Vec<SegmentMode> {
    let segments = qr_code.segments().iter();
    segments.map(|segment| segment.mode).collect()
}

#[test]
fn text_mixes_numeric_alphanumeric_kanji_and_byte() {
    let text = "0123456789012345 HELLO WORLD 漢字とかな lower case";
    let qr_code = QrCode::new(text).unwrap();
    let modes = segment_modes(&qr_code);
    for mode in [
        SegmentMode::Numeric,
        SegmentMode::Alphanumeric,
        SegmentMode::Kanji,
        SegmentMode::Byte,
    ] {
        assert!(modes.contains(&mode), "{mode:?} in {modes:?}");
    }
    assert_eq!(scan_text(&qr_code), text);
}

#[test]
fn explicit_segments_of_every_iso_mode() {
    let qr_code = QrCode::new(vec![
        InputSegment::Numeric("00420".into()),
        InputSegment::Alphanumeric("AC-42 $%*+./:".into()),
        InputSegment::Kanji("点茗".into()),
        InputSegment::Byte("bytes!".into()),
        InputSegment::Auto("12345678text".into()),
    ])
    .unwrap();
    assert_eq!(
        segment_modes(&qr_code),
        [
            SegmentMode::Numeric,
            SegmentMode::Alphanumeric,
            SegmentMode::Kanji,
            SegmentMode::Byte,
            SegmentMode::Numeric,
            SegmentMode::Byte,
        ]
    );
    assert_eq!(
        scan_text(&qr_code),
        "00420AC-42 $%*+./:点茗bytes!12345678text"
    );
}

#[test]
fn raw_bytes() {
    let text = "Grüße, 世界 🌍";
    let qr_code = QrCode::new(text.as_bytes()).unwrap();
    assert_eq!(segment_modes(&qr_code), [SegmentMode::Byte]);
    assert_eq!(scan_text(&qr_code), text);
}

#[test]
fn hanzi() {
    let text = "中文二维码，你好！";
    let qr_code = QrCode::new(vec![InputSegment::Hanzi(text.into())]).unwrap();
    assert_eq!(segment_modes(&qr_code), [SegmentMode::Hanzi]);
    assert_eq!(scan_text(&qr_code), text);
}

#[test]
fn eci_names_the_character_set_of_byte_segments() {
    // "café" in ISO-8859-1, which is not valid UTF-8
    let latin1 = QrCode::new(vec![
        InputSegment::Eci(3),
        InputSegment::Byte(vec![b'c', b'a', b'f', 0xe9]),
    ])
    .unwrap();
    assert_eq!(
        segment_modes(&latin1),
        [SegmentMode::Eci, SegmentMode::Byte]
    );
    assert_eq!(scan_text(&latin1), "café");

    // one, two and three codeword designators; 26 is UTF-8, and the
    // character set can change mid-symbol
    let mixed = QrCode::new(vec![
        InputSegment::Eci(26),
        InputSegment::Byte("Café 東京 ".into()),
        InputSegment::Eci(3),
        InputSegment::Byte(vec![0xfc, 0xdf]),
    ]);
    assert_eq!(scan_text(&mixed.unwrap()), "Café 東京 üß");

    for assignment_number in [899, 16_383, 16_384, 999_999] {
        let qr_code = QrCode::new(vec![
            InputSegment::Eci(assignment_number),
            InputSegment::Byte(b"abc".to_vec()),
        ])
        .unwrap();
        let eci = &qr_code.segments()[0];
        assert_eq!(eci.text, assignment_number.to_string());
        assert_eq!(
            eci.bit_count,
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
    let qr_code = QrCode::builder(text).fnc1(Fnc1::Gs1).build().unwrap();
    // the separator stays in alphanumeric mode
    assert_eq!(
        segment_modes(&qr_code),
        [
            SegmentMode::Fnc1,
            SegmentMode::Numeric,
            SegmentMode::Alphanumeric,
            SegmentMode::Numeric,
        ]
    );
    let result = scan(&qr_code);
    assert_eq!(result.getText(), text);
    assert_eq!(symbology_identifier(&result), "]Q3");

    // the same message as hand-picked segments, with the separator in a
    // byte segment
    let by_hand = QrCode::builder(vec![
        InputSegment::Numeric("010950110153000310".into()),
        InputSegment::Alphanumeric("ABC".into()),
        InputSegment::Byte(vec![0x1d]),
        InputSegment::Numeric("2112345".into()),
    ])
    .fnc1(Fnc1::Gs1)
    .build()
    .unwrap();
    assert_eq!(scan_text(&by_hand), text);
}

#[test]
fn fnc1_aim() {
    let qr_code = QrCode::builder("AA1234BBB112text text text")
        .fnc1(Fnc1::Aim(37))
        .build()
        .unwrap();
    assert_eq!(segment_modes(&qr_code)[0], SegmentMode::Fnc1);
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
fn structured_append_header_on_a_single_code() {
    let qr_code = QrCode::builder("third of sixteen")
        .structured_append(StructuredAppend {
            index: 2,
            total: 16,
            parity: 0xa5,
        })
        .build()
        .unwrap();
    assert_eq!(
        segment_modes(&qr_code),
        [SegmentMode::StructuredAppend, SegmentMode::Byte]
    );
    let result = scan(&qr_code);
    assert_eq!(result.getText(), "third of sixteen");
    assert_eq!(structured_append_of(&result), (2, 16));
}

#[test]
fn a_sequence_splits_a_message_over_codes() {
    let text = "Structured append ➡ 🚄 12345678901234567890 SPLITS A MESSAGE over several \
                symbols, and readers put them back together 🌱."
        .repeat(3);
    let single_version = QrCode::new(text.as_str()).unwrap().version();

    for count in [1u8, 2, 3, 16] {
        let sequence = QrCodeSequence::new(text.as_str(), count).unwrap();
        assert_eq!(sequence.codes().len(), count as usize);
        // no Kanji segments here, so the parity is that of the UTF-8
        assert_eq!(
            sequence.parity(),
            text.bytes().fold(0, |parity, byte| parity ^ byte)
        );

        let mut joined = String::new();
        for (index, qr_code) in sequence.codes().iter().enumerate() {
            let modes = segment_modes(qr_code);
            assert_eq!(modes[0], SegmentMode::StructuredAppend);
            assert!(!modes.contains(&SegmentMode::Kanji));
            // every code of a sequence is the same size
            assert_eq!(qr_code.version(), sequence.codes()[0].version());
            if count > 1 {
                assert!(qr_code.version() < single_version);
            }
            let result = scan(qr_code);
            assert_eq!(structured_append_of(&result), (index as i32, count as i32));
            joined.push_str(result.getText());
        }
        assert_eq!(joined, text, "{count} codes");
    }
}

#[test]
fn structured_append_repeats_the_eci_in_every_code() {
    let segments = vec![
        InputSegment::Eci(3),
        InputSegment::Byte(vec![0xe9; 40]),
        InputSegment::Numeric("1234567890".repeat(4)),
    ];
    let mut joined = String::new();
    for qr_code in QrCodeSequence::new(segments, 4).unwrap() {
        assert_eq!(
            segment_modes(&qr_code)[..2],
            [SegmentMode::StructuredAppend, SegmentMode::Eci]
        );
        joined.push_str(&scan_text(&qr_code));
    }
    assert_eq!(joined, "é".repeat(40) + &"1234567890".repeat(4));
}

#[test]
fn data_that_cannot_be_encoded_is_an_error() {
    for (segments, mentions) in [
        (vec![InputSegment::Numeric("12a".into())], "Numeric"),
        (
            vec![InputSegment::Alphanumeric("abc".into())],
            "Alphanumeric",
        ),
        (vec![InputSegment::Kanji("abc".into())], "Kanji"),
        (vec![InputSegment::Hanzi("龍".into())], "Hanzi"),
        (
            vec![InputSegment::Eci(1_000_000), InputSegment::Byte(vec![1])],
            "ECI",
        ),
        (vec![InputSegment::Eci(26)], "no data"),
        (vec![], "empty"),
        (vec![InputSegment::Auto(String::new())], "no data"),
    ] {
        match QrCode::new(segments) {
            Err(GenerateError::InvalidData(message)) => assert!(message.contains(mentions)),
            other => panic!("{mentions}: {other:?}"),
        }
    }
    assert!(matches!(
        QrCode::new(""),
        Err(GenerateError::InvalidData(_))
    ));
    assert_eq!(
        QrCode::new(vec![0; 2954]).unwrap_err(),
        GenerateError::DataTooLarge { codes: 1 }
    );
}

#[test]
fn messages_that_cannot_be_split_are_errors() {
    for (index, total) in [(0, 0), (2, 2), (0, 17)] {
        let structured_append = StructuredAppend {
            index,
            total,
            parity: 0,
        };
        assert!(matches!(
            QrCode::builder("x")
                .structured_append(structured_append)
                .build(),
            Err(GenerateError::InvalidOption(_))
        ));
    }

    let two_characters = "🌀🌀";
    assert!(QrCodeSequence::new(two_characters, 2).is_ok());
    assert!(QrCodeSequence::new(two_characters, 3).is_err());
    assert!(QrCodeSequence::new(two_characters, 0).is_err());
    assert!(QrCodeSequence::new(two_characters, 17).is_err());
    let too_large = vec![0; 2954 * 2];
    assert_eq!(
        QrCodeSequence::new(too_large.as_slice(), 2).unwrap_err(),
        GenerateError::DataTooLarge { codes: 2 }
    );
    assert!(QrCodeSequence::new(too_large, 3).is_ok());
}

#[test]
fn a_builder_reads_from_json_with_defaults() {
    fn build(json: &str) -> QrCode {
        let builder: QrCodeBuilder = serde_json::from_str(json).unwrap();
        builder.build().unwrap()
    }

    let qr_code = build(
        r#"{
            "data": { "segments": [{ "eci": 26 }, { "byte": [104, 105] }, { "auto": "123" }] },
            "fnc1": { "aim": 37 },
            "structuredAppend": { "index": 0, "total": 2, "parity": 7 },
            "encoding": { "minVersion": 4, "segmentation": "uniform" },
            "style": { "backgroundPadding": 2 }
        }"#,
    );
    assert_eq!(qr_code.version() as u8, 4);
    assert_eq!(
        segment_modes(&qr_code),
        [
            SegmentMode::StructuredAppend,
            SegmentMode::Eci,
            SegmentMode::Fnc1,
            SegmentMode::Byte,
            SegmentMode::Numeric,
        ]
    );
    assert_eq!(qr_code.segments()[2].text, "37");

    let hanzi = build(r#"{ "data": { "segments": [{ "hanzi": "中文" }] } }"#);
    assert_eq!(segment_modes(&hanzi), [SegmentMode::Hanzi]);

    let gs1 = build(r#"{ "data": { "text": "0101234567890128" }, "fnc1": "gs1" }"#);
    assert_eq!(segment_modes(&gs1)[0], SegmentMode::Fnc1);
}
