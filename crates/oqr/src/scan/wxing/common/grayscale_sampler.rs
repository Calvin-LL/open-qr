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
