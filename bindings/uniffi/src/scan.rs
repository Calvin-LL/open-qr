use crate::{BitMatrix, ErrorCorrectionLevel, Fnc1, OpenQrError, SegmentMode, StructuredAppend};
use open_qr::scan::{self, GrayImage, RgbaImage, ScanError};
use std::sync::Arc;

impl From<ScanError> for OpenQrError {
    fn from(error: ScanError) -> Self {
        match error {
            ScanError::InvalidImage(message) => Self::InvalidArgument(message),
            error => Self::Scan(error.to_string()),
        }
    }
}

/// A position in the scanned image, in pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// The corners of a code in the scanned image, as the code itself is
/// oriented.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Corners {
    pub top_left: Point,
    pub top_right: Point,
    pub bottom_right: Point,
    pub bottom_left: Point,
}

impl From<scan::Corners> for Corners {
    fn from(corners: scan::Corners) -> Self {
        let [top_left, top_right, bottom_right, bottom_left] = corners
            .to_array()
            .map(|scan::Point { x, y }| Point { x, y });
        Self {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }
}

/// One stretch of a scanned code's data bit stream, from its mode indicator
/// to its last bit.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScannedSegment {
    pub mode: SegmentMode,
    /// The text of a data segment or the charset name of an ECI. Empty for
    /// FNC1 and Structured Append, whose values are on the code.
    pub text: String,
    /// The first bit of the segment, which starts its mode indicator.
    pub start_bit: u32,
    /// The bit after the last one of the segment.
    pub end_bit: u32,
    /// The assignment number of an ECI segment.
    pub eci: Option<u32>,
    /// The application indicator of an FNC1 in second position.
    pub application_indicator: Option<u8>,
}

/// What `ScanOptions.details` adds to a scanned code.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ScanDetails {
    /// The stretches of the data bit stream, in order.
    pub segments: Vec<ScannedSegment>,
    /// The modules as they were sampled from the image.
    pub matrix: BitMatrix,
    /// What each module is for, row by row: 1 finder, 2 timing, 3 alignment,
    /// 4 format, 5 version, 6 dark module, 7 terminator, 8 padding, 9 error
    /// correction, 10 remainder, and 1000 plus its index in `segments` for
    /// the data of a segment.
    pub roles: Vec<u16>,
}

impl From<scan::ScanDetails> for ScanDetails {
    fn from(details: scan::ScanDetails) -> Self {
        Self {
            segments: details
                .segments
                .iter()
                .map(|segment| ScannedSegment {
                    mode: segment.mode.into(),
                    text: segment.text(),
                    start_bit: segment.start_bit as u32,
                    end_bit: segment.end_bit as u32,
                    eci: segment.eci,
                    application_indicator: segment.application_indicator,
                })
                .collect(),
            matrix: (&details.matrix).into(),
            roles: details.roles.iter().map(|role| role.id()).collect(),
        }
    }
}

/// One QR code found in an image.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ScannedCode {
    /// The message as text. Bytes in Shift JIS, GB18030 and other charsets
    /// are converted.
    pub text: String,
    /// The message as the bytes the code holds, before any charset
    /// conversion.
    pub bytes: Vec<u8>,
    pub corners: Corners,
    /// The symbol version, 1 to 40.
    pub version: u8,
    /// The mask pattern, 0 to 7.
    pub mask_pattern: u8,
    pub error_correction_level: ErrorCorrectionLevel,
    /// Set when the code is one part of a message split over several codes.
    pub structured_append: Option<StructuredAppend>,
    /// Set when the code marks its message as GS1 or AIM formatted data.
    pub fnc1: Option<Fnc1>,
    /// Set when `ScanOptions.details` asked for it.
    pub details: Option<ScanDetails>,
}

/// How hard the scanner works on difficult, distorted, or empty frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum Effort {
    /// Fast mode for live camera feeds and high-throughput scanning.
    Low,
    /// Near-maximum accuracy while skipping empty-frame full-frame sweeps and
    /// per-channel RGB re-scans.
    Medium,
    /// Maximum recall with every recovery pass enabled.
    High,
}

/// Settings for a single scan call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ScanOptions {
    pub effort: Effort,
    /// Also report the segments and the sampled modules of every code.
    pub details: bool,
}

/// Finds and reads the QR codes in images.
#[derive(uniffi::Object)]
pub struct Scanner {
    inner: scan::Scanner,
}

