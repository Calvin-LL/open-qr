#[cfg(feature = "metadata")]
use crate::scan::ScanDetails;
use crate::scan::models::{Models, Quad};
use crate::scan::wxing::{
    binarizer::{Binarizer, BinarizerKind},
    common::unicomblock::UnicomBlock,
    luminance_source::ImgSource,
    qrcode::{
        detector::finder_pattern::FinderPattern,
        qrcode_reader::{GridCandidate, QRCodeReader},
    },
    result::{DecodeResult, TextChunk},
};
use crate::scan::{GrayImage, Image, RgbaImage, ScanError};
use crate::symbol::{ErrorCorrectionLevel, Fnc1, StructuredAppend};
use cvlite::{Interpolation, resize};
use std::sync::{Arc, Mutex};

/// A point in an image, in pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

/// The corners of a code in an image, named as the code itself is oriented:
/// `top_left` is the corner whose finder has another finder on both of its
/// sides, wherever that is in the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corners {
    pub top_left: Point,
    pub top_right: Point,
    pub bottom_right: Point,
    pub bottom_left: Point,
}

impl Corners {
    /// The corners as an outline to draw, clockwise around the code from its
    /// top left corner.
    pub fn to_array(self) -> [Point; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

/// One QR code found in an image.
#[derive(Debug, Clone)]
pub struct Code {
    decoded: DecodeResult,
    corners: Quad,
}

impl Code {
    /// The message. Bytes in another charset than UTF-8 (named by an ECI or
    /// guessed for Shift JIS and GB18030) are converted with the `charsets`
    /// feature and read as lossy UTF-8 without it.
    pub fn text(&self) -> String {
        self.decoded
            .text_chunks
            .iter()
            .map(|chunk| decode_bytes(&chunk.bytes, chunk.charset))
            .collect()
    }

    /// The message as the bytes the symbol holds, before any charset
    /// conversion.
    pub fn bytes(&self) -> &[u8] {
        &self.decoded.text
    }

    /// The symbol version, 1 to 40.
    pub fn version(&self) -> u8 {
        self.decoded.qrcode_version as u8
    }

    /// The mask pattern, 0 to 7.
    pub fn mask_pattern(&self) -> u8 {
        self.decoded.mask
    }

    pub fn error_correction_level(&self) -> ErrorCorrectionLevel {
        match self.decoded.ec_level.as_str() {
            "L" => ErrorCorrectionLevel::Low,
            "M" => ErrorCorrectionLevel::Medium,
            "Q" => ErrorCorrectionLevel::Quartile,
            _ => ErrorCorrectionLevel::High,
        }
    }

    /// Where the code is in the image.
    pub fn corners(&self) -> Corners {
        let [top_left, top_right, bottom_right, bottom_left] =
            self.corners.map(|(x, y)| Point { x, y });
        Corners {
            top_left,
            top_right,
            bottom_right,
            bottom_left,
        }
    }

    /// The segments, the sampled modules and what each module is for.
    #[cfg(feature = "metadata")]
    pub fn details(&self) -> ScanDetails {
        ScanDetails::new(&self.decoded)
    }

    /// The message before its charset conversion, for the JavaScript binding,
    /// which converts it with the browser's `TextDecoder`.
    #[doc(hidden)]
    pub fn text_chunks(&self) -> &[TextChunk] {
        &self.decoded.text_chunks
    }

    /// Set when the code is one part of a message split over several codes.
    pub fn structured_append(&self) -> Option<StructuredAppend> {
        self.decoded.structured_append
    }

    /// Set when the code marks its message as GS1 or AIM formatted data.
    pub fn fnc1(&self) -> Option<Fnc1> {
        self.decoded.fnc1
    }
}

/// Bytes 0x80 to 0xff of code page 437.
const CP437_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// Decodes the charsets an ECI can name that WHATWG decoders (`encoding_rs`,
/// `TextDecoder`) do not have: `ibm437` (ECI 0 and 2), `utf-32be` (34),
/// `utf-32le` (35) and `binary` (899), whose bytes become the code points of
/// the same value. `None` for every other label.
pub fn decode_beyond_whatwg(bytes: &[u8], charset: &str) -> Option<String> {
    let utf32 = |from_bytes: fn([u8; 4]) -> u32| {
        bytes
            .chunks(4)
            .map(|chunk| {
                <[u8; 4]>::try_from(chunk)
                    .ok()
                    .and_then(|chunk| char::from_u32(from_bytes(chunk)))
                    .unwrap_or(char::REPLACEMENT_CHARACTER)
            })
            .collect()
    };
    Some(match charset {
        "ibm437" => bytes
            .iter()
            .map(|&byte| match byte {
                0..0x80 => byte as char,
                _ => CP437_HIGH
                    .chars()
                    .nth(byte as usize - 0x80)
                    .expect("the table has 128 characters"),
            })
            .collect(),
        "utf-32be" => utf32(u32::from_be_bytes),
        "utf-32le" => utf32(u32::from_le_bytes),
        "binary" => bytes.iter().map(|&byte| byte as char).collect(),
        _ => return None,
    })
}

/// Converts `bytes` from the charset with the given label to a string: a
/// WHATWG label, or one `decode_beyond_whatwg` takes.
pub fn decode_bytes(bytes: &[u8], charset: &str) -> String {
    if let Some(text) = decode_beyond_whatwg(bytes, charset) {
        return text;
    }
    #[cfg(feature = "charsets")]
    if let Some(encoding) = encoding_rs::Encoding::for_label(charset.as_bytes()) {
        return encoding.decode(bytes).0.into_owned();
    }
    let _ = charset;
    let content = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    String::from_utf8_lossy(content).into_owned()
}

/// How hard the scanner works on difficult, distorted, or empty frames.
///
/// Higher effort recovers more damaged, curved, blurred, and low-contrast
/// symbols at the cost of higher latency, especially on frames where no code
/// is found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effort {
    /// Neural detector with a single fast binarizer and subpixel grayscale
    /// resampling. Best for live camera feeds and high-throughput scanning.
    Low,
    /// Full per-candidate recovery (super-resolution, all binarizers, curved
    /// and tilted decoders, damaged-finder recovery, and multi-code passes),
    /// skipping empty-frame full-frame sweeps and per-channel RGB re-scans.
    Medium,
    /// Every recovery pass, including empty-frame full-frame fallbacks and
    /// per-channel RGB re-scans. This is the default.
    #[default]
    High,
}

/// Settings for a single scan call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScanOptions {
    /// How hard the scanner works before giving up on a frame. Defaults to
    /// [`Effort::High`].
    pub effort: Effort,
}

struct DecodeState {
    reader: QRCodeReader,
    block: UnicomBlock,
}

impl DecodeState {
    fn new() -> Self {
        Self {
            reader: QRCodeReader::new(),
            block: UnicomBlock::new(0, 0),
        }
    }

    fn decode_image_with(
        &mut self,
        pixels: Arc<Vec<u8>>,
        width: usize,
        height: usize,
        projective: bool,
        binarizers: &[BinarizerKind],
    ) -> (
        Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>>,
        Vec<GridCandidate>,
    ) {
        if width <= 20 || height <= 20 {
            return (None, Vec::new());
        }
        self.block.reset_for(height, width);
        self.reader.clear_candidates();
        for &kind in binarizers {
            let source = ImgSource::new(Arc::clone(&pixels), width, height);
            let mut binarizer = Binarizer::new(source, kind);
            let results = if projective {
                self.reader
                    .decode_projective(&mut binarizer, &mut self.block, true)
            } else {
                self.reader.decode(&mut binarizer, &mut self.block, true)
            };
            if !results.is_empty() {
                self.reader.clear_candidates();
                let binary_method = kind as i32;
                let out = results
                    .into_iter()
                    .filter(|r| r.result_points.len() >= 4)
                    .map(|mut r| {
                        r.binary_method = binary_method;
                        let pts = [
                            r.result_points[1],
                            r.result_points[2],
                            r.result_points[3],
                            r.result_points[0],
                        ];
                        (r, pts)
                    })
                    .collect();
                return (Some(out), Vec::new());
            }
        }
        (None, self.reader.take_candidates())
    }

