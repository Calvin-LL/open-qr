//! Port of `zxing/result.{hpp,cpp}`, `common/decoder_result.hpp`,
//! `common/detector_result.hpp` and `resultpoint.{hpp,cpp}`.
//!
//! The original splits these across several reference-counted classes; this
//! port merges them into one file with value semantics.

use super::common::bitmatrix::BitMatrix;
use super::common::perspective_transform::PerspectiveTransform;
use super::qrcode::error_correction_level::ErrorCorrectionLevel;

/// Port of `ResultPoint`: a point in image coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResultPoint {
    pub x: f32,
    pub y: f32,
}

impl ResultPoint {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    /// Port of `ResultPoint::distance`.
    pub fn distance(a: &ResultPoint, b: &ResultPoint) -> f32 {
        super::common::mathutils::distance(a.x, a.y, b.x, b.y)
    }

    /// Port of `ResultPoint::orderBestPatterns`: order three finder patterns as
    /// (bottom-left, top-left, top-right).
    pub fn order_best_patterns(patterns: &mut [ResultPoint; 3]) {
        // The point opposite the longest edge is the top-left corner
        let zero_one = Self::distance(&patterns[0], &patterns[1]);
        let one_two = Self::distance(&patterns[1], &patterns[2]);
        let zero_two = Self::distance(&patterns[0], &patterns[2]);

        let (mut point_a, point_b, mut point_c);
        if one_two >= zero_one && one_two >= zero_two {
            point_b = patterns[0];
            point_a = patterns[1];
            point_c = patterns[2];
        } else if zero_two >= one_two && zero_two >= zero_one {
            point_b = patterns[1];
            point_a = patterns[0];
            point_c = patterns[2];
        } else {
            point_b = patterns[2];
            point_a = patterns[0];
            point_c = patterns[1];
        }

        // The cross product fixes the handedness
        if cross_product_z(&point_a, &point_b, &point_c) < 0.0 {
            std::mem::swap(&mut point_a, &mut point_c);
        }
        patterns[0] = point_a;
        patterns[1] = point_b;
        patterns[2] = point_c;
    }
}

/// Port of `ResultPoint::crossProductZ`.
fn cross_product_z(a: &ResultPoint, b: &ResultPoint, c: &ResultPoint) -> f32 {
    let bx = b.x;
    let by = b.y;
    ((c.x - bx) * (a.y - by)) - ((c.y - by) * (a.x - bx))
}

/// Port of `DetectorResult`: the output of the detection stage.
pub struct DetectorResult {
    pub bits: BitMatrix,
    pub points: Vec<ResultPoint>,
    pub dimension: i32,
    pub modulesize: f32,
    pub transform: PerspectiveTransform,
}

/// Port of `QRCodeDecoderMetaData`.
#[derive(Clone, Copy, Debug, Default)]
pub struct QRCodeDecoderMetaData {
    pub mirrored: bool,
}

/// The Structured Append header of a symbol that holds one part of a message
/// spread over several symbols.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StructuredAppend {
    /// Position of this symbol in the sequence, starting at 0.
    pub index: u8,
    /// How many symbols the sequence has, 1 to 16.
    pub total: u8,
    /// Every byte of the whole message XORed together, the same in every
    /// symbol of the sequence.
    pub parity: u8,
}

/// The FNC1 marker of a symbol whose message follows an industry data format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fnc1 {
    /// FNC1 in first position: GS1 data.
    Gs1,
    /// FNC1 in second position: data in a format of an AIM member, with the
    /// 8-bit application indicator that names the format.
    Aim(u8),
}

/// A contiguous slice of decoded payload bytes with its resolved IANA/WHATWG
/// character encoding label (e.g. `"utf-8"`, `"shift_jis"`, `"gb18030"`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextChunk {
    pub bytes: Vec<u8>,
    pub charset: &'static str,
}

/// Port of `DecoderResult`.
///
/// `text` holds the raw concatenated payload bytes; `text_chunks` pairs each
/// segment run with its resolved charset so platform decoders (`TextDecoder`
/// in JS/Wasm, `Charset` on Android) can decode without bundling conversion
/// tables into the Rust binary.
///
/// A `Segment` is one stretch of the data bit stream, from its mode indicator
/// to its last bit. Headers that carry no text (ECI, FNC1 and Structured
/// Append) are segments too, so the segments cover every bit before the
/// terminator.
pub struct Segment {
    pub mode_name: &'static str,
    pub start: usize,
    pub end: usize,
    /// The undecoded text of a data segment, or the name of an ECI's charset.
    pub data: Vec<u8>,
    /// The assignment number of an ECI or the application indicator of an
    /// FNC1 in second position.
    pub value: Option<i32>,
    pub charset: &'static str,
}

pub struct DecoderResult {
    #[cfg(feature = "metadata")]
    pub segments: Vec<Segment>,
    pub mask: u8,
    #[cfg(feature = "metadata")]
    pub raw_bytes: Vec<u8>,
    pub text: Vec<u8>,
    pub text_chunks: Vec<TextChunk>,
    pub ec_level: String,
    pub charset: String,
    pub qrcode_version: i32,
    pub charset_mode: String,
    pub structured_append: Option<StructuredAppend>,
    pub fnc1: Option<Fnc1>,
    pub other: Option<QRCodeDecoderMetaData>,
}

/// Port of `Result`: the complete output of one successful decode.
pub struct DecodeResult {
    #[cfg(feature = "metadata")]
    pub segments: Vec<Segment>,
    pub mask: u8,
    #[cfg(feature = "metadata")]
    pub packed_bits: Vec<u8>,
    pub text: Vec<u8>,
    pub text_chunks: Vec<TextChunk>,
    #[cfg(feature = "metadata")]
    pub raw_bytes: Vec<u8>,
    pub result_points: Vec<ResultPoint>,
    pub charset: String,
    pub qrcode_version: i32,
    pub pyramid_lv: i32,
    pub binary_method: i32,
    pub ec_level: String,
    pub charset_mode: String,
    pub structured_append: Option<StructuredAppend>,
    pub fnc1: Option<Fnc1>,
    pub scale_list: String,
    pub decode_scale: f32,
}

impl DecodeResult {
    pub fn from_grid(
        decoded: DecoderResult,
        result_points: Vec<ResultPoint>,
        #[cfg(feature = "metadata")] packed_bits: Vec<u8>,
    ) -> Self {
        Self {
            #[cfg(feature = "metadata")]
            segments: decoded.segments,
            mask: decoded.mask,
            #[cfg(feature = "metadata")]
            packed_bits,
            text: decoded.text,
            text_chunks: decoded.text_chunks,
            #[cfg(feature = "metadata")]
            raw_bytes: decoded.raw_bytes,
            result_points,
            charset: decoded.charset,
            qrcode_version: decoded.qrcode_version,
            ec_level: decoded.ec_level,
            charset_mode: decoded.charset_mode,
            structured_append: decoded.structured_append,
            fnc1: decoded.fnc1,
            pyramid_lv: 0,
            binary_method: 0,
            scale_list: String::new(),
            decode_scale: 1.0,
        }
    }

    /// Port of `Result::enlargeResultPoints`: scale coordinates back to the
    /// original image size by pyramid level.
    pub fn enlarge_result_points(&mut self, scale: i32) {
        for p in self.result_points.iter_mut() {
            p.x *= scale as f32;
            p.y *= scale as f32;
        }
    }
}

/// Equivalent of the original `(string)ecLevel` for `ErrorCorrectionLevel`.
pub fn ec_level_name(level: ErrorCorrectionLevel) -> String {
    level.name().to_string()
}
