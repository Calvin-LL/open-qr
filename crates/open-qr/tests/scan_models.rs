use open_qr::scan::Models;

// Outputs measured using OpenCV DNN and the original Caffe weights.
#[test]
fn caffe_detector_and_super_resolution() {
    let models = Models::load().unwrap();
    let qr = [
        0x1fdd7f, 0x104c41, 0x174b5d, 0x17535d, 0x17495d, 0x105e41, 0x1fd57f, 0x1800, 0x173f4f,
        0x87d03, 0xe0bd9, 0x1c9a5, 0x1e94db, 0x124d00, 0x4987f, 0x158041, 0x13f25d, 0xfcd5d,
        0xd35d, 0x4a141, 0x9257f,
    ];
    let mut image = vec![255; 192 * 160];
    for y in 0..84 {
        for x in 0..84 {
            if qr[y / 4] & (1 << (x / 4)) != 0 {
                image[(y + 24) * 192 + 40 + x] = 0;
            }
        }
    }
    let boxes = models.detect(&image, 192, 160).unwrap();
    assert_eq!(boxes.len(), 1);
    let expected = [
        (42.754, 24.872),
        (123.877, 24.872),
        (123.877, 104.427),
        (42.754, 104.427),
    ];
    for ((x, y), (ex, ey)) in boxes[0].iter().zip(expected) {
        assert!((x - ex).abs() < 0.05 && (y - ey).abs() < 0.05, "{boxes:?}");
    }

    let gradient = (0..63).map(|i| i * 4).collect::<Vec<u8>>();
    let (pixels, w, h) = models.upscale(&gradient, 9, 7).unwrap();
    assert_eq!((w, h), (17, 13));
    let expected = [
        0u8, 2, 8, 16, 5, 42, 62, 74, 88, 70, 97, 109, 113, 132, 67, 146, 139, 164, 190, 222, 230,
        175, 189, 203, 202,
    ];
    let actual = pixels
        .chunks(w)
        .step_by(3)
        .flat_map(|row| row.iter().step_by(4));
    for (&pixel, reference) in actual.zip(expected) {
        assert!(pixel.abs_diff(reference) <= 1, "{pixel} vs {reference}");
    }
}