    fn decode_image(
        &mut self,
        pixels: Arc<Vec<u8>>,
        width: usize,
        height: usize,
        effort: Effort,
    ) -> (
        Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>>,
        Vec<GridCandidate>,
    ) {
        let binarizers: &[BinarizerKind] = match effort {
            Effort::Low => &[BinarizerKind::Hybrid],
            Effort::Medium | Effort::High => &BinarizerKind::ROTATE_ORDER,
        };
        self.decode_image_with(pixels, width, height, false, binarizers)
    }

    fn decode_image_projective(
        &mut self,
        pixels: Arc<Vec<u8>>,
        width: usize,
        height: usize,
    ) -> (
        Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>>,
        Vec<GridCandidate>,
    ) {
        self.decode_image_with(pixels, width, height, true, &BinarizerKind::ROTATE_ORDER)
    }

    fn wrap_single_result(
        mut r: DecodeResult,
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if r.result_points.len() < 4 {
            return None;
        }
        r.binary_method = -1;
        let pts = [
            r.result_points[1],
            r.result_points[2],
            r.result_points[3],
            r.result_points[0],
        ];
        Some(vec![(r, pts)])
    }

    fn decode_grayscale(
        &mut self,
        pixels: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if candidates.is_empty() {
            return None;
        }
        let r = self
            .reader
            .decode_grayscale_candidates(pixels, width, height, candidates)?;
        Self::wrap_single_result(r)
    }

    fn decode_grayscale_fast(
        &mut self,
        pixels: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if candidates.is_empty() {
            return None;
        }
        let r = self
            .reader
            .decode_grayscale_fast(pixels, width, height, candidates)?;
        Self::wrap_single_result(r)
    }

    fn decode_grayscale_soft(
        &mut self,
        pixels: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if candidates.is_empty() {
            return None;
        }
        let r = self
            .reader
            .decode_grayscale_soft(pixels, width, height, candidates)?;
        Self::wrap_single_result(r)
    }

    fn decode_two_finder(
        &mut self,
        pixels: &[u8],
        width: usize,
        height: usize,
        finders: &[(FinderPattern, bool)],
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if finders.len() < 2 {
            return None;
        }
        let mut r = self
            .reader
            .decode_two_finder_candidates(pixels, width, height, finders)?;
        if r.result_points.len() < 4 {
            return None;
        }
        r.binary_method = -1;
        let pts = [
            r.result_points[1],
            r.result_points[2],
            r.result_points[3],
            r.result_points[0],
        ];
        Some(vec![(r, pts)])
    }

    fn decode_nonplanar(
        &mut self,
        pixels: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>> {
        if candidates.is_empty() {
            return None;
        }
        let mut r = self
            .reader
            .decode_nonplanar_candidates(pixels, width, height, candidates)?;
        if r.result_points.len() < 4 {
            return None;
        }
        r.binary_method = -1;
        let pts = [
            r.result_points[1],
            r.result_points[2],
            r.result_points[3],
            r.result_points[0],
        ];
        Some(vec![(r, pts)])
    }

    fn decode_rgba(
        &mut self,
        rgba: &[u8],
        width: usize,
        height: usize,
        candidates: &[(f32, f32, f32, GridCandidate)],
    ) -> Option<Code> {
        let (mut r, scale, ox, oy) = self
            .reader
            .decode_rgba_candidates(rgba, width, height, candidates)?;
        if r.result_points.len() < 4 {
            return None;
        }
        r.binary_method = -1;
        let pts = [
            r.result_points[1],
            r.result_points[2],
            r.result_points[3],
            r.result_points[0],
        ];
        let corners: Quad = pts.map(|p| (p.x / scale + ox, p.y / scale + oy));
        Some(Code {
            decoded: r,
            corners,
        })
    }
}

pub struct Scanner {
    models: Models,
    gray_buf: Mutex<Vec<u8>>,
    decode: Mutex<DecodeState>,
}

impl Scanner {
    /// Loads the detector and super-resolution networks.
    pub fn load() -> Result<Self, ScanError> {
        Ok(Self {
            models: Models::load().map_err(ScanError::Model)?,
            gray_buf: Mutex::new(Vec::new()),
            decode: Mutex::new(DecodeState::new()),
        })
    }

    /// Finds and reads every QR code in a [`GrayImage`] or an [`RgbaImage`].
    pub fn scan<'a>(&self, image: impl Into<Image<'a>>) -> Result<Vec<Code>, ScanError> {
        self.scan_with(image, &ScanOptions::default())
    }

