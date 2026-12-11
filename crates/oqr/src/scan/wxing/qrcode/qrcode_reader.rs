//! Port of `zxing/qrcode/qrcode_reader.{hpp,cpp}`: chains detection ->
//! sampling -> decoding together, and on failure retries in turn with the
//! inverted image, several alignment pattern candidates, and several
//! dimension guesses.
//!
//! The original's `smooth()` / `initIntegral()` and the inter-frame
//! statistics (`decodeID` and so on) have no callers in this module and
//! were not ported.

use crate::scan::wxing::binarizer::Binarizer;
use crate::scan::wxing::common::bitmatrix::BitMatrix;
use crate::scan::wxing::common::grayscale_sampler::{
    finder_dark_light_present, sample_luminance_grid, sample_luminance_grid_area,
    sample_rgb_grids_soft, threshold_luminance_grids, threshold_luminance_grids_soft,
    threshold_luminance_grids_soft_present,
};
use crate::scan::wxing::common::nonplanar_sampler::{affine_for_dimension, fit_nonplanar};
use crate::scan::wxing::common::perspective_transform::PerspectiveTransform;
use crate::scan::wxing::common::unicomblock::UnicomBlock;
use crate::scan::wxing::result::{DecodeResult, DetectorResult, ResultPoint};

use super::decoder::decoder::Decoder;
use super::detector::detector::Detector;
use super::detector::finder_pattern::{FinderPattern, FinderPatternInfo};
use super::detector::finder_pattern_finder::{find_concentric_rings, orient_with_top_left};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReaderState {
    Start = 0,
    DetectStart = 1,
    DetectFindFinderPattern = 2,
    DetectFindAlignPattern = 3,
    DecodeStart = 4,
    DecodeReadVersion = 5,
    DecodeReadErrorCorrectionLevel = 6,
    DecodeReadCodewords = 7,
    DecodeFinish = 8,
    DetectFailed = 9,
}

#[derive(Default)]
pub struct PossibleQRCodeInfo {
    pub possible_fix: f32,
    pub pattern_possible_fix: f32,
    pub possible_module_size: f32,
    pub qrcode_border: Vec<ResultPoint>,
}

/// High-confidence candidate homography recorded when binary grid sampling
/// fails Reed-Solomon decoding, reused by grayscale and non-planar fallbacks.
#[derive(Clone, Copy, Debug)]
pub struct GridCandidate {
    pub transform: PerspectiveTransform,
    pub points: [ResultPoint; 4],
    pub dimension: i32,
    pub module_size: f32,
    pub inverted: bool,
    pub score: f32,
}

pub struct QRCodeReader {
    decoder: Decoder,
    pub reader_state: ReaderState,
    pub detected_dimension: i32,
    pub possible_module_size: f32,
    pub possible_ap_count: u32,
    pub possible_qrcode_info: PossibleQRCodeInfo,
    /// Reused working matrix. A single decode pass runs over more than ten
    /// bitmaps (4 binarizations x normal/inverted); allocating a new one for
    /// each would repeatedly allocate and clear the bitmap itself plus three
    /// W x H row run-length buffers.
    scratch: BitMatrix,
    current_inverted: bool,
    best_candidates: Vec<GridCandidate>,
    best_finders: Vec<(FinderPattern, bool)>,
}

impl Default for QRCodeReader {
    fn default() -> Self {
        Self::new()
    }
}