impl Scanner {
    fn scan<'a>(
        &self,
        image: impl Into<scan::Image<'a>>,
        options: ScanOptions,
    ) -> Result<Vec<ScannedCode>, OpenQrError> {
        let core_options = scan::ScanOptions {
            effort: match options.effort {
                Effort::Low => scan::Effort::Low,
                Effort::Medium => scan::Effort::Medium,
                Effort::High => scan::Effort::High,
            },
        };
        let codes = self.inner.scan_with(image, &core_options)?;
        Ok(codes
            .iter()
            .map(|code| ScannedCode {
                text: code.text(),
                bytes: code.bytes().to_vec(),
                corners: code.corners().into(),
                version: code.version(),
                mask_pattern: code.mask_pattern(),
                error_correction_level: code.error_correction_level().into(),
                structured_append: code.structured_append().map(Into::into),
                fnc1: code.fnc1().map(Into::into),
                details: options.details.then(|| code.details().into()),
            })
            .collect())
    }
}

#[uniffi::export]
impl Scanner {
    /// Loads the networks.
    #[uniffi::constructor]
    pub fn new() -> Result<Arc<Self>, OpenQrError> {
        let inner =
            scan::Scanner::load().map_err(|error| OpenQrError::ModelLoad(error.to_string()))?;
        Ok(Arc::new(Self { inner }))
    }

    /// Scans an image of 4 bytes a pixel, red, green, blue then alpha, with
    /// rows packed one after another. Alpha is ignored.
    pub fn scan_rgba(
        &self,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        options: ScanOptions,
    ) -> Result<Vec<ScannedCode>, OpenQrError> {
        self.scan(
            RgbaImage::new(&pixels, width as usize, height as usize)?,
            options,
        )
    }