    /// Like [`Scanner::scan`], with options.
    pub fn scan_with<'a>(
        &self,
        image: impl Into<Image<'a>>,
        options: &ScanOptions,
    ) -> Result<Vec<Code>, ScanError> {
        match image.into() {
            Image::Gray(image) => self.scan_gray(image, options),
            Image::Rgba(image) => self.scan_rgba(image, options),
        }
        .map_err(ScanError::Model)
    }

    /// Scans pixels of one byte each whose rows follow one another without
    /// padding.
    fn scan_gray_packed(
        &self,
        gray: &[u8],
        width: usize,
        height: usize,
        options: &ScanOptions,
    ) -> Result<Vec<Code>, String> {
        let mut unused = Vec::new();
        self.scan_gray_inner(gray, width, height, options.effort, None, &mut unused)
    }

    fn scan_gray_inner(
        &self,
        gray: &[u8],
        width: usize,
        height: usize,
        effort: Effort,
        save_candidates: Option<bool>,
        saved: &mut Vec<(f32, f32, f32, GridCandidate)>,
    ) -> Result<Vec<Code>, String> {
        let collect = save_candidates.unwrap_or(false);
        if width >= 21 && height >= 21 && width.max(height) <= 180 {
            if width.checked_mul(height) != Some(gray.len()) {
                return Err("Image dimensions do not match the grayscale buffer".into());
            }
            let mut decode = self
                .decode
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let mut codes = Vec::new();
            decode_small_image(
                &mut decode,
                gray,
                width,
                height,
                effort,
                &mut codes,
                if collect { Some(saved) } else { None },
            );
            // At High effort, if nearest-neighbor upscaling missed (for example
            // when a 1-ppm bitmap binarizes better at native scale with a padded
            // quiet zone), retry once unscaled with a quiet-zone margin.
            if codes.is_empty() && effort == Effort::High {
                let pad = (width.min(height) / 12).clamp(16, 48);
                let (pad_data, pw, ph) = pad_quiet_zone(gray, width, height, pad);
                let pad_pixels = Arc::new(pad_data);
                let (results, pad_cands) =
                    decode.decode_image(Arc::clone(&pad_pixels), pw, ph, effort);
                let decoded =
                    results.or_else(|| decode.decode_grayscale(&pad_pixels, pw, ph, &pad_cands));
                if let Some(results) = decoded {
                    let offset = -(pad as f32);
                    push_results(&mut codes, results, 1.0, offset, offset);
                } else if collect {
                    let offset = -(pad as f32);
                    for c in pad_cands {
                        saved.push((1.0, offset, offset, c));
                    }
                }
            }
            return Ok(codes);
        }
        let candidates = self.models.detect(gray, width, height)?;
        let mut decode = self
            .decode
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut codes = Vec::new();
        if !candidates.is_empty() {
            self.decode_candidates(
                &mut decode,
                gray,
                width,
                height,
                &candidates,
                effort,
                &mut codes,
                if collect { Some(saved) } else { None },
            )?;
        }

        if codes.is_empty() && effort == Effort::High && width >= 21 && height >= 21 {
            // When the neural detector finds nothing (for example circular
            // or dotted finder patterns, or very low contrast) or only
            // boxes a fragment of a larger symbol, try classical +
            // grayscale decoding on area-downscaled full frames unless an
            // earlier crop already covered most of the frame.
            let frame_covered = candidates.iter().any(|c| {
                let [x0, y0, x1, y1] = quad_bounds(c);
                (x1 - x0) >= width as f32 * 0.65 && (y1 - y0) >= height as f32 * 0.65
            });
            if !frame_covered {
                decode_full_frame_fallback(
                    &mut decode,
                    gray,
                    width,
                    height,
                    candidates.is_empty(),
                    &mut codes,
                    if collect { Some(saved) } else { None },
                );
            }
        }

        // On multi-code frames, densely packed symbols can fall inside the SSD
        // detector's dilated receptive field and suppress neighboring codes
        // below the confidence threshold. Erase already-decoded polygons on a
        // scratch copy and re-detect until no new symbols appear, decoding on
        // the masked image so already-found codes do not shadow remaining ones.
        if effort != Effort::Low && codes.len() >= 2 {
            let mut masked = gray.to_vec();
            let mut masked_count = 0usize;
            for _ in 0..4 {
                for code in &codes[masked_count..] {
                    mask_code_polygon(&mut masked, width, height, &code.corners);
                }
                masked_count = codes.len();
                let next_candidates = self.models.detect(&masked, width, height)?;
                let fresh: Vec<Quad> = next_candidates
                    .into_iter()
                    .filter(|cand| !codes.iter().any(|c| mostly_covered_by(cand, &c.corners)))
                    .collect();
                if fresh.is_empty() {
                    break;
                }
                let prev_len = codes.len();
                self.decode_candidates(
                    &mut decode,
                    &masked,
                    width,
                    height,
                    &fresh,
                    effort,
                    &mut codes,
                    None,
                )?;
                if codes.len() == prev_len {
                    break;
                }
            }
        }
        Ok(codes)
    }

    #[allow(clippy::too_many_arguments)]
    fn decode_candidates(
        &self,
        decode: &mut DecodeState,
        gray: &[u8],
        width: usize,
        height: usize,
        candidates: &[Quad],
        effort: Effort,
        codes: &mut Vec<Code>,
        mut saved: Option<&mut Vec<(f32, f32, f32, GridCandidate)>>,
    ) -> Result<(), String> {
        const MAX_HEAVY_FALLBACKS: usize = 4;
        let allow_heavy = effort != Effort::Low;
        let mut heavy_fallbacks = 0usize;
        let mut seen_crops: Vec<(i32, i32, usize, usize)> = Vec::new();
        let mut frame_finders: Vec<(FinderPattern, bool)> = Vec::new();
        let mut need_two_finder = false;

        for candidate in candidates {
            if codes
                .iter()
                .any(|code| mostly_covered_by(candidate, &code.corners))
            {
                continue;
            }
            let (crop_data, cw, ch, crop_x, crop_y) =
                crop_candidate(gray, width, height, candidate);
            if seen_crops.contains(&(crop_x, crop_y, cw, ch)) {
                continue;
            }
            seen_crops.push((crop_x, crop_y, cw, ch));
            let crop_pixels = Arc::new(crop_data);
            let mut decoded_candidate = false;
            let mut scaled_crops: Vec<(f32, Arc<Vec<u8>>, usize, usize, Vec<GridCandidate>)> =
                Vec::new();
            let mut downscaled_crops: Vec<(f32, Arc<Vec<u8>>, usize, usize, Vec<GridCandidate>)> =
                Vec::new();
            let mut crop_finders: Vec<(FinderPattern, bool)> = Vec::new();
            let mut ran_nonplanar_1x = false;
            for &scale in scale_list(cw, ch) {
                if scale == 2.0 && (effort == Effort::Low || cw * ch >= 320 * 320) {
                    continue;
                }
                // Before paying for 2.0x upscaling + 4 binarizers, try cheap
                // soft-decision and non-planar recovery on any 1.0x homography
                // we already locked onto (fast and rescues curved/rippled codes
                // without upscaling).
                if scale == 2.0 && allow_heavy && heavy_fallbacks < MAX_HEAVY_FALLBACKS {
                    if let Some((_, pixels, w, h, grid_cands)) =
                        scaled_crops.iter().find(|c| c.0 == 1.0 && !c.4.is_empty())
                    {
                        if let Some(results) =
                            decode.decode_grayscale_soft(pixels, *w, *h, grid_cands)
                        {
                            push_results(codes, results, 1.0, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                        ran_nonplanar_1x = true;
                        if let Some(results) = decode.decode_nonplanar(pixels, *w, *h, grid_cands) {
                            push_results(codes, results, 1.0, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                    }
                }
                let (pixels, w, h) = if scale == 1.0 {
                    (Arc::clone(&crop_pixels), cw, ch)
                } else if scale == 2.0 && cw * ch < 160 * 160 {
                    let (pixels, w, h) = self.models.upscale(&crop_pixels, cw, ch)?;
                    (Arc::new(pixels), w, h)
                } else {
                    let w = (cw as f32 * scale).round_ties_even() as usize;
                    let h = (ch as f32 * scale).round_ties_even() as usize;
                    if w <= 20 || h <= 20 {
                        continue;
                    }
                    let interpolation = if scale < 1.0 {
                        Interpolation::Area
                    } else {
                        Interpolation::Cubic
                    };
                    (
                        Arc::new(resize(&crop_pixels, cw, ch, w, h, interpolation)),
                        w,
                        h,
                    )
                };
                let (results, grid_cands) = decode.decode_image(Arc::clone(&pixels), w, h, effort);
                if let Some(results) = results {
                    push_results(codes, results, scale, crop_x as f32, crop_y as f32);
                    decoded_candidate = true;
                    break;
                }
                // Try fast subpixel grayscale + module-space unsharp/deconv on
                // homographies found at this scale before paying for SR 2.0x or
                // additional scaled binarizations.
                if let Some(results) = decode.decode_grayscale_fast(&pixels, w, h, &grid_cands) {
                    push_results(codes, results, scale, crop_x as f32, crop_y as f32);
                    decoded_candidate = true;
                    break;
                }
                if allow_heavy {
                    merge_full_finders(
                        &mut crop_finders,
                        decode.reader.take_finders(),
                        scale,
                        crop_x as f32,
                        crop_y as f32,
                    );
                }
                if scale >= 1.0 {
                    scaled_crops.push((scale, pixels, w, h, grid_cands));
                } else if !grid_cands.is_empty() {
                    downscaled_crops.push((scale, pixels, w, h, grid_cands));
                }
            }
            if !decoded_candidate && allow_heavy && heavy_fallbacks < MAX_HEAVY_FALLBACKS {
                heavy_fallbacks += 1;
                // Soft-decision skewed-threshold + RS erasure retry on saved
                // homographies after all primary scales have been attempted.
                for (scale, pixels, w, h, grid_cands) in
                    scaled_crops.iter().chain(downscaled_crops.iter())
                {
                    if *scale == 1.0 && ran_nonplanar_1x {
                        continue;
                    }
                    if let Some(results) = decode.decode_grayscale_soft(pixels, *w, *h, grid_cands)
                    {
                        push_results(codes, results, *scale, crop_x as f32, crop_y as f32);
                        decoded_candidate = true;
                        break;
                    }
                }
                // Try fast non-planar spline warp on 1.0x homographies before
                // running expensive projective or coarse-downscale sweeps.
                if !decoded_candidate && !ran_nonplanar_1x {
                    if let Some((_, pixels, w, h, grid_cands)) =
                        scaled_crops.iter().find(|c| c.0 == 1.0 && !c.4.is_empty())
                    {
                        ran_nonplanar_1x = true;
                        if let Some(results) = decode.decode_nonplanar(pixels, *w, *h, grid_cands) {
                            push_results(codes, results, 1.0, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                        }
                    }
                }
                if !decoded_candidate {
                    for (scale, pixels, w, h, grid_cands) in &scaled_crops {
                        let (results, proj_cands) =
                            decode.decode_image_projective(Arc::clone(pixels), *w, *h);
                        if let Some(results) = results {
                            push_results(codes, results, *scale, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                        if let Some(results) = decode.decode_grayscale(pixels, *w, *h, &proj_cands)
                        {
                            push_results(codes, results, *scale, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                        // Non-planar spline warp on projective candidates from 1.0x
                        // (handles combined tilt + curve where standard finder pass missed).
                        if *scale == 1.0 && !proj_cands.is_empty() {
                            let mut merged: Vec<GridCandidate> = if ran_nonplanar_1x {
                                proj_cands
                            } else {
                                let mut m = Vec::with_capacity(grid_cands.len() + proj_cands.len());
                                m.extend_from_slice(grid_cands);
                                m.extend_from_slice(&proj_cands);
                                m
                            };
                            merged.sort_by(|a, b| b.score.total_cmp(&a.score));
                            if let Some(results) = decode.decode_nonplanar(pixels, *w, *h, &merged)
                            {
                                push_results(codes, results, *scale, crop_x as f32, crop_y as f32);
                                decoded_candidate = true;
                                break;
                            }
                        }
                    }
                }
                if !decoded_candidate {
                    // Coarse area-downscaled passes for high-resolution crops with
                    // intra-module texture (halftone dots, mosaic gaps, hand-drawn
                    // strokes, artistic overlays, or surface scratches). Area
                    // averaging merges sub-module detail into uniform modules so
                    // classical finder detection and grayscale sampling can lock on.
                    let max_dim = cw.max(ch);
                    let touches_border = crop_x == 0
                        || crop_y == 0
                        || crop_x as usize + cw >= width
                        || crop_y as usize + ch >= height;
                    for target in [200usize, 128, 92] {
                        if target * 100 >= max_dim * 42 {
                            continue;
                        }
                        let scale = target as f32 / max_dim as f32;
                        let w = (cw as f32 * scale).round_ties_even() as usize;
                        let h = (ch as f32 * scale).round_ties_even() as usize;
                        if w <= 20 || h <= 20 {
                            continue;
                        }
                        let pixels =
                            Arc::new(resize(&crop_pixels, cw, ch, w, h, Interpolation::Area));
                        let (results, grid_cands) =
                            decode.decode_image(Arc::clone(&pixels), w, h, effort);
                        if let Some(results) = results {
                            push_results(codes, results, scale, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                        if let Some(results) = decode.decode_grayscale(&pixels, w, h, &grid_cands) {
                            push_results(codes, results, scale, crop_x as f32, crop_y as f32);
                            decoded_candidate = true;
                            break;
                        }
                        if touches_border {
                            let pad = (w.min(h) / 10).clamp(8, 24);
                            let (pad_data, pw, ph) = pad_quiet_zone(&pixels, w, h, pad);
                            let pad_pixels = Arc::new(pad_data);
                            let (results, pad_cands) =
                                decode.decode_image(Arc::clone(&pad_pixels), pw, ph, effort);
                            let pad_decoded = results.or_else(|| {
                                decode.decode_grayscale(&pad_pixels, pw, ph, &pad_cands)
                            });
                            if let Some(results) = pad_decoded {
                                let pad_off = pad as f32 / scale;
                                push_results(
                                    codes,
                                    results,
                                    scale,
                                    crop_x as f32 - pad_off,
                                    crop_y as f32 - pad_off,
                                );
                                decoded_candidate = true;
                                break;
                            }
                        }
                        if !grid_cands.is_empty() {
                            downscaled_crops.push((scale, pixels, w, h, grid_cands));
                        }
                        merge_full_finders(
                            &mut crop_finders,
                            decode.reader.take_finders(),
                            scale,
                            crop_x as f32,
                            crop_y as f32,
                        );
                    }
                }
                if !decoded_candidate {
                    let has_strong_grid = scaled_crops
                        .iter()
                        .chain(downscaled_crops.iter())
                        .any(|(_, _, _, _, gc)| gc.first().is_some_and(|c| c.score >= 0.70));
                    // If the detector box clipped a finder pattern (so no strong
                    // 3-finder homography was found), retry once with a wider,
                    // squared-off crop.
                    if !has_strong_grid && cw.max(ch) <= 480 {
                        if let Some((exp_data, ew, eh, ex, ey)) =
                            crop_candidate_expanded(gray, width, height, candidate, cw, ch)
                        {
                            let exp_pixels = Arc::new(exp_data);
                            let (results, exp_cands) =
                                decode.decode_image(Arc::clone(&exp_pixels), ew, eh, effort);
                            if let Some(results) = results {
                                push_results(codes, results, 1.0, ex as f32, ey as f32);
                                decoded_candidate = true;
                            } else if let Some(results) =
                                decode.decode_grayscale(&exp_pixels, ew, eh, &exp_cands)
                            {
                                push_results(codes, results, 1.0, ex as f32, ey as f32);
                                decoded_candidate = true;
                            }
                        }
                    }
                }
                if !decoded_candidate {
                    // If the crop was clamped against the image border (zero quiet
                    // zone around outer finder patterns), retry with a quiet-zone
                    // margin padded around the crop. Skip huge crops already
                    // tested with border padding in the coarse downscale pass.
                    let touches_border = crop_x == 0
                        || crop_y == 0
                        || crop_x as usize + cw >= width
                        || crop_y as usize + ch >= height;
                    if touches_border && cw.max(ch) <= 480 {
                        let pad = (cw.min(ch) / 12).clamp(16, 48);
                        let (pad_data, pw, ph) = pad_quiet_zone(&crop_pixels, cw, ch, pad);
                        let pad_pixels = Arc::new(pad_data);
                        let px = crop_x - pad as i32;
                        let py = crop_y - pad as i32;
                        let (results, pad_cands) =
                            decode.decode_image(Arc::clone(&pad_pixels), pw, ph, effort);
                        if let Some(results) = results {
                            push_results(codes, results, 1.0, px as f32, py as f32);
                            decoded_candidate = true;
                        } else if let Some(results) =
                            decode.decode_grayscale(&pad_pixels, pw, ph, &pad_cands)
                        {
                            push_results(codes, results, 1.0, px as f32, py as f32);
                            decoded_candidate = true;
                        } else if let Some(ref mut out_saved) = saved {
                            for c in pad_cands {
                                out_saved.push((1.0, px as f32, py as f32, c));
                            }
                        }
                    }
                }
            }
            if !decoded_candidate {
                if allow_heavy {
                    let has_intact_three_finders = scaled_crops
                        .iter()
                        .chain(downscaled_crops.iter())
                        .any(|(_, _, _, _, gc)| gc.first().is_some_and(|c| c.score >= 0.85));
                    if !has_intact_three_finders && !crop_finders.is_empty() {
                        merge_full_finders(&mut frame_finders, crop_finders, 1.0, 0.0, 0.0);
                        need_two_finder = true;
                    }
                }
                if let Some(ref mut out_saved) = saved {
                    for (scale, _, _, _, grid_cands) in
                        scaled_crops.into_iter().chain(downscaled_crops)
                    {
                        for c in grid_cands {
                            out_saved.push((scale, crop_x as f32, crop_y as f32, c));
                        }
                    }
                }
            }
        }
        if allow_heavy && need_two_finder && width.min(height) > 64 && frame_finders.len() >= 2 {
            // Run full-frame two-finder recovery at most once per frame on
            // merged finders from failed candidates lacking a strong 3-finder
            // homography, avoiding repeated full-frame searches on multi-box scenes.
            if let Some(results) = decode.decode_two_finder(gray, width, height, &frame_finders) {
                push_results(codes, results, 1.0, 0.0, 0.0);
            }
        }
        Ok(())
    }

    fn scan_gray(&self, image: GrayImage<'_>, options: &ScanOptions) -> Result<Vec<Code>, String> {
        let GrayImage {
            pixels,
            width,
            height,
            stride,
        } = image;
        if width == stride {
            return self.scan_gray_packed(&pixels[..width * height], width, height, options);
        }
        let mut guard = self
            .gray_buf
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let len = width * height;
        if guard.len() < len {
            guard.resize(len, 0);
        }
        let packed = &mut guard[..len];
        for (dst, src) in packed.chunks_exact_mut(width).zip(pixels.chunks(stride)) {
            dst.copy_from_slice(&src[..width]);
        }
        self.scan_gray_packed(packed, width, height, options)
    }

    fn scan_rgba(&self, image: RgbaImage<'_>, options: &ScanOptions) -> Result<Vec<Code>, String> {
        let RgbaImage {
            pixels: rgba,
            width,
            height,
        } = image;
        let effort = options.effort;
        let pixels = width * height;
        let mut guard = self
            .gray_buf
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if guard.len() < pixels {
            guard.resize(pixels, 0);
        }
        let gray = &mut guard[..pixels];
        rgba_to_gray_into(rgba, gray);
        let mut saved_cands = Vec::new();
        let codes =
            self.scan_gray_inner(gray, width, height, effort, Some(true), &mut saved_cands)?;
        if !codes.is_empty() || width < 21 || height < 21 {
            return Ok(codes);
        }

        // On chromatic frames where luminance lost contrast (monochromatic
        // lighting, colored ink on white, or colorized modules), first resample
        // any already-located homographies directly from continuous RGBA across
        // Y, R, G, B and RGB finder-color distance confidence.
        let stats = channel_stats(rgba, gray);
        if stats.max_chroma < 24 {
            return Ok(codes);
        }

        if !saved_cands.is_empty() {
            saved_cands.sort_by(|a, b| b.3.score.total_cmp(&a.3.score));
            let mut decode = self
                .decode
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(code) = decode.decode_rgba(rgba, width, height, &saved_cands) {
                return Ok(vec![code]);
            }
        }

        if effort == Effort::Low {
            return Ok(codes);
        }

        let mut order: [(u8, usize); 3] = [
            (stats.ranges[0], 0),
            (stats.ranges[1], 1),
            (stats.ranges[2], 2),
        ];
        order.sort_by(|a, b| b.0.cmp(&a.0));

        if width.max(height) <= 180 {
            let (best_range, best_ch) = order[0];
            if effort == Effort::High
                && best_range >= 12
                && (saved_cands.is_empty() || best_range > stats.gray_range.saturating_add(16))
            {
                for (dst, p) in gray.iter_mut().zip(rgba.chunks_exact(4)) {
                    *dst = p[best_ch];
                }
                let mut ch_cands = Vec::new();
                let ch_codes =
                    self.scan_gray_inner(gray, width, height, effort, Some(true), &mut ch_cands)?;
                if !ch_codes.is_empty() {
                    return Ok(ch_codes);
                }
                if !ch_cands.is_empty() {
                    ch_cands.retain(|cand| !matches_any_candidate(cand, &saved_cands));
                    if !ch_cands.is_empty() {
                        ch_cands.sort_by(|a, b| b.3.score.total_cmp(&a.3.score));
                        let mut decode = self
                            .decode
                            .lock()
                            .unwrap_or_else(|poisoned| poisoned.into_inner());
                        if let Some(code) = decode.decode_rgba(rgba, width, height, &ch_cands) {
                            return Ok(vec![code]);
                        }
                    }
                }
            }
            // Try max(R, G, B) when luminance found no homography (for example
            // pure red/blue lighting).
            if saved_cands.is_empty() && stats.max_rgb_range >= 12 {
                let mut decode = self
                    .decode
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                let mut out = Vec::new();
                let mut extra_cands = Vec::new();
                for (dst, p) in gray.iter_mut().zip(rgba.chunks_exact(4)) {
                    *dst = p[0].max(p[1]).max(p[2]);
                }
                decode_small_image(
                    &mut decode,
                    gray,
                    width,
                    height,
                    effort,
                    &mut out,
                    Some(&mut extra_cands),
                );
                if !out.is_empty() {
                    return Ok(out);
                }
                if !extra_cands.is_empty() {
                    extra_cands.sort_by(|a, b| b.3.score.total_cmp(&a.3.score));
                    if let Some(code) = decode.decode_rgba(rgba, width, height, &extra_cands) {
                        return Ok(vec![code]);
                    }
                }
            }
            return Ok(codes);
        }

        if effort != Effort::High {
            return Ok(codes);
        }

        let (best_range, best_ch) = order[0];
        if best_range >= 24 && u32::from(best_range) * 2 > u32::from(stats.gray_range) * 3 {
            for (dst, p) in gray.iter_mut().zip(rgba.chunks_exact(4)) {
                *dst = p[best_ch];
            }
            let mut extra_cands = Vec::new();
            let codes =
                self.scan_gray_inner(gray, width, height, effort, Some(true), &mut extra_cands)?;
            if !codes.is_empty() {
                return Ok(codes);
            }
            if !extra_cands.is_empty() {
                extra_cands.retain(|cand| !matches_any_candidate(cand, &saved_cands));
                if !extra_cands.is_empty() {
                    extra_cands.sort_by(|a, b| b.3.score.total_cmp(&a.3.score));
                    let mut decode = self
                        .decode
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if let Some(code) = decode.decode_rgba(rgba, width, height, &extra_cands) {
                        return Ok(vec![code]);
                    }
                }
            }
        }
        Ok(codes)
    }
}

struct ChannelStats {
    max_chroma: u8,
    gray_range: u8,
    max_rgb_range: u8,
    ranges: [u8; 3],
}

fn channel_stats(rgba: &[u8], gray: &[u8]) -> ChannelStats {
    let mut mins = [255u8; 3];
    let mut maxs = [0u8; 3];
    let mut g_min = 255u8;
    let mut g_max = 0u8;
    let mut m_min = 255u8;
    let mut m_max = 0u8;
    let mut max_chroma = 0u8;
    for (p, &y) in rgba.chunks_exact(4).zip(gray) {
        let (r, g, b) = (p[0], p[1], p[2]);
        mins[0] = mins[0].min(r);
        mins[1] = mins[1].min(g);
        mins[2] = mins[2].min(b);
        maxs[0] = maxs[0].max(r);
        maxs[1] = maxs[1].max(g);
        maxs[2] = maxs[2].max(b);
        g_min = g_min.min(y);
        g_max = g_max.max(y);
        let hi = r.max(g).max(b);
        let lo = r.min(g).min(b);
        m_min = m_min.min(hi);
        m_max = m_max.max(hi);
        max_chroma = max_chroma.max(hi - lo);
    }
    ChannelStats {
        max_chroma,
        gray_range: g_max.saturating_sub(g_min),
        max_rgb_range: m_max.saturating_sub(m_min),
        ranges: [
            maxs[0].saturating_sub(mins[0]),
            maxs[1].saturating_sub(mins[1]),
            maxs[2].saturating_sub(mins[2]),
        ],
    }
}

/// Converts RGBA bytes to grayscale matching OpenCV's RGB2GRAY fixed-point formula bit-for-bit.
fn rgba_to_gray_into(rgba: &[u8], out: &mut [u8]) {
    let pixels = out.len();
    debug_assert_eq!(rgba.len(), pixels * 4);

    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    let i = rgba_to_gray_simd128(rgba, out);
    #[cfg(target_arch = "aarch64")]
    let i = unsafe { rgba_to_gray_neon(rgba, out) };
    #[cfg(target_arch = "x86_64")]
    let i = unsafe { rgba_to_gray_sse2(rgba, out) };
    #[cfg(not(any(
        all(target_arch = "wasm32", target_feature = "simd128"),
        target_arch = "aarch64",
        target_arch = "x86_64"
    )))]
    let i = 0usize;

    for (dst, p) in out[i..].iter_mut().zip(rgba[i * 4..].chunks_exact(4)) {
        *dst = ((9798 * u32::from(p[0]) + 19235 * u32::from(p[1]) + 3735 * u32::from(p[2]) + 16384)
            >> 15) as u8;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn rgba_to_gray_sse2(rgba: &[u8], out: &mut [u8]) -> usize {
    use core::arch::x86_64::*;
    let zero = _mm_setzero_si128();
    let weights = _mm_setr_epi16(9798, 19235, 3735, 0, 9798, 19235, 3735, 0);
    let bias = _mm_set1_epi32(16384);
    let src_ptr = rgba.as_ptr();
    let dst_ptr = out.as_mut_ptr();
    let n = out.len();
    let mut i = 0usize;

    while i + 8 <= n {
        unsafe {
            let v0 = _mm_loadu_si128(src_ptr.add(i * 4) as *const __m128i);
            let d0_lo = _mm_madd_epi16(_mm_unpacklo_epi8(v0, zero), weights);
            let d0_hi = _mm_madd_epi16(_mm_unpackhi_epi8(v0, zero), weights);
            let rg0 = _mm_castps_si128(_mm_shuffle_ps::<0x88>(
                _mm_castsi128_ps(d0_lo),
                _mm_castsi128_ps(d0_hi),
            ));
            let b0 = _mm_castps_si128(_mm_shuffle_ps::<0xDD>(
                _mm_castsi128_ps(d0_lo),
                _mm_castsi128_ps(d0_hi),
            ));
            let y0 = _mm_srli_epi32::<15>(_mm_add_epi32(_mm_add_epi32(rg0, b0), bias));

            let v1 = _mm_loadu_si128(src_ptr.add(i * 4 + 16) as *const __m128i);
            let d1_lo = _mm_madd_epi16(_mm_unpacklo_epi8(v1, zero), weights);
            let d1_hi = _mm_madd_epi16(_mm_unpackhi_epi8(v1, zero), weights);
            let rg1 = _mm_castps_si128(_mm_shuffle_ps::<0x88>(
                _mm_castsi128_ps(d1_lo),
                _mm_castsi128_ps(d1_hi),
            ));
            let b1 = _mm_castps_si128(_mm_shuffle_ps::<0xDD>(
                _mm_castsi128_ps(d1_lo),
                _mm_castsi128_ps(d1_hi),
            ));
            let y1 = _mm_srli_epi32::<15>(_mm_add_epi32(_mm_add_epi32(rg1, b1), bias));

            let narrowed = _mm_packs_epi32(y0, y1);
            let packed = _mm_packus_epi16(narrowed, narrowed);
            _mm_storel_epi64(dst_ptr.add(i) as *mut __m128i, packed);
        }
        i += 8;
    }
    i
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn rgba_to_gray_simd128(rgba: &[u8], out: &mut [u8]) -> usize {
    use core::arch::wasm32::*;
    let weights = i16x8(9798, 19235, 3735, 0, 9798, 19235, 3735, 0);
    let bias = i32x4_splat(16384);
    let src_ptr = rgba.as_ptr();
    let dst_ptr = out.as_mut_ptr();
    let n = out.len();
    let mut i = 0usize;

    while i + 8 <= n {
        unsafe {
            let v0 = v128_load(src_ptr.add(i * 4) as *const v128);
            let d0_lo = i32x4_dot_i16x8(u16x8_extend_low_u8x16(v0), weights);
            let d0_hi = i32x4_dot_i16x8(u16x8_extend_high_u8x16(v0), weights);
            let rg0 = i32x4_shuffle::<0, 2, 4, 6>(d0_lo, d0_hi);
            let b0 = i32x4_shuffle::<1, 3, 5, 7>(d0_lo, d0_hi);
            let y0 = u32x4_shr(i32x4_add(i32x4_add(rg0, b0), bias), 15);

            let v1 = v128_load(src_ptr.add(i * 4 + 16) as *const v128);
            let d1_lo = i32x4_dot_i16x8(u16x8_extend_low_u8x16(v1), weights);
            let d1_hi = i32x4_dot_i16x8(u16x8_extend_high_u8x16(v1), weights);
            let rg1 = i32x4_shuffle::<0, 2, 4, 6>(d1_lo, d1_hi);
            let b1 = i32x4_shuffle::<1, 3, 5, 7>(d1_lo, d1_hi);
            let y1 = u32x4_shr(i32x4_add(i32x4_add(rg1, b1), bias), 15);

            let narrowed = i16x8_narrow_i32x4(y0, y1);
            let packed = u8x16_narrow_i16x8(narrowed, narrowed);
            v128_store64_lane::<0>(packed, dst_ptr.add(i) as *mut u64);
        }
        i += 8;
    }
    i
}

#[cfg(target_arch = "aarch64")]
#[target_feature(enable = "neon")]
unsafe fn rgba_to_gray_neon(rgba: &[u8], out: &mut [u8]) -> usize {
    use core::arch::aarch64::*;
    let wr = vdup_n_u16(9798);
    let wg = vdup_n_u16(19235);
    let wb = vdup_n_u16(3735);
    let bias = vdupq_n_u32(16384);
    let src_ptr = rgba.as_ptr();
    let dst_ptr = out.as_mut_ptr();
    let n = out.len();
    let mut i = 0usize;

    while i + 8 <= n {
        unsafe {
            let px = vld4_u8(src_ptr.add(i * 4));
            let r = vmovl_u8(px.0);
            let g = vmovl_u8(px.1);
            let b = vmovl_u8(px.2);

            let mut lo = vmlal_u16(bias, vget_low_u16(r), wr);
            lo = vmlal_u16(lo, vget_low_u16(g), wg);
            lo = vmlal_u16(lo, vget_low_u16(b), wb);
            let lo16 = vshrn_n_u32::<15>(lo);

            let mut hi = vmlal_u16(bias, vget_high_u16(r), wr);
            hi = vmlal_u16(hi, vget_high_u16(g), wg);
            hi = vmlal_u16(hi, vget_high_u16(b), wb);
            let hi16 = vshrn_n_u32::<15>(hi);

            vst1_u8(dst_ptr.add(i), vmovn_u16(vcombine_u16(lo16, hi16)));
        }
        i += 8;
    }
    i
}

fn merge_full_finders(
    dst: &mut Vec<(FinderPattern, bool)>,
    src: Vec<(FinderPattern, bool)>,
    scale: f32,
    ox: f32,
    oy: f32,
) {
    let inv = 1.0 / scale;
    for (fp, inv_pol) in src {
        let mapped = FinderPattern::with_count(
            fp.x() * inv + ox,
            fp.y() * inv + oy,
            fp.estimated_module_size * inv,
            fp.count,
        );
        let tol = (mapped.estimated_module_size * 1.5).max(4.0);
        if let Some((existing, _)) = dst.iter_mut().find(|(e, e_pol)| {
            *e_pol == inv_pol
                && (e.x() - mapped.x()).abs() <= tol
                && (e.y() - mapped.y()).abs() <= tol
        }) {
            if mapped.count > existing.count {
                *existing = mapped;
            }
        } else {
            dst.push((mapped, inv_pol));
        }
    }
    dst.sort_by(|a, b| b.0.count.cmp(&a.0.count));
    dst.truncate(12);
}

fn push_results(
    codes: &mut Vec<Code>,
    results: Vec<(DecodeResult, [crate::scan::wxing::result::ResultPoint; 4])>,
    scale: f32,
    ox: f32,
    oy: f32,
) {
    for (decoded, points) in results {
        let corners: Quad = points.map(|p| (p.x / scale + ox, p.y / scale + oy));
        let center = quad_center(&corners);
        if !codes
            .iter()
            .any(|code: &Code| code.decoded.text == decoded.text && contains(&code.corners, center))
        {
            codes.push(Code { decoded, corners });
        }
    }
}

fn scale_list(width: usize, height: usize) -> &'static [f32] {
    if width < 320 || height < 320 {
        &[1.0, 0.5, 2.0]
    } else if width < 640 && height < 640 {
        &[1.0, 0.5]
    } else {
        &[0.5, 1.0]
    }
}

fn decode_full_frame_fallback(
    decode: &mut DecodeState,
    gray: &[u8],
    width: usize,
    height: usize,
    allow_unscaled: bool,
    codes: &mut Vec<Code>,
    mut saved: Option<&mut Vec<(f32, f32, f32, GridCandidate)>>,
) {
    let max_dim = width.max(height);
    for target in [300usize, 180, 120] {
        let (pixels, w, h, scale) = if max_dim <= target {
            if target == 300 && allow_unscaled {
                (Arc::new(gray.to_vec()), width, height, 1.0f32)
            } else {
                continue;
            }
        } else {
            let scale = target as f32 / max_dim as f32;
            let w = (width as f32 * scale).round_ties_even() as usize;
            let h = (height as f32 * scale).round_ties_even() as usize;
            if w <= 20 || h <= 20 {
                continue;
            }
            (
                Arc::new(resize(gray, width, height, w, h, Interpolation::Area)),
                w,
                h,
                scale,
            )
        };
        let (results, grid_cands) = decode.decode_image(Arc::clone(&pixels), w, h, Effort::High);
        if let Some(results) = results {
            push_results(codes, results, scale, 0.0, 0.0);
            return;
        }
        if let Some(results) = decode.decode_grayscale(&pixels, w, h, &grid_cands) {
            push_results(codes, results, scale, 0.0, 0.0);
            return;
        }
        if let Some(ref mut out_saved) = saved {
            for c in grid_cands {
                out_saved.push((scale, 0.0, 0.0, c));
            }
        }
    }
}

fn decode_small_image(
    decode: &mut DecodeState,
    gray: &[u8],
    width: usize,
    height: usize,
    effort: Effort,
    codes: &mut Vec<Code>,
    saved: Option<&mut Vec<(f32, f32, f32, GridCandidate)>>,
) {
    let min_v = *gray.iter().min().unwrap_or(&0);
    let max_v = *gray.iter().max().unwrap_or(&255);
    let range = max_v.saturating_sub(min_v);
    if range < 4 {
        return;
    }
    let normalized: Vec<u8> = if min_v > 16 || max_v < 239 {
        let r = u32::from(range);
        gray.iter()
            .map(|&v| ((u32::from(v - min_v) * 255 + r / 2) / r) as u8)
            .collect()
    } else {
        gray.to_vec()
    };

    let factor = (160 / width.min(height)).clamp(2, 4);
    let pad = 16usize;
    let pw = width * factor + 2 * pad;
    let ph = height * factor + 2 * pad;
    let sum: u64 = normalized.iter().map(|&v| u64::from(v)).sum();
    let fill = if sum / (normalized.len().max(1) as u64) < 64 {
        0u8
    } else {
        255u8
    };
    let mut padded = vec![fill; pw * ph];
    for y in 0..height {
        for x in 0..width {
            let v = normalized[y * width + x];
            for dy in 0..factor {
                let row = (pad + y * factor + dy) * pw + pad + x * factor;
                padded[row..row + factor].fill(v);
            }
        }
    }
    let pixels = Arc::new(padded);
    let (results, cands) = decode.decode_image(Arc::clone(&pixels), pw, ph, effort);
    let decoded = results.or_else(|| match effort {
        Effort::Low => decode.decode_grayscale_fast(&pixels, pw, ph, &cands),
        Effort::Medium | Effort::High => decode.decode_grayscale(&pixels, pw, ph, &cands),
    });
    if let Some(results) = decoded {
        let scale = factor as f32;
        let offset = -(pad as f32) / scale;
        push_results(codes, results, scale, offset, offset);
    } else if let Some(out_saved) = saved {
        let scale = factor as f32;
        let offset = -(pad as f32) / scale;
        for c in cands {
            out_saved.push((scale, offset, offset, c));
        }
    }
}

fn pad_quiet_zone(
    input: &[u8],
    width: usize,
    height: usize,
    pad: usize,
) -> (Vec<u8>, usize, usize) {
    let sum: u64 = input.iter().map(|&v| u64::from(v)).sum();
    let fill = if sum / (input.len().max(1) as u64) < 80 {
        0u8
    } else {
        255u8
    };
    let pw = width + 2 * pad;
    let ph = height + 2 * pad;
    let mut out = vec![fill; pw * ph];
    for y in 0..height {
        let src = &input[y * width..(y + 1) * width];
        let dst = &mut out[(y + pad) * pw + pad..(y + pad) * pw + pad + width];
        dst.copy_from_slice(src);
    }
    (out, pw, ph)
}

fn crop_candidate_expanded(
    input: &[u8],
    img_width: usize,
    img_height: usize,
    candidate: &Quad,
    orig_w: usize,
    orig_h: usize,
) -> Option<(Vec<u8>, usize, usize, i32, i32)> {
    let x0 = candidate[0].0 as i32;
    let y0 = candidate[0].1 as i32;
    let x2 = candidate[2].0 as i32;
    let y2 = candidate[2].1 as i32;
    let width = (x2 - x0 + 1).max(1);
    let height = (y2 - y0 + 1).max(1);
    let cx = (x0 + x2) / 2;
    let cy = (y0 + y2) / 2;
    let span = width.max(height).min(width.min(height) * 2);
    let half_w = (width.max(span) / 2) + ((0.25 * span as f32).max(24.0) as i32);
    let half_h = (height.max(span) / 2) + ((0.25 * span as f32).max(24.0) as i32);

    let crop_x = (cx - half_w).max(0);
    let crop_y = (cy - half_h).max(0);
    let end_x = (cx + half_w).min(img_width as i32 - 1);
    let end_y = (cy + half_h).min(img_height as i32 - 1);

    let w = (end_x - crop_x + 1).max(1) as usize;
    let h = (end_y - crop_y + 1).max(1) as usize;
    // Skip if the expanded crop does not meaningfully enlarge either dimension.
    if w * 100 < orig_w * 115 && h * 100 < orig_h * 115 {
        return None;
    }
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = (crop_y as usize + y) * img_width + crop_x as usize;
        data.extend_from_slice(&input[row..row + w]);
    }
    Some((data, w, h, crop_x, crop_y))
}

fn crop_candidate(
    input: &[u8],
    img_width: usize,
    img_height: usize,
    candidate: &Quad,
) -> (Vec<u8>, usize, usize, i32, i32) {
    let x0 = candidate[0].0 as i32;
    let y0 = candidate[0].1 as i32;
    let x2 = candidate[2].0 as i32;
    let y2 = candidate[2].1 as i32;
    let width = x2 - x0 + 1;
    let height = y2 - y0 + 1;
    let padx = (0.1 * width as f32).max(15.0) as i32;
    let pady = (0.1 * height as f32).max(15.0) as i32;

    let crop_x = (x0 - padx).max(0);
    let crop_y = (y0 - pady).max(0);
    let end_x = (x2 + padx).min(img_width as i32 - 1);
    let end_y = (y2 + pady).min(img_height as i32 - 1);

    let w = (end_x - crop_x + 1).max(1) as usize;
    let h = (end_y - crop_y + 1).max(1) as usize;
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        let row = (crop_y as usize + y) * img_width + crop_x as usize;
        data.extend_from_slice(&input[row..row + w]);
    }
    (data, w, h, crop_x, crop_y)
}

fn matches_any_candidate(
    cand: &(f32, f32, f32, GridCandidate),
    existing: &[(f32, f32, f32, GridCandidate)],
) -> bool {
    let (scale, ox, oy, ref c) = *cand;
    let inv = 1.0 / scale.max(1e-6);
    let corners = c.points.map(|p| (p.x * inv + ox, p.y * inv + oy));
    existing.iter().any(|&(es, eox, eoy, ref ec)| {
        if ec.dimension != c.dimension || ec.inverted != c.inverted {
            return false;
        }
        let einv = 1.0 / es.max(1e-6);
        let ecorners = ec.points.map(|p| (p.x * einv + eox, p.y * einv + eoy));
        corners
            .iter()
            .zip(&ecorners)
            .all(|(&(ax, ay), &(bx, by))| (ax - bx).abs() <= 0.8 && (ay - by).abs() <= 0.8)
    })
}

fn quad_bounds(corners: &Quad) -> [f32; 4] {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &(x, y) in corners {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    [min_x, min_y, max_x, max_y]
}

fn mostly_covered_by(cand: &Quad, decoded: &Quad) -> bool {
    let a = quad_bounds(cand);
    let b = quad_bounds(decoded);
    let ix1 = a[0].max(b[0]);
    let iy1 = a[1].max(b[1]);
    let ix2 = a[2].min(b[2]);
    let iy2 = a[3].min(b[3]);
    if ix2 <= ix1 || iy2 <= iy1 {
        return false;
    }
    let inter = (ix2 - ix1) * (iy2 - iy1);
    let area = (a[2] - a[0]) * (a[3] - a[1]);
    area > 0.0 && inter >= area * 0.6
}

fn quad_center(corners: &Quad) -> (f32, f32) {
    corners
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p.0 * 0.25, y + p.1 * 0.25))
}

/// Fills the slightly expanded polygon of an already-decoded code with the
/// average luminance sampled along its outer perimeter so the detector no
/// longer sees it on a follow-up pass.
fn mask_code_polygon(gray: &mut [u8], width: usize, height: usize, corners: &Quad) {
    let (cx, cy) = quad_center(corners);
    let expanded: Quad = corners.map(|(x, y)| (cx + (x - cx) * 1.03, cy + (y - cy) * 1.03));
    let [min_x, min_y, max_x, max_y] = quad_bounds(&expanded);
    let x0 = (min_x.floor() as isize).clamp(0, width as isize - 1) as usize;
    let y0 = (min_y.floor() as isize).clamp(0, height as isize - 1) as usize;
    let x1 = (max_x.ceil() as isize).clamp(0, width as isize - 1) as usize;
    let y1 = (max_y.ceil() as isize).clamp(0, height as isize - 1) as usize;

    // Fill with the median luminance around the expanded perimeter so the
    // erased region blends into its quiet zone without leaving a dark box.
    let mut border_samples = Vec::new();
    let rx0 = x0.saturating_sub(2);
    let ry0 = y0.saturating_sub(2);
    let rx1 = (x1 + 2).min(width - 1);
    let ry1 = (y1 + 2).min(height - 1);
    for x in rx0..=rx1 {
        border_samples.push(gray[ry0 * width + x]);
        border_samples.push(gray[ry1 * width + x]);
    }
    for y in ry0..=ry1 {
        border_samples.push(gray[y * width + rx0]);
        border_samples.push(gray[y * width + rx1]);
    }
    let fill = if border_samples.is_empty() {
        180u8
    } else {
        border_samples.sort_unstable();
        border_samples[border_samples.len() / 2]
    };

    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        let row = y * width;
        for x in x0..=x1 {
            if contains(&expanded, (x as f32 + 0.5, py)) {
                gray[row + x] = fill;
            }
        }
    }
}

// The center is inside a convex quad when every edge has the same winding.
// Boundary points count, and mirrored codes may reverse the winding.
fn contains(corners: &Quad, (x, y): (f32, f32)) -> bool {
    let mut positive = false;
    let mut negative = false;
    for i in 0..4 {
        let (ax, ay) = corners[i];
        let (bx, by) = corners[(i + 1) % 4];
        let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
        positive |= cross > 0.;
        negative |= cross < 0.;
    }
    !(positive && negative)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_to_gray_matches_scalar() {
        let mut state = 0x1234_5678_9ABC_DEF0u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let n = 1031;
        let rgba: Vec<u8> = (0..n * 4).map(|_| (next() & 0xff) as u8).collect();
        let mut got = vec![0u8; n];
        rgba_to_gray_into(&rgba, &mut got);
        let want: Vec<u8> = rgba
            .chunks_exact(4)
            .map(|p| {
                ((9798 * u32::from(p[0])
                    + 19235 * u32::from(p[1])
                    + 3735 * u32::from(p[2])
                    + 16384)
                    >> 15) as u8
            })
            .collect();
        assert_eq!(got, want);
    }

    /// The code as one red byte a pixel.
    #[cfg(feature = "generate")]
    fn gray(qr: &crate::generate::QrCode, size: usize) -> Vec<u8> {
        let rgba = qr.to_rgba(size as u32).unwrap();
        rgba.chunks_exact(4).map(|pixel| pixel[0]).collect()
    }

    #[cfg(feature = "generate")]
    #[test]
    fn recovers_qr_code_with_destroyed_top_right_finder() {
        use crate::generate::QrCode;

        let payload = "https://example.org/two-finder-recovery-test";
        let qr = QrCode::builder(payload)
            .min_error_correction_level(ErrorCorrectionLevel::High)
            .build()
            .unwrap();
        let size = usize::from(qr.module_count()) * 8;
        let mut gray = gray(&qr, size);
        // Wipe out the top-right finder pattern and adjacent top-right data area.
        for y in 0..(size * 45 / 100) {
            for x in (size * 65 / 100)..size {
                gray[y * size + x] = 255;
            }
        }
        let scanner = Scanner::load().unwrap();
        let image = GrayImage::new(&gray, size, size).unwrap();
        // Two-finder recovery runs at Medium and High, and is skipped at Low.
        for (effort, found) in [(Effort::High, 1), (Effort::Medium, 1), (Effort::Low, 0)] {
            let codes = scanner.scan_with(image, &ScanOptions { effort }).unwrap();
            assert_eq!(codes.len(), found, "{effort:?}");
            assert!(codes.iter().all(|code| code.text() == payload));
        }
    }

    #[cfg(feature = "generate")]
    #[test]
    fn effort_levels_decode_clean_and_small_codes() {
        use crate::generate::QrCode;

        let payload = "https://EXAMPLE.COM/effort";
        let qr = QrCode::new(payload).unwrap();
        let scanner = Scanner::load().unwrap();

        assert_eq!(ScanOptions::default().effort, Effort::High);

        for size in [400, 64] {
            let rgba = qr.to_rgba(size as u32).unwrap();
            let gray = gray(&qr, size);
            let images: [Image; 2] = [
                RgbaImage::new(&rgba, size, size).unwrap().into(),
                GrayImage::new(&gray, size, size).unwrap().into(),
            ];
            for effort in [Effort::Low, Effort::Medium, Effort::High] {
                for image in images {
                    let codes = scanner.scan_with(image, &ScanOptions { effort }).unwrap();
                    assert_eq!(codes.len(), 1, "size={size} effort={effort:?}");
                    assert_eq!(codes[0].text(), payload);
                }
            }
        }
    }

    #[cfg(feature = "generate")]
    #[test]
    fn rows_with_padding_scan_like_packed_ones() {
        use crate::generate::QrCode;

        let size = 200;
        let packed = gray(&QrCode::new("padded rows").unwrap(), size);
        let stride = size + 24;
        let mut padded = vec![0; stride * (size - 1) + size];
        for (row, pixels) in packed.chunks_exact(size).enumerate() {
            padded[row * stride..][..size].copy_from_slice(pixels);
        }
        let image = GrayImage::with_stride(&padded, size, size, stride).unwrap();
        let codes = Scanner::load().unwrap().scan(image).unwrap();
        assert_eq!(codes.len(), 1);
        assert_eq!(codes[0].text(), "padded rows");
        let corners = codes[0].corners();
        assert!(corners.top_left.x < corners.top_right.x);
        assert!(corners.top_left.y < corners.bottom_left.y);
    }
}
