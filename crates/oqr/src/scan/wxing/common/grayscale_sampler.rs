//! Continuous grayscale subpixel resampling and module-space local-contrast
//! thresholding for QR codes that fail coarse binary-grid sampling (such as
//! low pixels-per-module symbols, optical defocus, or uneven lighting).

use super::bitmatrix::BitMatrix;
use super::grid_sampler::check_and_nudge_points;
use super::perspective_transform::PerspectiveTransform;

#[inline]
pub fn bilinear_sample(gray: &[u8], width: usize, height: usize, fx: f32, fy: f32) -> f32 {
    // Pixel i spans [i, i + 1) with center at i + 0.5.
    let x = (fx - 0.5).clamp(0.0, (width - 1) as f32);
    let y = (fy - 0.5).clamp(0.0, (height - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let row0 = y0 * width;
    let row1 = y1 * width;
    let v00 = gray[row0 + x0] as f32;
    let v10 = gray[row0 + x1] as f32;
    let v01 = gray[row1 + x0] as f32;
    let v11 = gray[row1 + x1] as f32;
    let top = v00 + (v10 - v00) * tx;
    let bot = v01 + (v11 - v01) * tx;
    top + (bot - top) * ty
}

/// Resamples continuous grayscale luminance at every module center `(x + 0.5 + ox, y + 0.5 + oy)`.
pub fn sample_luminance_grid(
    gray: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    dimension: usize,
    transform: &PerspectiveTransform,
    ox: f32,
    oy: f32,
) -> Option<Vec<f32>> {
    if width < 2 || height < 2 || dimension < 21 {
        return None;
    }
    let mut lum = vec![0.0f32; dimension * dimension];
    let mut points = vec![0.0f32; dimension << 1];
    let mut outlier: i32 = 0;
    let max_outlier = (dimension * dimension * 3 / 10) as i32 - 1;

    for y in 0..dimension {
        let y_value = y as f32 + 0.5 + oy;
        for x in 0..dimension {
            points[x << 1] = x as f32 + 0.5 + ox;
            points[(x << 1) + 1] = y_value;
        }
        transform.transform_points(&mut points);
        outlier += check_and_nudge_points(width, height, &mut points).ok()?;
        if outlier >= max_outlier {
            return None;
        }
        let row_out = &mut lum[y * dimension..(y + 1) * dimension];
        for x in 0..dimension {
            let mut val =
                bilinear_sample(gray, width, height, points[x << 1], points[(x << 1) + 1]);
            if inverted {
                val = 255.0 - val;
            }
            row_out[x] = val;
        }
    }
    Some(lum)
}

/// Resamples continuous grayscale luminance averaged over a 3x3 sub-module
/// kernel `[-0.25, 0, +0.25]^2` inside each module. Smooths intra-module
/// scratches, laser-etching grain, halftone dots, and photographic texture on
/// high pixels-per-module symbols.
pub fn sample_luminance_grid_area(
    gray: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    dimension: usize,
    transform: &PerspectiveTransform,
) -> Option<Vec<f32>> {
    if width < 2 || height < 2 || dimension < 21 {
        return None;
    }
    const OFFSETS: [f32; 3] = [-0.25, 0.0, 0.25];
    let mut lum = vec![0.0f32; dimension * dimension];
    let mut points = vec![0.0f32; dimension << 1];
    let mut outlier: i32 = 0;
    let max_outlier = (dimension * dimension * 3 / 10) as i32 - 1;

    for y in 0..dimension {
        let row_out = &mut lum[y * dimension..(y + 1) * dimension];
        for &dy in &OFFSETS {
            let y_value = y as f32 + 0.5 + dy;
            for &dx in &OFFSETS {
                for x in 0..dimension {
                    points[x << 1] = x as f32 + 0.5 + dx;
                    points[(x << 1) + 1] = y_value;
                }
                transform.transform_points(&mut points);
                if dx == 0.0 && dy == 0.0 {
                    outlier += check_and_nudge_points(width, height, &mut points).ok()?;
                    if outlier >= max_outlier {
                        return None;
                    }
                }
                for x in 0..dimension {
                    let mut val =
                        bilinear_sample(gray, width, height, points[x << 1], points[(x << 1) + 1]);
                    if inverted {
                        val = 255.0 - val;
                    }
                    row_out[x] += val;
                }
            }
        }
        for v in row_out.iter_mut() {
            *v *= 1.0 / 9.0;
        }
    }
    Some(lum)
}

pub(crate) fn build_integral(lum: &[f32], d: usize) -> Vec<f32> {
    let iw = d + 1;
    let mut integ = vec![0.0f32; iw * (d + 1)];
    for y in 0..d {
        let mut row_sum = 0.0f32;
        let src = &lum[y * d..(y + 1) * d];
        for x in 0..d {
            row_sum += src[x];
            integ[(y + 1) * iw + x + 1] = integ[y * iw + x + 1] + row_sum;
        }
    }
    integ
}

#[inline]
pub(crate) fn box_mean(integ: &[f32], d: usize, x: usize, y: usize, r: usize) -> f32 {
    let iw = d + 1;
    let x0 = x.saturating_sub(r);
    let y0 = y.saturating_sub(r);
    let x1 = (x + r + 1).min(d);
    let y1 = (y + r + 1).min(d);
    let sum = integ[y1 * iw + x1] - integ[y0 * iw + x1] - integ[y1 * iw + x0] + integ[y0 * iw + x0];
    sum / ((x1 - x0) * (y1 - y0)) as f32
}

#[inline]
fn gaussian_3x3(lum: &[f32], d: usize, x: usize, y: usize) -> f32 {
    let xm = x.saturating_sub(1);
    let xp = (x + 1).min(d - 1);
    let ym = y.saturating_sub(1) * d;
    let y0 = y * d;
    let yp = (y + 1).min(d - 1) * d;
    (lum[ym + xm]
        + 2.0 * lum[ym + x]
        + lum[ym + xp]
        + 2.0 * lum[y0 + xm]
        + 4.0 * lum[y0 + x]
        + 2.0 * lum[y0 + xp]
        + lum[yp + xm]
        + 2.0 * lum[yp + x]
        + lum[yp + xp])
        * (1.0 / 16.0)
}

/// Clamped Van Cittert iterative deconvolution in module space: inverts
/// moderate low-pass optical blur (Gaussian or disk defocus) without the
/// overshoot ringing of a single high-gain unsharp pass.
fn deconvolve_module_grid(lum: &[f32], d: usize, min_v: f32, max_v: f32, steps: usize) -> Vec<f32> {
    let mut est = lum.to_vec();
    let mut next = vec![0.0f32; lum.len()];
    for _ in 0..steps {
        for y in 0..d {
            let row = y * d;
            for x in 0..d {
                let blurred = gaussian_3x3(&est, d, x, y);
                let updated = est[row + x] + 1.4 * (lum[row + x] - blurred);
                next[row + x] = updated.clamp(min_v, max_v);
            }
        }
        std::mem::swap(&mut est, &mut next);
    }
    est
}

/// Thresholds a resampled module-space luminance grid using several
/// scale-invariant local-contrast and optical-deblurring passes.
pub fn threshold_luminance_grids(lum: &[f32], d: usize) -> Vec<BitMatrix> {
    let integ = build_integral(lum, d);
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in lum {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let range = max_v - min_v;
    if range < 4.0 {
        return Vec::new();
    }
    let lo = min_v + 0.15 * range;
    let hi = max_v - 0.15 * range;

    // (blur_kind: 0=none, 1=gauss3x3, 2=box5x5; unsharp alpha; threshold radius)
    const CONFIGS: [(u8, f32, usize); 4] = [
        (0, 0.0, 4), // pure subpixel local-module-scale adaptive threshold (9x9)
        (1, 1.2, 4), // mild module-space sharpening for blur / low-PPM interpolation
        (1, 2.5, 4), // stronger 3x3 module-space unsharp for defocus
        (2, 2.0, 5), // wider 5x5 module-space unsharp for heavier defocus
    ];

    let mut grids = Vec::with_capacity(CONFIGS.len() + 1);
    for &(blur_kind, alpha, th_r) in &CONFIGS {
        let Ok(mut bits) = BitMatrix::square(d) else {
            continue;
        };
        for y in 0..d {
            let row = y * d;
            for x in 0..d {
                let v = lum[row + x];
                let val = match blur_kind {
                    0 => v,
                    1 => v + alpha * (v - gaussian_3x3(lum, d, x, y)),
                    _ => v + alpha * (v - box_mean(&integ, d, x, y, 2)),
                };
                let t = box_mean(&integ, d, x, y, th_r).clamp(lo, hi);
                if val < t {
                    bits.set(x, y);
                }
            }
        }
        grids.push(bits);
    }

    let deconv = deconvolve_module_grid(lum, d, min_v, max_v, 4);
    let deconv_integ = build_integral(&deconv, d);
    if let Ok(mut bits) = BitMatrix::square(d) {
        for y in 0..d {
            let row = y * d;
            for x in 0..d {
                let t = box_mean(&deconv_integ, d, x, y, 4).clamp(lo, hi);
                if deconv[row + x] < t {
                    bits.set(x, y);
                }
            }
        }
        grids.push(bits);
    }
    grids
}

/// Computes the median dark and light values across the present 7x7 finder
/// patterns in a sampled `d x d` module grid (`present` orders `[TL, TR, BL]`).
fn finder_medians_present(vals: &[f32], d: usize, present: [bool; 3]) -> Option<(f32, f32)> {
    if d < 21 || vals.len() != d * d {
        return None;
    }
    let mut dark = Vec::with_capacity(99);
    let mut light = Vec::with_capacity(48);
    let origins = [(0usize, 0usize), (d - 7, 0), (0, d - 7)];
    for (&(fx, fy), &use_finder) in origins.iter().zip(&present) {
        if !use_finder {
            continue;
        }
        for dy in 0..7 {
            let row = (fy + dy) * d + fx;
            for dx in 0..7 {
                let is_border = dx == 0 || dx == 6 || dy == 0 || dy == 6;
                let is_center = (2..=4).contains(&dx) && (2..=4).contains(&dy);
                let v = vals[row + dx];
                if is_border || is_center {
                    dark.push(v);
                } else {
                    light.push(v);
                }
            }
        }
    }
    if dark.is_empty() || light.is_empty() {
        return None;
    }
    dark.sort_by(|a, b| a.total_cmp(b));
    light.sort_by(|a, b| a.total_cmp(b));
    Some((dark[dark.len() / 2], light[light.len() / 2]))
}

fn finder_medians(vals: &[f32], d: usize) -> Option<(f32, f32)> {
    finder_medians_present(vals, d, [true, true, true])
}

/// Estimates representative dark and light module values from the present
/// 7x7 finder patterns in a sampled `d x d` module grid, requiring at least
/// 3 levels of contrast.
pub fn finder_dark_light_present(vals: &[f32], d: usize, present: [bool; 3]) -> Option<(f32, f32)> {
    let (dark_med, light_med) = finder_medians_present(vals, d, present)?;
    if (light_med - dark_med).abs() >= 3.0 {
        Some((dark_med, light_med))
    } else {
        None
    }
}

/// Estimates representative dark and light module values from the three
/// 7x7 finder patterns in a sampled `d x d` module grid, requiring at least
/// 3 levels of contrast.
pub fn finder_dark_light(vals: &[f32], d: usize) -> Option<(f32, f32)> {
    finder_dark_light_present(vals, d, [true, true, true])
}

/// Builds thresholded `(BitMatrix, module_confidence)` grids from a sampled
/// module plane using local contrast and finder-calibrated skewed thresholds.
pub fn threshold_luminance_grids_soft(lum: &[f32], d: usize) -> Vec<(BitMatrix, Vec<f32>)> {
    threshold_luminance_grids_soft_present(lum, d, [true, true, true])
}

/// Same as [`threshold_luminance_grids_soft`], calibrating dark/light reference
/// levels from only the `present` `[TL, TR, BL]` finder patterns.
pub fn threshold_luminance_grids_soft_present(
    lum: &[f32],
    d: usize,
    present: [bool; 3],
) -> Vec<(BitMatrix, Vec<f32>)> {
    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    for &v in lum {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let full_range = max_v - min_v;
    if full_range < 3.0 {
        return Vec::new();
    }

    let (dark_ref, light_ref) =
        finder_dark_light_present(lum, d, present).unwrap_or((min_v, max_v));
    let ref_range = light_ref - dark_ref;

    let mut grids = Vec::with_capacity(14);

    // Local 5x5 Mean Absolute Deviation (MAD) weights: uniformly worn,
    // occluded, or glare-washed regions have low MAD even in the presence of
    // isolated scratches or dust specks, directing RS erasures onto damaged
    // regions first.
    let integ = build_integral(lum, d);
    let inv_half_ref = 2.0 / ref_range.abs().max(full_range).max(1.0);
    let mut local_w2 = vec![0.0f32; d * d];
    for y in 0..d {
        let y0 = y.saturating_sub(2);
        let y1 = (y + 2).min(d - 1);
        for x in 0..d {
            let x0 = x.saturating_sub(2);
            let x1 = (x + 2).min(d - 1);
            let mean = box_mean(&integ, d, x, y, 2);
            let mut dev_sum = 0.0f32;
            let count = ((x1 - x0 + 1) * (y1 - y0 + 1)) as f32;
            for yy in y0..=y1 {
                let row = yy * d;
                for xx in x0..=x1 {
                    dev_sum += (lum[row + xx] - mean).abs();
                }
            }
            let w = ((dev_sum / count) * inv_half_ref).clamp(0.0, 1.0);
            local_w2[y * d + x] = w * w;
        }
    }

    // When one finder pattern is missing, damage is often concentrated in that
    // corner's half-plane; prepare a gentle spatial prior for one extra soft view.
    let missing_corner: Option<(f32, f32)> = if !present[0] {
        Some((3.5, 3.5))
    } else if !present[1] {
        Some((d as f32 - 3.5, 3.5))
    } else if !present[2] {
        Some((3.5, d as f32 - 3.5))
    } else {
        None
    };

    // Local adaptive threshold with margin confidence (handles uneven lighting),
    // plus a local-contrast-weighted copy for partially worn/occluded codes.
    let lo = min_v + 0.15 * full_range;
    let hi = max_v - 0.15 * full_range;
    if let Ok(mut bits) = BitMatrix::square(d) {
        let mut conf = vec![0.0f32; d * d];
        let mut wconf = vec![0.0f32; d * d];
        for y in 0..d {
            let row = y * d;
            for x in 0..d {
                let v = lum[row + x];
                let t = box_mean(&integ, d, x, y, 4).clamp(lo, hi);
                if v < t {
                    bits.set(x, y);
                }
                let margin = (v - t).abs();
                conf[row + x] = margin;
                wconf[row + x] = margin * local_w2[row + x];
            }
        }
        if let Some((mx, my)) = missing_corner {
            if let Ok(bits_copy) = BitMatrix::from_bits(d, d, bits.as_slice()) {
                let inv_d = 1.0 / d as f32;
                let mut sconf = vec![0.0f32; d * d];
                for y in 0..d {
                    let row = y * d;
                    for x in 0..d {
                        let dist = ((x as f32 + 0.5 - mx).hypot(y as f32 + 0.5 - my) * inv_d)
                            .clamp(0.05, 1.0);
                        sconf[row + x] = wconf[row + x] * dist * dist;
                    }
                }
                grids.push((bits_copy, sconf));
            }
        }
        if let Ok(bits_copy) = BitMatrix::from_bits(d, d, bits.as_slice()) {
            grids.push((bits_copy, wconf));
        }
        grids.push((bits, conf));
    }

    // Finder-calibrated skewed global thresholds (handles asymmetric color
    // darkening/lightening, glare, and washed-out modules).
    const SKEW_FRACS: [f32; 9] = [0.5, 0.35, 0.65, 0.22, 0.78, 0.12, 0.88, 0.06, 0.94];
    if ref_range.abs() >= 3.0 {
        let dark_below = ref_range > 0.0;
        for (fi, &frac) in SKEW_FRACS.iter().enumerate() {
            let t = dark_ref + frac * ref_range;
            let Ok(mut bits) = BitMatrix::square(d) else {
                continue;
            };
            let mut conf = vec![0.0f32; d * d];
            for y in 0..d {
                let row = y * d;
                for x in 0..d {
                    let v = lum[row + x];
                    if if dark_below { v < t } else { v > t } {
                        bits.set(x, y);
                    }
                    conf[row + x] = (v - t).abs();
                }
            }
            if fi == 0 {
                if let Some((mx, my)) = missing_corner {
                    if let Ok(bits_copy) = BitMatrix::from_bits(d, d, bits.as_slice()) {
                        let inv_d = 1.0 / d as f32;
                        let mut sconf = vec![0.0f32; d * d];
                        for y in 0..d {
                            let row = y * d;
                            for x in 0..d {
                                // Use distance along the missing finder's half-plane
                                // (e.g. distance from the right edge when TR is missing).
                                let dist = if !present[1] {
                                    ((d as f32 - 0.5 - x as f32) * inv_d).clamp(0.05, 1.0)
                                } else if !present[2] {
                                    ((d as f32 - 0.5 - y as f32) * inv_d).clamp(0.05, 1.0)
                                } else {
                                    ((x as f32 + 0.5 - mx).hypot(y as f32 + 0.5 - my) * inv_d)
                                        .clamp(0.05, 1.0)
                                };
                                let norm_margin = (conf[row + x] * inv_half_ref * 0.5).clamp(0.0, 1.0);
                                sconf[row + x] = (0.2 + norm_margin) * local_w2[row + x] * dist;
                            }
                        }
                        grids.push((bits_copy, sconf));
                    }
                }
                if let Ok(bits_copy) = BitMatrix::from_bits(d, d, bits.as_slice()) {
                    let wconf: Vec<f32> = conf
                        .iter()
                        .zip(&local_w2)
                        .map(|(&c, &w)| (0.2 + (c * inv_half_ref * 0.5).clamp(0.0, 1.0)) * w)
                        .collect();
                    grids.push((bits_copy, wconf));
                }
            }
            grids.push((bits, conf));
        }
    }
    grids
}

#[inline]
fn bilinear_sample_rgba(
    rgba: &[u8],
    width: usize,
    height: usize,
    fx: f32,
    fy: f32,
) -> [f32; 3] {
    let x = (fx - 0.5).clamp(0.0, (width - 1) as f32);
    let y = (fy - 0.5).clamp(0.0, (height - 1) as f32);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let i00 = (y0 * width + x0) * 4;
    let i10 = (y0 * width + x1) * 4;
    let i01 = (y1 * width + x0) * 4;
    let i11 = (y1 * width + x1) * 4;
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        let v00 = rgba[i00 + c] as f32;
        let v10 = rgba[i10 + c] as f32;
        let v01 = rgba[i01 + c] as f32;
        let v11 = rgba[i11 + c] as f32;
        let top = v00 + (v10 - v00) * tx;
        let bot = v01 + (v11 - v01) * tx;
        out[c] = top + (bot - top) * ty;
    }
    out
}

#[inline]
fn nearest_sample_rgba(
    rgba: &[u8],
    width: usize,
    height: usize,
    fx: f32,
    fy: f32,
) -> [f32; 3] {
    let x = (fx.floor() as isize).clamp(0, width as isize - 1) as usize;
    let y = (fy.floor() as isize).clamp(0, height as isize - 1) as usize;
    let i = (y * width + x) * 4;
    [rgba[i] as f32, rgba[i + 1] as f32, rgba[i + 2] as f32]
}

/// Samples continuous RGB values at every module center of a saved candidate
/// homography and builds soft `(BitMatrix, module_confidence)` grids across
/// Y, R, G, B and illuminant-ray color-distance confidence.
///
/// When `nearest` is true, samples the nearest pixel center instead of
/// bilinear interpolation so 1 pixel-per-module symbols do not blend colors
/// across adjacent modules.
#[allow(clippy::too_many_arguments)]
pub fn sample_rgb_grids_soft(
    rgba: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    dimension: usize,
    transform: &PerspectiveTransform,
    scale: f32,
    offset_x: f32,
    offset_y: f32,
    nearest: bool,
) -> Vec<(BitMatrix, Vec<f32>)> {
    if width < 2 || height < 2 || dimension < 21 || scale <= 0.0 {
        return Vec::new();
    }
    let n = dimension * dimension;
    let mut ch_r = vec![0.0f32; n];
    let mut ch_g = vec![0.0f32; n];
    let mut ch_b = vec![0.0f32; n];
    let mut ch_y = vec![0.0f32; n];
    let mut points = vec![0.0f32; dimension << 1];
    let inv_scale = 1.0 / scale;

    for y in 0..dimension {
        let y_val = y as f32 + 0.5;
        for x in 0..dimension {
            points[x << 1] = x as f32 + 0.5;
            points[(x << 1) + 1] = y_val;
        }
        transform.transform_points(&mut points);
        let row = y * dimension;
        for x in 0..dimension {
            let ox = points[x << 1] * inv_scale + offset_x;
            let oy = points[(x << 1) + 1] * inv_scale + offset_y;
            let mut rgb = if nearest {
                nearest_sample_rgba(rgba, width, height, ox, oy)
            } else {
                bilinear_sample_rgba(rgba, width, height, ox, oy)
            };
            if inverted {
                rgb = [255.0 - rgb[0], 255.0 - rgb[1], 255.0 - rgb[2]];
            }
            ch_r[row + x] = rgb[0];
            ch_g[row + x] = rgb[1];
            ch_b[row + x] = rgb[2];
            ch_y[row + x] = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
        }
    }

    let mut grids = Vec::new();
    let planes: [&[f32]; 4] = [&ch_y, &ch_r, &ch_g, &ch_b];
    const SKEW_FRACS: [f32; 9] = [0.5, 0.35, 0.65, 0.22, 0.78, 0.12, 0.88, 0.06, 0.94];
    for plane in planes {
        let Some((dark_ref, light_ref)) = finder_dark_light(plane, dimension) else {
            continue;
        };
        let range = light_ref - dark_ref;
        let dark_below = range > 0.0;

        // Local adaptive and mild unsharp / deconvolved views on each channel
        // (matching `threshold_luminance_grids`, so chromatic channels get the
        // same optical-deblurring and uneven-lighting recovery as grayscale).
        let mut pmin = f32::INFINITY;
        let mut pmax = f32::NEG_INFINITY;
        for &v in plane {
            pmin = pmin.min(v);
            pmax = pmax.max(v);
        }
        let prange = pmax - pmin;
        if prange >= 3.0 {
            let integ = build_integral(plane, dimension);
            let lo = pmin + 0.15 * prange;
            let hi = pmax - 0.15 * prange;
            for &(blur_kind, alpha, th_r) in &[(0u8, 0.0f32, 4usize), (1, 1.2, 4), (1, 2.5, 4)] {
                let Ok(mut bits) = BitMatrix::square(dimension) else {
                    continue;
                };
                let mut conf = vec![0.0f32; n];
                for y in 0..dimension {
                    let row = y * dimension;
                    for x in 0..dimension {
                        let v = plane[row + x];
                        let val = if blur_kind == 0 {
                            v
                        } else {
                            v + alpha * (v - gaussian_3x3(plane, dimension, x, y))
                        };
                        let t = box_mean(&integ, dimension, x, y, th_r).clamp(lo, hi);
                        if if dark_below { val < t } else { val > t } {
                            bits.set(x, y);
                        }
                        conf[row + x] = (val - t).abs();
                    }
                }
                grids.push((bits, conf));
            }
            let deconv = deconvolve_module_grid(plane, dimension, pmin, pmax, 4);
            if let Some((d_dark, d_light)) = finder_dark_light(&deconv, dimension) {
                let d_range = d_light - d_dark;
                let d_below = d_range > 0.0;
                let t = d_dark + 0.5 * d_range;
                if let Ok(mut bits) = BitMatrix::square(dimension) {
                    let mut conf = vec![0.0f32; n];
                    for idx in 0..n {
                        let v = deconv[idx];
                        if if d_below { v < t } else { v > t } {
                            bits.set(idx % dimension, idx / dimension);
                        }
                        conf[idx] = (v - t).abs();
                    }
                    grids.push((bits, conf));
                }
            }
        }

        for &frac in &SKEW_FRACS {
            let t = dark_ref + frac * range;
            let Ok(mut bits) = BitMatrix::square(dimension) else {
                continue;
            };
            let mut conf = vec![0.0f32; n];
            for idx in 0..n {
                let v = plane[idx];
                if if dark_below { v < t } else { v > t } {
                    bits.set(idx % dimension, idx / dimension);
                }
                conf[idx] = (v - t).abs();
            }
            grids.push((bits, conf));
        }
    }

    // Color-distance confidence relative to finder dark/light reference RGB:
    // modules painted with an off-axis color sit far from both clean references
    // and get prioritized as RS erasures. Also include an illuminant-ray
    // distance view so clean modules darker than finderD or lighter than
    // finderL under uneven illumination are not penalized.
    if let (Some((rd, rl)), Some((gd, gl)), Some((bd, bl))) = (
        finder_medians(&ch_r, dimension),
        finder_medians(&ch_g, dimension),
        finder_medians(&ch_b, dimension),
    ) {
        let dv = [rl - rd, gl - gd, bl - bd];
        let len2 = dv[0] * dv[0] + dv[1] * dv[1] + dv[2] * dv[2];
        let len = len2.sqrt();
        if len >= 4.0 {
            let mut dist_conf = vec![0.0f32; n];
            let mut ray_conf = vec![0.0f32; n];
            let mut nearest_bits = BitMatrix::square(dimension).ok();
            for idx in 0..n {
                let dx = ch_r[idx] - rd;
                let dy = ch_g[idx] - gd;
                let dz = ch_b[idx] - bd;
                let d0 = (dx * dx + dy * dy + dz * dz).sqrt();
                let d1 = ((ch_r[idx] - rl).powi(2)
                    + (ch_g[idx] - gl).powi(2)
                    + (ch_b[idx] - bl).powi(2))
                .sqrt();
                dist_conf[idx] = -d0.min(d1) / len;
                let t = (dx * dv[0] + dy * dv[1] + dz * dv[2]) / len2;
                let px = dx - t * dv[0];
                let py = dy - t * dv[1];
                let pz = dz - t * dv[2];
                let d_perp = (px * px + py * py + pz * pz).sqrt() / len;
                let d_par = if t <= 0.0 || t >= 1.0 {
                    0.0
                } else {
                    t.min(1.0 - t)
                };
                ray_conf[idx] = -d_par.hypot(d_perp);
                if d0 < d1 {
                    if let Some(ref mut nb) = nearest_bits {
                        nb.set(idx % dimension, idx / dimension);
                    }
                }
            }
            if let Some(nb) = nearest_bits {
                if let Ok(nb_copy) = BitMatrix::from_bits(dimension, dimension, nb.as_slice()) {
                    grids.push((nb_copy, ray_conf));
                }
                grids.push((nb, dist_conf.clone()));
            }
            // Pair Y/R/G/B midpoint and skewed grids with RGB distance confidence.
            for plane in planes {
                let Some((dark_ref, light_ref)) = finder_dark_light(plane, dimension) else {
                    continue;
                };
                let range = light_ref - dark_ref;
                let dark_below = range > 0.0;
                for &frac in &[0.5f32, 0.3, 0.7] {
                    let t = dark_ref + frac * range;
                    let Ok(mut bits) = BitMatrix::square(dimension) else {
                        continue;
                    };
                    for idx in 0..n {
                        let v = plane[idx];
                        if if dark_below { v < t } else { v > t } {
                            bits.set(idx % dimension, idx / dimension);
                        }
                    }
                    grids.push((bits, dist_conf.clone()));
                }
            }
        }
    }

    grids
}