impl QRCodeReader {
    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            reader_state: ReaderState::Start,
            detected_dimension: -1,
            possible_module_size: 0.0,
            possible_ap_count: 0,
            possible_qrcode_info: PossibleQRCodeInfo::default(),
            scratch: BitMatrix::default(),
            current_inverted: false,
            best_candidates: Vec::new(),
            best_finders: Vec::new(),
        }
    }

    pub fn take_candidates(&mut self) -> Vec<GridCandidate> {
        std::mem::take(&mut self.best_candidates)
    }

    pub fn take_finders(&mut self) -> Vec<(FinderPattern, bool)> {
        std::mem::take(&mut self.best_finders)
    }

    pub fn clear_candidates(&mut self) {
        self.best_candidates.clear();
        self.best_finders.clear();
    }

    /// Decodes with the normal binary image first, then retries with the
    /// inverted image.
    pub fn decode(
        &mut self,
        binarizer: &mut Binarizer,
        block: &mut UnicomBlock,
        use_nn_detector: bool,
    ) -> Vec<DecodeResult> {
        self.decode_cancellable(
            binarizer,
            block,
            use_nn_detector,
            crate::scan::wxing::never_cancel(),
        )
    }

    /// Same as [`Self::decode`], but cancellable; see
    /// `FinderPatternFinder::find_cancellable`.
    pub fn decode_cancellable(
        &mut self,
        binarizer: &mut Binarizer,
        block: &mut UnicomBlock,
        use_nn_detector: bool,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Vec<DecodeResult> {
        let matrix = match binarizer.black_matrix() {
            Ok(m) => m,
            Err(_) => return Vec::new(),
        };
        let mut image = std::mem::take(&mut self.scratch);
        if image
            .reuse_from(matrix.width(), matrix.height(), matrix.as_slice())
            .is_err()
        {
            self.scratch = image;
            return Vec::new();
        }
        self.current_inverted = false;
        let rst = self.decode_more(&mut image, block, use_nn_detector, cancel);
        if !rst.is_empty() {
            self.scratch = image;
            return rst;
        }
        // Retry on the inverted image in place rather than allocating and copying a second BitMatrix.
        image.invert_in_place();
        self.current_inverted = true;
        let out = self.decode_more(&mut image, block, use_nn_detector, cancel);
        self.scratch = image;
        out
    }

    /// Fallback decode for heavily tilted codes: searches for affine-invariant
    /// concentric 24:16:9 finder rings and tests all three top-left corner
    /// assignments.
    pub fn decode_projective(
        &mut self,
        binarizer: &mut Binarizer,
        block: &mut UnicomBlock,
        use_nn_detector: bool,
    ) -> Vec<DecodeResult> {
        let matrix = match binarizer.black_matrix() {
            Ok(m) => m,
            Err(_) => return Vec::new(),
        };
        let mut image = std::mem::take(&mut self.scratch);
        if image
            .reuse_from(matrix.width(), matrix.height(), matrix.as_slice())
            .is_err()
        {
            self.scratch = image;
            return Vec::new();
        }
        self.current_inverted = false;
        let rst = self.decode_projective_more(&mut image, block, use_nn_detector);
        if !rst.is_empty() {
            self.scratch = image;
            return rst;
        }
        image.invert_in_place();
        self.current_inverted = true;
        let out = self.decode_projective_more(&mut image, block, use_nn_detector);
        self.scratch = image;
        out
    }

    /// Fast subpixel grayscale + module-space local-contrast / unsharp /
    /// deconvolution retry on saved homographies (no soft-decision erasures).
    pub fn decode_grayscale_fast(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<DecodeResult> {
        for c in candidates {
            let dim = c.dimension as usize;
            let offsets: &[(f32, f32)] = if c.module_size < 3.0 {
                &[(0.0, 0.0), (-0.2, 0.0), (0.2, 0.0), (0.0, -0.2), (0.0, 0.2)]
            } else {
                &[(0.0, 0.0)]
            };
            for &(ox, oy) in offsets {
                let Some(lum) = sample_luminance_grid(
                    gray,
                    width,
                    height,
                    c.inverted,
                    dim,
                    &c.transform,
                    ox,
                    oy,
                ) else {
                    continue;
                };
                for bits in threshold_luminance_grids(&lum, dim) {
                    if let Some(result) = self.decode_sampled_bits(bits, c.points.to_vec()) {
                        return Some(result);
                    }
                }
            }
        }
        None
    }

    /// Soft-decision grayscale retry: finder-calibrated skewed thresholds +
    /// per-block combining + errors-and-erasures RS decoding.
    pub fn decode_grayscale_soft(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<DecodeResult> {
        let soft_limit = if candidates.first().is_some_and(|c| c.score >= 0.70) {
            1
        } else {
            2
        };
        for c in candidates.iter().take(soft_limit) {
            let dim = c.dimension as usize;
            let Some(lum) =
                sample_luminance_grid(gray, width, height, c.inverted, dim, &c.transform, 0.0, 0.0)
            else {
                continue;
            };
            let soft_grids = threshold_luminance_grids_soft(&lum, dim);
            if let Some((decoder_result, idx)) = self.decoder.decode_soft_grids(&soft_grids) {
                return Some(self.finish_decoded_result(
                    decoder_result,
                    &soft_grids[idx].0,
                    c.points.to_vec(),
                ));
            }
        }
        None
    }

    /// Resamples saved high-confidence homographies directly from continuous
    /// grayscale luminance using bilinear interpolation and module-space
    /// local-contrast / unsharp thresholding, followed by soft-decision RS.
    pub fn decode_grayscale_candidates(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<DecodeResult> {
        self.decode_grayscale_fast(gray, width, height, candidates)
            .or_else(|| self.decode_grayscale_soft(gray, width, height, candidates))
    }

    /// Resamples saved high-confidence homographies directly from continuous
    /// RGBA pixels across Y, R, G, B channels and RGB finder-color distance
    /// confidence, decoding with per-block combining and RS erasures.
    pub fn decode_rgba_candidates(
        &mut self,
        rgba: &[u8],
        width: usize,
        height: usize,
        candidates: &[(f32, f32, f32, GridCandidate)],
    ) -> Option<(DecodeResult, f32, f32, f32)> {
        // Deduplicate near-identical homographies (same dimension, polarity,
        // and source-frame corners within 0.8 px) before running soft decoding.
        let mut tried: Vec<(i32, bool, [(f32, f32); 4])> = Vec::with_capacity(3);
        let mut unique: Vec<&(f32, f32, f32, GridCandidate)> = Vec::with_capacity(3);
        for item in candidates {
            let (scale, ox, oy, ref c) = *item;
            let inv = 1.0 / scale.max(1e-6);
            let corners = c.points.map(|p| (p.x * inv + ox, p.y * inv + oy));
            let dup = tried.iter().any(|&(dim, inv_pol, prev)| {
                dim == c.dimension
                    && inv_pol == c.inverted
                    && corners
                        .iter()
                        .zip(&prev)
                        .all(|(&(ax, ay), &(bx, by))| (ax - bx).abs() <= 0.8 && (ay - by).abs() <= 0.8)
            });
            if dup {
                continue;
            }
            tried.push((c.dimension, c.inverted, corners));
            unique.push(item);
            if unique.len() >= 3 {
                break;
            }
        }
        for (ci, &&(scale, ox, oy, ref c)) in unique.iter().enumerate() {
            let dim = c.dimension as usize;
            let soft_grids = sample_rgb_grids_soft(
                rgba,
                width,
                height,
                c.inverted,
                dim,
                &c.transform,
                scale,
                ox,
                oy,
                false,
            );
            if let Some((decoder_result, idx)) = self.decoder.decode_soft_grids(&soft_grids) {
                let res = self.finish_decoded_result(
                    decoder_result,
                    &soft_grids[idx].0,
                    c.points.to_vec(),
                );
                return Some((res, scale, ox, oy));
            }
            if ci == 0 {
                let df = dim as f32;
                let mut span_pts = [0.5f32, 0.5, df - 0.5, 0.5, 0.5, df - 0.5];
                c.transform.transform_points(&mut span_pts);
                let inv_scale = 1.0 / scale.max(1e-6);
                let sx =
                    (span_pts[2] - span_pts[0]).hypot(span_pts[3] - span_pts[1]) * inv_scale;
                let sy =
                    (span_pts[4] - span_pts[0]).hypot(span_pts[5] - span_pts[1]) * inv_scale;
                let ppm = (sx + sy) / (2.0 * (dim.saturating_sub(1).max(1)) as f32);
                if ppm <= 1.25 {
                    let nn_grids = sample_rgb_grids_soft(
                        rgba,
                        width,
                        height,
                        c.inverted,
                        dim,
                        &c.transform,
                        scale,
                        ox,
                        oy,
                        true,
                    );
                    if let Some((decoder_result, idx)) = self.decoder.decode_soft_grids(&nn_grids) {
                        let res = self.finish_decoded_result(
                            decoder_result,
                            &nn_grids[idx].0,
                            c.points.to_vec(),
                        );
                        return Some((res, scale, ox, oy));
                    }
                }
            }
        }
        None
    }

    /// Fits a smooth non-planar spline warp to saved high-confidence candidates
    /// to recover QR codes on curved, cylindrical, or rippled surfaces.
    pub fn decode_nonplanar_candidates(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        candidates: &[GridCandidate],
    ) -> Option<DecodeResult> {
        let mut unique: Vec<&GridCandidate> = Vec::with_capacity(2);
        for c in candidates {
            let dup = unique.iter().any(|prev| {
                prev.dimension == c.dimension
                    && prev.inverted == c.inverted
                    && prev
                        .points
                        .iter()
                        .zip(&c.points)
                        .all(|(a, b)| (a.x - b.x).abs() <= 1.0 && (a.y - b.y).abs() <= 1.0)
            });
            if dup {
                continue;
            }
            unique.push(c);
            if unique.len() >= 2 {
                break;
            }
        }
        for c in unique {
            let old_d = c.dimension as usize;
            let mut dims = vec![old_d];
            if c.score < 0.80 {
                if old_d >= 25 {
                    dims.push(old_d - 4);
                }
                if old_d + 4 <= 177 {
                    dims.push(old_d + 4);
                }
            }
            for &d in &dims {
                let aff = affine_for_dimension(&c.transform, old_d, d);
                let mut transforms: Vec<PerspectiveTransform> = Vec::with_capacity(2);
                if d == old_d {
                    transforms.push(c.transform);
                    let br = d as f32 - 3.5;
                    let (ax, ay) = c.transform.transform_point(br, br);
                    let (bx, by) = aff.transform_point(br, br);
                    if (ax - bx).hypot(ay - by) > 1.0 {
                        transforms.push(aff);
                    }
                } else {
                    transforms.push(aff);
                }
                for t in transforms {
                    let Some(mut fit) = fit_nonplanar(gray, width, height, c.inverted, d, &t)
                    else {
                        continue;
                    };
                    let (grids, corners) = fit.grids_and_corners();
                    let mut best_fix = 0.0f32;
                    for bits in grids {
                        if let Some(result) = self.decode_sampled_bits(bits, corners.clone()) {
                            return Some(result);
                        }
                        best_fix = best_fix.max(self.decoder.possible_fix);
                    }
                    if best_fix >= 0.65 {
                        let (grids, corners) = fit.refine_nonseparable();
                        for bits in grids {
                            if let Some(result) = self.decode_sampled_bits(bits, corners.clone()) {
                                return Some(result);
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn decode_projective_more(
        &mut self,
        image: &mut BitMatrix,
        block: &mut UnicomBlock,
        use_nn_detector: bool,
    ) -> Vec<DecodeResult> {
        let mut result_list = Vec::new();
        block.reset();

        let rings = find_concentric_rings(image, block);
        if rings.len() >= 3 {
            let mut ring_triples: Vec<(f32, [FinderPattern; 3])> = Vec::new();
            for a in 0..rings.len() {
                for b in a + 1..rings.len() {
                    for c in b + 1..rings.len() {
                        let pa = rings[a];
                        let pb = rings[b];
                        let pc = rings[c];
                        let max_ms = pa
                            .estimated_module_size
                            .max(pb.estimated_module_size)
                            .max(pc.estimated_module_size);
                        let min_ms = pa
                            .estimated_module_size
                            .min(pb.estimated_module_size)
                            .min(pc.estimated_module_size);
                        if max_ms > 3.0 * min_ms {
                            continue;
                        }
                        let (ls, s1, s2) = FinderPatternInfo::calculate_sides(&pa, &pb, &pc);
                        let min_side = s1.min(s2).sqrt();
                        let avg_ms = (pa.estimated_module_size
                            + pb.estimated_module_size
                            + pc.estimated_module_size)
                            / 3.0;
                        if min_side < avg_ms * 8.0 {
                            continue;
                        }
                        let cross = ((pb.x() - pa.x()) * (pc.y() - pa.y())
                            - (pb.y() - pa.y()) * (pc.x() - pa.x()))
                        .abs();
                        if cross < ls * 0.08 {
                            continue;
                        }
                        ring_triples.push((max_ms / min_ms, [pa, pb, pc]));
                    }
                }
            }
            ring_triples.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, pts) in ring_triples.into_iter().take(12) {
                if let Some(result) = self.try_projective_triple(image, pts, 0) {
                    result_list.push(result);
                    if use_nn_detector {
                        break;
                    }
                }
            }
        }
        result_list
    }

    fn decode_more(
        &mut self,
        image: &mut BitMatrix,
        block: &mut UnicomBlock,
        use_nn_detector: bool,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Vec<DecodeResult> {
        let mut result_list: Vec<DecodeResult> = Vec::new();
        let tr0 = crate::scan::wxing::clock::Instant::now();
        block.reset();
        let tr1 = crate::scan::wxing::clock::Instant::now();

        let mut detector = Detector::new();
        let det_res = detector.detect_cancellable(image, block, use_nn_detector, cancel);
        let tr2 = crate::scan::wxing::clock::Instant::now();
        crate::scan::wxing::qrcode::qrcode_reader::record_reader_us(
            (tr1 - tr0).as_micros() as u64,
            (tr2 - tr1).as_micros() as u64,
            detector.possible_pattern_count() as u64,
        );
        if det_res.is_err() {
            self.record_finders(&detector.found_centers);
            self.set_reader_state_from_detector(detector.state);
            return result_list;
        }
        self.set_reader_state_from_detector(detector.state);

        let possible_pattern_count = detector.possible_pattern_count();
        if possible_pattern_count == 0 {
            return result_list;
        }

        let tr3 = crate::scan::wxing::clock::Instant::now();
        let mut used_finders: Vec<(f32, f32, f32)> = Vec::new();
        for i in 0..possible_pattern_count {
            let pattern_info = detector.possible_pattern_results[i].finder_pattern_info;
            let triple_finders = [
                pattern_info.bottom_left,
                pattern_info.top_left,
                pattern_info.top_right,
            ];
            if use_nn_detector && !used_finders.is_empty() {
                // After decoding one symbol in a detector crop, only continue
                // for triples whose three finder patterns are completely
                // disjoint from every already-decoded symbol (for example,
                // nested or tightly packed multi-QR frames).
                let overlaps_used = triple_finders.iter().any(|fp| {
                    used_finders.iter().any(|&(ux, uy, ums)| {
                        let tol = fp.estimated_module_size.max(ums) * 3.5;
                        let dx = fp.x() - ux;
                        let dy = fp.y() - uy;
                        dx * dx + dy * dy <= tol * tol
                    })
                });
                if overlaps_used {
                    continue;
                }
            }
            self.possible_qrcode_info.pattern_possible_fix = pattern_info.possible_fix;
            // Apart from the first group, skip candidates whose shape is too
            // far from a right triangle
            if pattern_info.angle_possible_fix < 0.6 && i > 0 {
                continue;
            }

            let possible_alignment_count = detector.possible_alignment_count(image, i);
            if possible_alignment_count < 0 {
                continue;
            }
            let possible_alignment_count = possible_alignment_count as usize;
            self.detected_dimension = detector.possible_pattern_results[i].possible_dimension;
            self.possible_module_size = detector.possible_pattern_results[i].possible_module_size;
            self.set_possible_ap_count_by_version(
                detector.possible_pattern_results[i].possible_version,
            );

            let mut pattern_found = false;
            let mut need_try_various_dimensions = vec![false; possible_alignment_count];

            for j in 0..possible_alignment_count {
                if pattern_found {
                    break;
                }
                match self.try_decode_at(&detector, image, i, j, self.detected_dimension) {
                    Some(result) => {
                        result_list.push(result);
                        pattern_found = true;
                        break;
                    }
                    None => {
                        // The finder patterns match well enough but the fixed
                        // pattern score is low, so the dimension estimate may
                        // be off by +-4 or +-8; retry with neighboring versions
                        // on the top candidates.
                        if (i < 4
                            && j < 3
                            && pattern_info.possible_fix > 0.65
                            && self.decoder.possible_fix < 0.6)
                            || (pattern_info.possible_fix > 0.9 && self.decoder.possible_fix < 0.1)
                        {
                            need_try_various_dimensions[j] = true;
                        }
                    }
                }
            }

            for j in 0..possible_alignment_count {
                if pattern_found {
                    break;
                }
                if !need_try_various_dimensions[j] {
                    continue;
                }
                let possible_dimensions = get_possible_dimensions(self.detected_dimension);
                for &dimension in possible_dimensions.iter().skip(1) {
                    if let Some(result) = self.try_decode_at(&detector, image, i, j, dimension) {
                        self.detected_dimension = dimension;
                        result_list.push(result);
                        pattern_found = true;
                        break;
                    }
                }
            }
            if !pattern_found {
                let edge_dims = if i < 4 {
                    get_possible_dimensions(self.detected_dimension)
                } else {
                    vec![self.detected_dimension]
                };
                for dimension in edge_dims {
                    if let Ok(grid) = detector.sample_finder_edges(image, i, dimension) {
                        if let Some(result) = self.decode_grid(grid) {
                            result_list.push(result);
                            pattern_found = true;
                            break;
                        }
                    }
                }
            }
            if pattern_found {
                for fp in triple_finders {
                    used_finders.push((fp.x(), fp.y(), fp.estimated_module_size));
                }
            }
        }
        record_loop_us(tr3.elapsed().as_micros() as u64);
        if result_list.is_empty() {
            self.record_finders(&detector.found_centers);
        }
        result_list
    }

    fn record_finders(&mut self, centers: &[FinderPattern]) {
        let min_count = if centers.len() <= 6 { 1 } else { 2 };
        let inv = self.current_inverted;
        for &fp in centers {
            if fp.count < min_count || fp.estimated_module_size < 1.2 {
                continue;
            }
            let tol = (fp.estimated_module_size * 1.5).max(3.0);
            if let Some((existing, _)) = self.best_finders.iter_mut().find(|(e, e_inv)| {
                *e_inv == inv
                    && (e.x() - fp.x()).abs() <= tol
                    && (e.y() - fp.y()).abs() <= tol
            }) {
                if fp.count > existing.count {
                    *existing = fp;
                }
                continue;
            }
            self.best_finders.push((fp, inv));
        }
        self.best_finders.sort_by(|a, b| b.0.count.cmp(&a.0.count));
        self.best_finders.truncate(16);
    }

    /// Attempts to recover a damaged QR code that is missing one of its three
    /// finder patterns by inferring the third corner from pairs of intact
    /// finder centers, refining with a 6-DOF affine ring-edge fit, and decoding
    /// with local-contrast-weighted RS errors-and-erasures.
    pub fn decode_two_finder_candidates(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        finders: &[(FinderPattern, bool)],
    ) -> Option<DecodeResult> {
        if finders.len() < 2 || width < 21 || height < 21 {
            return None;
        }
        for inverted in [false, true] {
            let group: Vec<FinderPattern> = finders
                .iter()
                .filter(|&&(_, inv)| inv == inverted)
                .map(|&(fp, _)| fp)
                .take(4)
                .collect();
            if group.len() < 2 {
                continue;
            }
            for i in 0..group.len() {
                for j in (i + 1)..group.len() {
                    let pa = group[i];
                    let pb = group[j];
                    let max_ms = pa.estimated_module_size.max(pb.estimated_module_size);
                    let min_ms = pa.estimated_module_size.min(pb.estimated_module_size);
                    if min_ms < 1.2 || max_ms > 1.5 * min_ms {
                        continue;
                    }
                    let avg_ms = 0.5 * (pa.estimated_module_size + pb.estimated_module_size);
                    let dx = pb.x() - pa.x();
                    let dy = pb.y() - pa.y();
                    let dist = dx.hypot(dy);
                    if dist < 12.0 * avg_ms || dist > 175.0 * avg_ms {
                        continue;
                    }

                    // Adjacent-side hypotheses (missing TR or BL) and diagonal
                    // hypotheses (missing TL).
                    let mut hyps: Vec<(ResultPoint, ResultPoint, ResultPoint, [bool; 3], f32)> =
                        Vec::with_capacity(6);
                    // 1. TL=pa, BL=pb -> TR = pa + (dy, -dx)
                    hyps.push((
                        pa.point,
                        ResultPoint::new(pa.x() + dy, pa.y() - dx),
                        pb.point,
                        [true, false, true],
                        dist,
                    ));
                    // 2. TL=pa, TR=pb -> BL = pa + (-dy, dx)
                    hyps.push((
                        pa.point,
                        pb.point,
                        ResultPoint::new(pa.x() - dy, pa.y() + dx),
                        [true, true, false],
                        dist,
                    ));
                    // 3. TL=pb, BL=pa -> TR = pb + (-dy, dx)
                    hyps.push((
                        pb.point,
                        ResultPoint::new(pb.x() - dy, pb.y() + dx),
                        pa.point,
                        [true, false, true],
                        dist,
                    ));
                    // 4. TL=pb, TR=pa -> BL = pb + (dy, -dx)
                    hyps.push((
                        pb.point,
                        pa.point,
                        ResultPoint::new(pb.x() + dy, pb.y() - dx),
                        [true, true, false],
                        dist,
                    ));
                    // 5-6. Diagonal (TR & BL present, TL missing)
                    let diag_leg = dist * std::f32::consts::FRAC_1_SQRT_2;
                    if diag_leg >= 13.0 * avg_ms {
                        let mx = 0.5 * (pa.x() + pb.x());
                        let my = 0.5 * (pa.y() + pb.y());
                        for sign in [-0.5f32, 0.5] {
                            let tl_cand =
                                FinderPattern::new(mx + sign * dy, my - sign * dx, avg_ms);
                            let [bl_o, tl_o, tr_o] = orient_with_top_left(tl_cand, pa, pb);
                            hyps.push((
                                tl_o.point,
                                tr_o.point,
                                bl_o.point,
                                [false, true, true],
                                diag_leg,
                            ));
                        }
                    }

                    for (tl, tr, bl, present, leg) in hyps {
                        let inferred = if !present[0] {
                            tl
                        } else if !present[1] {
                            tr
                        } else {
                            bl
                        };
                        let margin = 0.35 * leg;
                        if inferred.x < -margin
                            || inferred.y < -margin
                            || inferred.x > width as f32 + margin
                            || inferred.y > height as f32 + margin
                        {
                            continue;
                        }

                        let raw_d = leg / avg_ms + 7.0;
                        let d0 = (((raw_d - 17.0) / 4.0).round() as i32 * 4 + 17).clamp(21, 177);
                        let mut dims = vec![d0];
                        if d0 - 4 >= 21 {
                            dims.push(d0 - 4);
                        }
                        if d0 + 4 <= 177 {
                            dims.push(d0 + 4);
                        }

                        for dim_i32 in dims {
                            let d = dim_i32 as usize;
                            let df = d as f32;
                            let br = ResultPoint::new(tr.x + bl.x - tl.x, tr.y + bl.y - tl.y);
                            let t_orth = PerspectiveTransform::quadrilateral_to_quadrilateral(
                                3.5,
                                3.5,
                                df - 3.5,
                                3.5,
                                df - 3.5,
                                df - 3.5,
                                3.5,
                                df - 3.5,
                                tl.x,
                                tl.y,
                                tr.x,
                                tr.y,
                                br.x,
                                br.y,
                                bl.x,
                                bl.y,
                            );
                            // Fast single-point prefilter before area-averaged resampling
                            // or edge/axis refinement.
                            let Some(lum_fast) = sample_luminance_grid(
                                gray, width, height, inverted, d, &t_orth, 0.0, 0.0,
                            ) else {
                                continue;
                            };
                            let Some((dark_ref, light_ref)) =
                                finder_dark_light_present(&lum_fast, d, present)
                            else {
                                continue;
                            };
                            if light_ref - dark_ref < 6.0 {
                                continue;
                            }
                            let mid = 0.5 * (dark_ref + light_ref);
                            if !two_finder_prefilter(&lum_fast, d, present, mid) {
                                continue;
                            }

                            let mut transforms = Vec::with_capacity(3);
                            let t_aff =
                                super::detector::finder_edges::transform_affine_two_finders_gray(
                                    gray, width, height, inverted, mid, tl, tr, bl, present,
                                    dim_i32,
                                );
                            if let Some(ta) = t_aff {
                                transforms.push((ta, None));
                            }
                            let pre_orth = if avg_ms >= 3.5 { None } else { Some(lum_fast) };
                            transforms.push((t_orth, pre_orth));
                            if present[0] {
                                if let Some(t_ref) = refine_two_finder_axis(
                                    gray, width, height, inverted, mid, tl, tr, bl, present, d,
                                    t_aff,
                                ) {
                                    transforms.push((t_ref, None));
                                }
                            }

                            for (transform, pre_lum) in transforms {
                                let lum = match pre_lum {
                                    Some(l) => l,
                                    None => {
                                        let sampled = if avg_ms >= 3.5 {
                                            sample_luminance_grid_area(
                                                gray, width, height, inverted, d, &transform,
                                            )
                                        } else {
                                            sample_luminance_grid(
                                                gray, width, height, inverted, d, &transform, 0.0,
                                                0.0,
                                            )
                                        };
                                        match sampled {
                                            Some(l) => l,
                                            None => continue,
                                        }
                                    }
                                };
                                let soft_grids =
                                    threshold_luminance_grids_soft_present(&lum, d, present);
                                if let Some((decoder_result, idx)) =
                                    self.decoder.decode_soft_grids(&soft_grids)
                                {
                                    let mut pts = vec![0.0, df, 0.0, 0.0, df, 0.0, df, df];
                                    transform.transform_points(&mut pts);
                                    let corners = vec![
                                        ResultPoint::new(pts[0], pts[1]),
                                        ResultPoint::new(pts[2], pts[3]),
                                        ResultPoint::new(pts[4], pts[5]),
                                        ResultPoint::new(pts[6], pts[7]),
                                    ];
                                    return Some(self.finish_decoded_result(
                                        decoder_result,
                                        &soft_grids[idx].0,
                                        corners,
                                    ));
                                }
                            }
                        }
                    }
                }
            }
        }
        None
    }

    fn try_projective_triple(
        &mut self,
        image: &BitMatrix,
        pts: [FinderPattern; 3],
        start_perm: usize,
    ) -> Option<DecodeResult> {
        let mut det = Detector::new();
        for perm in start_perm..3 {
            let ordered = orient_with_top_left(pts[perm], pts[(perm + 1) % 3], pts[(perm + 2) % 3]);
            let info = FinderPatternInfo::new(ordered);
            det.possible_pattern_results.clear();
            let Ok(pr) = det.process_finder_pattern_info(image, info) else {
                continue;
            };
            let est_d = pr.possible_dimension;
            let ap_cnt = pr.possible_alignment_patterns.len();
            det.possible_pattern_results.push(pr);

            let mut dims = get_possible_dimensions(est_d);
            // Under steep perspective, module-size averaging can underestimate
            // the dimension by up to 8-12 modules on versions 3-7.
            for delta in [8, -8, 12] {
                let d = est_d + delta;
                if (21..=177).contains(&d) && (d - 17) % 4 == 0 && !dims.contains(&d) {
                    dims.push(d);
                }
            }
            for &dimension in &dims {
                for j in 0..ap_cnt.min(4) {
                    if let Some(result) = self.try_decode_at(&det, image, 0, j, dimension) {
                        self.detected_dimension = dimension;
                        return Some(result);
                    }
                }
                if let Ok(grid) = det.sample_finder_edges_projective(image, 0, dimension) {
                    if let Some(result) = self.decode_grid(grid) {
                        self.detected_dimension = dimension;
                        return Some(result);
                    }
                }
            }
        }
        None
    }

    fn try_decode_at(
        &mut self,
        detector: &Detector,
        image: &BitMatrix,
        i: usize,
        j: usize,
        dimension: i32,
    ) -> Option<DecodeResult> {
        let detector_result = detector
            .get_result_via_alignment(image, i, j, dimension)
            .ok()?;
        self.decode_grid(detector_result)
    }

    fn decode_grid(&mut self, detector_result: DetectorResult) -> Option<DecodeResult> {
        let transform = detector_result.transform;
        let dimension = detector_result.dimension;
        let module_size = detector_result.modulesize;
        let points = detector_result.points;
        let points_arr = if points.len() >= 4 {
            Some([points[0], points[1], points[2], points[3]])
        } else {
            None
        };
        let out = self.decode_sampled_bits(detector_result.bits, points);
        if out.is_none() && self.decoder.possible_fix >= 0.38 {
            if let Some(pts) = points_arr {
                self.record_candidate(GridCandidate {
                    transform,
                    points: pts,
                    dimension,
                    module_size,
                    inverted: self.current_inverted,
                    score: self.decoder.possible_fix,
                });
            }
        }
        out
    }

    fn record_candidate(&mut self, cand: GridCandidate) {
        let tol = (cand.module_size * 2.0).max(4.0);
        for existing in self.best_candidates.iter_mut() {
            if existing.dimension == cand.dimension
                && existing.inverted == cand.inverted
                && (existing.points[0].x - cand.points[0].x).abs() <= tol
                && (existing.points[0].y - cand.points[0].y).abs() <= tol
                && (existing.points[2].x - cand.points[2].x).abs() <= tol
                && (existing.points[2].y - cand.points[2].y).abs() <= tol
            {
                if cand.score > existing.score {
                    *existing = cand;
                }
                return;
            }
        }
        self.best_candidates.push(cand);
        self.best_candidates
            .sort_by(|a, b| b.score.total_cmp(&a.score));
        self.best_candidates.truncate(6);
    }

    pub(crate) fn decode_sampled_bits(
        &mut self,
        mut bits: BitMatrix,
        points: Vec<ResultPoint>,
    ) -> Option<DecodeResult> {
        #[cfg(feature = "metadata")]
        let snapshot = BitMatrix::from_bits(bits.width(), bits.height(), bits.as_slice()).ok()?;
        let decoder_result = match self.decoder.decode(&mut bits) {
            Ok(r) => r,
            Err(_) => {
                self.set_decoder_fix(self.decoder.possible_fix, &points);
                self.set_reader_state_from_decoder();
                return None;
            }
        };
        #[cfg(feature = "metadata")]
        let bits_for_meta = &snapshot;
        #[cfg(not(feature = "metadata"))]
        let bits_for_meta = &bits;
        Some(self.finish_decoded_result(decoder_result, bits_for_meta, points))
    }

    fn finish_decoded_result(
        &mut self,
        decoder_result: crate::scan::wxing::result::DecoderResult,
        sampled_bits: &BitMatrix,
        mut points: Vec<ResultPoint>,
    ) -> DecodeResult {
        // For a mirrored code, swap the bottom-left and top-right corners back
        if let Some(meta) = decoder_result.other {
            if meta.mirrored && points.len() >= 3 {
                points.swap(0, 2);
            }
        }
        self.set_decoder_fix(self.decoder.possible_fix, &points);
        self.set_reader_state_from_decoder();

        #[cfg(feature = "metadata")]
        let packed = {
            let dimension = sampled_bits.width();
            let sampled = sampled_bits.as_slice();
            let mirrored = decoder_result.other.is_some_and(|meta| meta.mirrored);
            let mut packed = vec![0; sampled.len().div_ceil(8)];
            for (index, &bit) in sampled.iter().enumerate() {
                if bit != 0 {
                    let dst = if mirrored {
                        (index % dimension) * dimension + index / dimension
                    } else {
                        index
                    };
                    packed[dst / 8] |= 1 << (dst % 8);
                }
            }
            packed
        };
        #[cfg(not(feature = "metadata"))]
        let _ = sampled_bits;
        self.set_succ_fix(&points);
        DecodeResult::from_grid(
            decoder_result,
            points,
            #[cfg(feature = "metadata")]
            packed,
        )
    }

    fn set_decoder_fix(&mut self, possible_fix: f32, border: &[ResultPoint]) {
        if self.possible_qrcode_info.possible_fix < possible_fix {
            self.possible_qrcode_info.possible_fix = possible_fix;
            self.possible_qrcode_info.possible_module_size = self.possible_module_size;
            self.possible_qrcode_info.qrcode_border = border.iter().take(4).cloned().collect();
        }
    }

    fn set_succ_fix(&mut self, border: &[ResultPoint]) {
        self.possible_qrcode_info.possible_module_size = self.possible_module_size;
        self.possible_qrcode_info.qrcode_border = border.iter().take(4).cloned().collect();
    }

    fn set_possible_ap_count_by_version(&mut self, version: u32) {
        self.possible_ap_count = match version {
            0..=1 => 0,
            2..=6 => 1,
            7..=13 => 2,
            14..=20 => 3,
            21..=27 => 4,
            28..=34 => 5,
            _ => 6,
        };
    }

    fn set_reader_state_from_detector(&mut self, state: super::detector::detector::DetectorState) {
        use super::detector::detector::DetectorState as D;
        self.reader_state = match state {
            D::Start => ReaderState::DetectStart,
            D::FindFinderPattern => ReaderState::DetectFindFinderPattern,
            D::FindAlignPattern => ReaderState::DetectFindAlignPattern,
        };
    }

    fn set_reader_state_from_decoder(&mut self) {
        use super::decoder::decoder::DecoderState as S;
        let target = match self.decoder.state {
            S::NotStart => {
                self.reader_state = ReaderState::DetectFailed;
                return;
            }
            S::Start => ReaderState::DecodeStart,
            S::ReadVersion => ReaderState::DecodeReadVersion,
            S::ReadErrorCorrectionLevel => ReaderState::DecodeReadErrorCorrectionLevel,
            S::ReadCodewords => ReaderState::DecodeReadCodewords,
            S::Finish => ReaderState::DecodeFinish,
        };
        if self.reader_state < target {
            self.reader_state = target;
        }
    }

    pub fn possible_fix(&self) -> f32 {
        self.possible_qrcode_info.possible_fix
    }
}

/// Port of `getPossibleDimentions`: the fallbacks (+-4, +-8) used when the
/// dimension estimate is inaccurate. Covers all valid QR versions (21..=177).
pub fn get_possible_dimensions(detect_dimension: i32) -> Vec<i32> {
    let mut out = Vec::new();
    if detect_dimension < 0 {
        return out;
    }
    out.push(detect_dimension);
    let mut push_valid = |d: i32| {
        if (21..=177).contains(&d) && (d - 17) % 4 == 0 && !out.contains(&d) {
            out.push(d);
        }
    };
    if detect_dimension >= 73 {
        push_valid(detect_dimension + 4);
        push_valid(detect_dimension - 4);
        push_valid(detect_dimension - 8);
        push_valid(detect_dimension + 8);
    } else if detect_dimension >= 21 {
        push_valid(detect_dimension + 4);
        push_valid(detect_dimension - 4);
    } else if detect_dimension == 19 {
        push_valid(21);
    }
    out
}

fn two_finder_prefilter(lum: &[f32], d: usize, present: [bool; 3], mid: f32) -> bool {
    let origins = [(0usize, 0usize), (d - 7, 0), (0, d - 7)];
    let mut fp_hits = 0usize;
    let mut fp_total = 0usize;
    for (&(fx, fy), &use_finder) in origins.iter().zip(&present) {
        if !use_finder {
            continue;
        }
        for dy in 0..7 {
            let row = (fy + dy) * d + fx;
            for dx in 0..7 {
                let expect_dark = dx == 0
                    || dx == 6
                    || dy == 0
                    || dy == 6
                    || ((2..=4).contains(&dx) && (2..=4).contains(&dy));
                let is_dark = lum[row + dx] < mid;
                if is_dark == expect_dark {
                    fp_hits += 1;
                }
                fp_total += 1;
            }
        }
    }
    if fp_total == 0 || fp_hits * 100 < fp_total * 72 {
        return false;
    }
    if present[0] && d > 16 {
        let mut tp_hits = 0usize;
        let mut tp_total = 0usize;
        if present[2] {
            for y in 8..(d - 8) {
                let expect_dark = (y & 1) == 0;
                if (lum[y * d + 6] < mid) == expect_dark {
                    tp_hits += 1;
                }
                tp_total += 1;
            }
        } else if present[1] {
            for x in 8..(d - 8) {
                let expect_dark = (x & 1) == 0;
                if (lum[6 * d + x] < mid) == expect_dark {
                    tp_hits += 1;
                }
                tp_total += 1;
            }
        }
        if tp_total > 0 && tp_hits * 100 < tp_total * 65 {
            return false;
        }
    }
    true
}

/// Refines the unknown perpendicular axis `(scale, shear)` of an adjacent
/// two-finder pair by maximizing perpendicular timing-pattern alignment and
/// interior module-center contrast sharpness.
#[allow(clippy::too_many_arguments)]
fn refine_two_finder_axis(
    gray: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    mid: f32,
    tl: ResultPoint,
    tr: ResultPoint,
    bl: ResultPoint,
    present: [bool; 3],
    d: usize,
    t_aff: Option<PerspectiveTransform>,
) -> Option<PerspectiveTransform> {
    if !present[0] || present[1] == present[2] {
        return None;
    }
    let df = d as f32;
    let missing_tr = !present[1];
    // Anchor the known edge endpoints (preferring the edge-refined affine anchors).
    let (p0, p1) = if let Some(ta) = t_aff {
        let mut pts = if missing_tr {
            vec![3.5, 3.5, 3.5, df - 3.5]
        } else {
            vec![3.5, 3.5, df - 3.5, 3.5]
        };
        ta.transform_points(&mut pts);
        (
            ResultPoint::new(pts[0], pts[1]),
            ResultPoint::new(pts[2], pts[3]),
        )
    } else if missing_tr {
        (tl, bl)
    } else {
        (tl, tr)
    };
    let dx = p1.x - p0.x;
    let dy = p1.y - p0.y;
    let inv_span = 1.0 / (df - 7.0);
    let sample = |fx: f32, fy: f32| -> Option<f32> {
        if fx < 0.0 || fy < 0.0 || fx >= width as f32 || fy >= height as f32 {
            return None;
        }
        let v = crate::scan::wxing::common::grayscale_sampler::bilinear_sample(
            gray, width, height, fx, fy,
        );
        Some(if inverted { 255.0 - v } else { v })
    };

    let max_k = (d * 2 / 3).max(12).min(d - 7);
    let probe_rows = [9usize, d / 2, d.saturating_sub(10)];
    let score_axis = |sx: f32, sh: f32| -> f32 {
        // Known edge vector per module (e_known) and candidate perpendicular vector (e_perp).
        let (ux, uy, vx, vy) = if missing_tr {
            let ux = (dy * sx + dx * sh) * inv_span;
            let uy = (-dx * sx + dy * sh) * inv_span;
            (ux, uy, dx * inv_span, dy * inv_span)
        } else {
            let vx = (-dy * sx + dx * sh) * inv_span;
            let vy = (dx * sx + dy * sh) * inv_span;
            (dx * inv_span, dy * inv_span, vx, vy)
        };
        let ox = p0.x - 3.5 * ux - 3.5 * vx;
        let oy = p0.y - 3.5 * uy - 3.5 * vy;
        let mut score = 0.0f32;
        // Perpendicular timing pattern (row 6 when TR missing, col 6 when BL missing).
        for k in 8..max_k {
            let (u, v_c) = if missing_tr {
                (k as f32 + 0.5, 6.5)
            } else {
                (6.5, k as f32 + 0.5)
            };
            if let Some(val) = sample(ox + u * ux + v_c * vx, oy + u * uy + v_c * vy) {
                let signed = if (k & 1) == 0 { mid - val } else { val - mid };
                score += 2.5 * signed;
            }
        }
        // Interior module-center contrast sharpness along the unknown axis.
        for &r in &probe_rows {
            for k in 8..max_k {
                let (u, v_c) = if missing_tr {
                    (k as f32 + 0.5, r as f32 + 0.5)
                } else {
                    (r as f32 + 0.5, k as f32 + 0.5)
                };
                if let Some(val) = sample(ox + u * ux + v_c * vx, oy + u * uy + v_c * vy) {
                    score += (val - mid).abs();
                }
            }
        }
        score
    };

    let mut best_score = f32::NEG_INFINITY;
    let mut best_sx = 1.0f32;
    let mut best_sh = 0.0f32;
    for sx_i in -6..=6 {
        let sx = 1.0 + sx_i as f32 * 0.015;
        for sh_i in -4..=4 {
            let sh = sh_i as f32 * 0.015;
            let sc = score_axis(sx, sh);
            if sc > best_score {
                best_score = sc;
                best_sx = sx;
                best_sh = sh;
            }
        }
    }
    // Half-step local refinement around peak
    let (base_sx, base_sh) = (best_sx, best_sh);
    for sx_i in -1..=1 {
        let sx = base_sx + sx_i as f32 * 0.007;
        for sh_i in -1..=1 {
            let sh = base_sh + sh_i as f32 * 0.007;
            let sc = score_axis(sx, sh);
            if sc > best_score {
                best_score = sc;
                best_sx = sx;
                best_sh = sh;
            }
        }
    }

    let (tl_f, tr_f, bl_f) = if missing_tr {
        let tr_f = ResultPoint::new(
            p0.x + dy * best_sx + dx * best_sh,
            p0.y - dx * best_sx + dy * best_sh,
        );
        (p0, tr_f, p1)
    } else {
        let bl_f = ResultPoint::new(
            p0.x - dy * best_sx + dx * best_sh,
            p0.y + dx * best_sx + dy * best_sh,
        );
        (p0, p1, bl_f)
    };
    let br_f = ResultPoint::new(tr_f.x + bl_f.x - tl_f.x, tr_f.y + bl_f.y - tl_f.y);
    Some(PerspectiveTransform::quadrilateral_to_quadrilateral(
        3.5,
        3.5,
        df - 3.5,
        3.5,
        df - 3.5,
        df - 3.5,
        3.5,
        df - 3.5,
        tl_f.x,
        tl_f.y,
        tr_f.x,
        tr_f.y,
        br_f.x,
        br_f.y,
        bl_f.x,
        bl_f.y,
    ))
}

/// Cumulative time in microseconds of each detection/decoding stage; used only
/// for locating bottlenecks.
pub static RD_BLOCK_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RD_DETECT_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RD_LOOP_US: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RD_PATTERNS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static RD_CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub(crate) fn record_reader_us(block_us: u64, detect_us: u64, patterns: u64) {
    use std::sync::atomic::Ordering::Relaxed;
    RD_BLOCK_US.fetch_add(block_us, Relaxed);
    RD_DETECT_US.fetch_add(detect_us, Relaxed);
    RD_PATTERNS.fetch_add(patterns, Relaxed);
    RD_CALLS.fetch_add(1, Relaxed);
}

pub(crate) fn record_loop_us(us: u64) {
    crate::scan::wxing::qrcode::qrcode_reader::RD_LOOP_US
        .fetch_add(us, std::sync::atomic::Ordering::Relaxed);
}

/// Takes and resets: (block.reset us, detect us, candidate loop us, candidate
/// group count, call count)
pub fn take_reader_us() -> (u64, u64, u64, u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (
        RD_BLOCK_US.swap(0, Relaxed),
        RD_DETECT_US.swap(0, Relaxed),
        RD_LOOP_US.swap(0, Relaxed),
        RD_PATTERNS.swap(0, Relaxed),
        RD_CALLS.swap(0, Relaxed),
    )
}