    /// Scans an image of 1 byte a pixel. Each row starts `row_stride` bytes
    /// after the one before it, and the last row may stop after its `width`
    /// pixels.
    pub fn scan_gray(
        &self,
        pixels: Vec<u8>,
        width: u32,
        height: u32,
        row_stride: u32,
        options: ScanOptions,
    ) -> Result<Vec<ScannedCode>, OpenQrError> {
        let (width, height) = (width as usize, height as usize);
        self.scan(
            GrayImage::with_stride(&pixels, width, height, row_stride as usize)?,
            options,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        InputSegment, QrCode, QrData, QrOptions, StyleBase,
        generate::tests::{options, style, text},
        generate_qr_code, generate_qr_code_sequence,
    };

    const FAST: ScanOptions = ScanOptions {
        effort: Effort::Low,
        details: false,
    };

    /// The code drawn 8 pixels a module with a 4 module quiet zone.
    fn draw(qr_code: &QrCode) -> (Vec<u8>, u32) {
        let modules = usize::from(qr_code.matrix.size);
        let size = (modules + 8) * 8;
        let pixels = (0..size * size)
            .map(|pixel| (pixel % size / 8, pixel / size / 8))
            .map(|(x, y)| {
                let inside = (4..4 + modules).contains(&x) && (4..4 + modules).contains(&y);
                let dark = inside && {
                    let index = (y - 4) * modules + x - 4;
                    qr_code.matrix.packed_bits[index / 8] >> (index % 8) & 1 == 1
                };
                if dark { 0 } else { 255 }
            })
            .collect();
        (pixels, size as u32)
    }

    fn scan(qr_code: &QrCode, options: ScanOptions) -> ScannedCode {
        let (pixels, size) = draw(qr_code);
        let codes = Scanner::new()
            .unwrap()
            .scan_gray(pixels, size, size, size, options);
        let [code] = codes.unwrap().try_into().unwrap();
        code
    }

    #[test]
    fn both_pixel_formats_are_read() {
        let message = vec![0x00, 0xff, 0x80, 0x7f, 0x1d];
        let data = QrData::Bytes {
            bytes: message.clone(),
        };
        let qr_code = generate_qr_code(data, options()).unwrap();
        let (gray, size) = draw(&qr_code);
        let scanner = Scanner::new().unwrap();

        let rgba = gray.iter().flat_map(|&gray| [gray, gray, gray, 0]);
        let codes = scanner.scan_rgba(rgba.collect(), size, size, FAST).unwrap();
        assert_eq!(codes[0].bytes, message);
        assert_eq!(codes[0].version, qr_code.version);
        assert_eq!(codes[0].mask_pattern, qr_code.mask_pattern);
        assert_eq!(
            codes[0].error_correction_level,
            qr_code.error_correction_level
        );
        let (start, end) = (32.0, size as f32 - 32.0);
        for (corner, x, y) in [
            (codes[0].corners.top_left, start, start),
            (codes[0].corners.top_right, end, start),
            (codes[0].corners.bottom_right, end, end),
            (codes[0].corners.bottom_left, start, end),
        ] {
            assert!((corner.x - x).abs() < 8.0 && (corner.y - y).abs() < 8.0);
        }

        // The last row of a camera plane often stops at its last pixel
        let stride = size + 20;
        let mut padded = Vec::new();
        for row in gray.chunks_exact(size as usize) {
            padded.resize(padded.len().next_multiple_of(stride as usize), 0);
            padded.extend_from_slice(row);
        }
        let codes = scanner.scan_gray(padded, size, size, stride, FAST).unwrap();
        assert_eq!(codes[0].bytes, message);
    }

    #[test]
    fn scanned_codes_carry_their_metadata() {
        let segments = vec![
            InputSegment::Numeric {
                text: "0109506000134352".into(),
            },
            InputSegment::Auto {
                text: "hello".into(),
            },
        ];
        let qr_code = generate_qr_code(
            QrData::Segments { segments },
            QrOptions {
                fnc1: Some(Fnc1::Gs1),
                style: style(StyleBase::Square),
                ..options()
            },
        )
        .unwrap();
        assert!(scan(&qr_code, FAST).details.is_none());
        let with_details = ScanOptions {
            details: true,
            ..FAST
        };
        let code = scan(&qr_code, with_details);
        assert_eq!(code.fnc1, Some(Fnc1::Gs1));
        let details = code.details.unwrap();
        let modes: Vec<_> = details.segments.iter().map(|part| part.mode).collect();
        assert_eq!(
            modes,
            [SegmentMode::Fnc1, SegmentMode::Numeric, SegmentMode::Byte]
        );
        assert_eq!(details.segments[1].text, "0109506000134352");
        assert_eq!(details.segments[0].start_bit, 0);
        assert_eq!(details.segments[0].end_bit, details.segments[1].start_bit);
        assert_eq!(details.matrix, qr_code.matrix);
        let size = usize::from(details.matrix.size);
        assert_eq!(details.roles.len(), size * size);
        assert_eq!(details.roles[0], 1);
        // The data starts in the bottom right corner
        assert_eq!(details.roles[size * size - 1], 1000);

        let aim = Fnc1::Aim {
            application_indicator: 37,
        };
        let aim_options = QrOptions {
            fnc1: Some(aim),
            ..options()
        };
        let qr_code = generate_qr_code(text("hello"), aim_options).unwrap();
        let code = scan(&qr_code, with_details);
        assert_eq!(code.fnc1, Some(aim));
        let segments = code.details.unwrap().segments;
        assert_eq!(segments[0].application_indicator, Some(37));
    }

    #[test]
    fn sequences_round_trip() {
        let message = "A message long enough to be worth splitting. ".repeat(4);
        let sequence = generate_qr_code_sequence(text(&message), 3, options()).unwrap();
        let mut joined = String::new();
        for (index, qr_code) in (0..).zip(&sequence.codes) {
            let code = scan(qr_code, FAST);
            assert_eq!(
                code.structured_append,
                Some(StructuredAppend {
                    index,
                    total: 3,
                    parity: sequence.parity,
                })
            );
            joined += &code.text;
        }
        assert_eq!(joined, message);
    }

    #[test]
    fn short_buffers_are_errors() {
        let scanner = Scanner::new().unwrap();
        for result in [
            scanner.scan_rgba(vec![0; 399], 10, 10, FAST),
            scanner.scan_gray(vec![0; 117], 10, 10, 12, FAST),
            scanner.scan_gray(vec![0; 100], 10, 10, 9, FAST),
            scanner.scan_gray(vec![0; 16], u32::MAX, u32::MAX, u32::MAX, FAST),
        ] {
            assert!(matches!(result, Err(OpenQrError::InvalidArgument(_))));
        }
        let blank = scanner.scan_gray(vec![0; 118], 10, 10, 12, FAST);
        assert!(blank.unwrap().is_empty());
    }
}
