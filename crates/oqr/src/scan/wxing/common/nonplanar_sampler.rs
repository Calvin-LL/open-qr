//! Smooth non-planar grid resampling for QR codes on curved, wrapped, or
//! rippled surfaces (bottles, cans, flexible packaging, wrinkled labels).
//!
//! Stage 1 fits a separable 5-knot Catmull-Rom displacement spline
//! `(du(x, y), dv(x, y))` in homography-rectified module coordinates by
//! coarse-to-fine coordinate ascent against two universal QR cues:
//!   1. Signed luminance agreement with ISO/IEC 18004 fixed patterns (finder
//!      rings, timing patterns, and all alignment patterns).
//!   2. Module-center bipolarity across evenly spaced interior modules.
//!
//! If Stage 1 locks onto the fixed patterns but fails Reed-Solomon decoding,
//! Stage 2 refines the warp with non-separable degrees of freedom that
//! `h(x) + v(y)` cannot represent: a bilinear bottom-right corner correction
//! (for alignment-pattern offset or perspective skew) followed by a bounded
//! 3x3 2D residual grid driven by local-mean module bipolarity (for localized
//! creases, bulges, and asymmetric bends).

use super::grayscale_sampler::{
    bilinear_sample, box_mean, build_integral, threshold_luminance_grids,
};
use super::perspective_transform::PerspectiveTransform;
use crate::scan::wxing::common::bitmatrix::BitMatrix;
use crate::scan::wxing::qrcode::version::Version;
use crate::scan::wxing::result::ResultPoint;

#[inline]
fn sample_uv(
    gray: &[u8],
    w: usize,
    h: usize,
    inverted: bool,
    t: &PerspectiveTransform,
    u: f32,
    v: f32,
) -> f32 {
    let mut pt = [u, v];
    t.transform_points(&mut pt);
    let mut val = bilinear_sample(gray, w, h, pt[0], pt[1]);
    if inverted {
        val = 255.0 - val;
    }
    val
}

#[inline]
fn eval_catmull_rom(knots: &[f32; 5], t: f32) -> f32 {
    let s = (t * 4.0).clamp(0.0, 4.0);
    let i = (s.floor() as usize).min(3);
    let f = s - i as f32;
    let p1 = knots[i];
    let p2 = knots[i + 1];
    let p0 = if i > 0 { knots[i - 1] } else { 2.0 * p1 - p2 };
    let p3 = if i + 2 < 5 {
        knots[i + 2]
    } else {
        2.0 * p2 - p1
    };
    let f2 = f * f;
    let f3 = f2 * f;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * f
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f3)
}

fn eval_curve(knots: &[f32; 5], d: usize, out: &mut [f32]) {
    let denom = (d - 1).max(1) as f32;
    for (k, slot) in out.iter_mut().enumerate().take(d) {
        *slot = eval_catmull_rom(knots, k as f32 / denom);
    }
}

struct FixedPoint {
    x: usize,
    y: usize,
    sign: f32,
    weight: f32,
}

fn build_fixed_points(d: usize) -> Vec<FixedPoint> {
    let ver_num = ((d as i32) - 17) >> 2;
    let Ok(version) = Version::for_number(ver_num) else {
        return Vec::new();
    };
    let Ok(tpl) = version.build_fixed_pattern_template() else {
        return Vec::new();
    };
    let Ok(val) = version.build_fixed_pattern_value() else {
        return Vec::new();
    };
    let mut pts = Vec::new();
    for y in 0..d {
        for x in 0..d {
            if tpl.get(x, y) != 0 {
                let is_dark = val.get(x, y) != 0;
                let in_finder = (x < 8 && y < 8) || (x >= d - 8 && y < 8) || (x < 8 && y >= d - 8);
                let weight = if in_finder { 0.6 } else { 1.8 };
                pts.push(FixedPoint {
                    x,
                    y,
                    sign: if is_dark { -1.0 } else { 1.0 },
                    weight,
                });
            }
        }
    }
    // Keep evaluation time bounded on large versions (v14-v40).
    if pts.len() > 280 {
        let step = pts.len() / 280;
        pts = pts.into_iter().step_by(step.max(1)).collect();
    }
    pts
}

#[derive(Default)]
struct SplineWarp {
    h_du: [f32; 5],
    h_dv: [f32; 5],
    v_du: [f32; 5],
    v_dv: [f32; 5],
}

#[allow(clippy::too_many_arguments)]
fn score_warp(
    gray: &[u8],
    w: usize,
    h: usize,
    inverted: bool,
    t: &PerspectiveTransform,
    d: usize,
    fixed: &[FixedPoint],
    grid_samples: &[(usize, usize)],
    mid: f32,
    inv_scale: f32,
    warp: &SplineWarp,
    buf_hdu: &mut [f32],
    buf_hdv: &mut [f32],
    buf_vdu: &mut [f32],
    buf_vdv: &mut [f32],
) -> f32 {
    eval_curve(&warp.h_du, d, buf_hdu);
    eval_curve(&warp.h_dv, d, buf_hdv);
    eval_curve(&warp.v_du, d, buf_vdu);
    eval_curve(&warp.v_dv, d, buf_vdv);

    let mut fixed_score = 0.0f32;
    let mut fixed_w = 0.0f32;
    for fp in fixed {
        let u = fp.x as f32 + 0.5 + buf_hdu[fp.x] + buf_vdu[fp.y];
        let v = fp.y as f32 + 0.5 + buf_hdv[fp.x] + buf_vdv[fp.y];
        let val = sample_uv(gray, w, h, inverted, t, u, v);
        let c = ((val - mid) * inv_scale).clamp(-1.2, 1.2);
        fixed_score += fp.weight * fp.sign * c;
        fixed_w += fp.weight;
    }

    let mut bip_score = 0.0f32;
    for &(x, y) in grid_samples {
        let u = x as f32 + 0.5 + buf_hdu[x] + buf_vdu[y];
        let v = y as f32 + 0.5 + buf_hdv[x] + buf_vdv[y];
        let val = sample_uv(gray, w, h, inverted, t, u, v);
        bip_score += ((val - mid).abs() * inv_scale).min(1.2);
    }

    let mut reg = 0.0f32;
    for knots in [&warp.h_du, &warp.h_dv, &warp.v_du, &warp.v_dv] {
        for i in 1..4 {
            let d2 = knots[i - 1] - 2.0 * knots[i] + knots[i + 1];
            reg += d2 * d2;
        }
    }

    let s_fixed = fixed_score / fixed_w.max(1.0);
    let s_bip = bip_score / grid_samples.len().max(1) as f32;
    s_fixed + 0.65 * s_bip - 0.008 * reg
}

/// Rescales the three finder centers from `t` (at `old_d`) into a pure affine
/// base frame for target dimension `new_d`. Useful when surface curvature
/// foreshortens the finder spacing and causes a +-4 dimension misestimate or
/// distorted edge-fitted homography.
pub fn affine_for_dimension(
    t: &PerspectiveTransform,
    old_d: usize,
    new_d: usize,
) -> PerspectiveTransform {
    let a = 3.5f32;
    let b_old = old_d as f32 - 3.5;
    let mut pts = [a, a, b_old, a, a, b_old];
    t.transform_points(&mut pts);
    let (tlx, tly) = (pts[0], pts[1]);
    let (trx, try_) = (pts[2], pts[3]);
    let (blx, bly) = (pts[4], pts[5]);
    let brx = trx - tlx + blx;
    let bry = try_ - tly + bly;
    let b_new = new_d as f32 - 3.5;
    PerspectiveTransform::quadrilateral_to_quadrilateral(
        a, a, b_new, a, b_new, b_new, a, b_new, tlx, tly, trx, try_, brx, bry, blx, bly,
    )
}

const GRID_RES: usize = 3;

#[inline]
fn eval_bilinear_3x3(ctrl: &[[f32; GRID_RES]; GRID_RES], fx: f32, fy: f32) -> f32 {
    let sx = (fx * 2.0).clamp(0.0, 2.0);
    let sy = (fy * 2.0).clamp(0.0, 2.0);
    let ix = (sx.floor() as usize).min(1);
    let iy = (sy.floor() as usize).min(1);
    let tx = sx - ix as f32;
    let ty = sy - iy as f32;
    let top = ctrl[iy][ix] * (1.0 - tx) + ctrl[iy][ix + 1] * tx;
    let bot = ctrl[iy + 1][ix] * (1.0 - tx) + ctrl[iy + 1][ix + 1] * tx;
    top * (1.0 - ty) + bot * ty
}

#[inline]
fn node_in_support(r: usize, c: usize, fx: f32, fy: f32) -> bool {
    let in_x = match c {
        0 => fx < 0.5,
        1 => fx > 0.0 && fx < 1.0,
        _ => fx > 0.5,
    };
    let in_y = match r {
        0 => fy < 0.5,
        1 => fy > 0.0 && fy < 1.0,
        _ => fy > 0.5,
    };
    in_x && in_y
}

/// Converged Stage 1 separable non-planar warp fit, retaining state so Stage 2
/// non-separable refinement can run only when Stage 1 locks onto fixed patterns
/// but fails Reed-Solomon decoding.
pub struct NonplanarFit<'a> {
    gray: &'a [u8],
    w: usize,
    h: usize,
    inverted: bool,
    d: usize,
    t: PerspectiveTransform,
    fixed: Vec<FixedPoint>,
    grid_samples: Vec<(usize, usize)>,
    mid: f32,
    inv_scale: f32,
    base_u: Vec<f32>,
    base_v: Vec<f32>,
    lum: Vec<f32>,
    corner_uv: [(f32, f32); 4],
}

impl<'a> NonplanarFit<'a> {
    fn corners(&self) -> Vec<ResultPoint> {
        let mut pts = [
            self.corner_uv[0].0,
            self.corner_uv[0].1,
            self.corner_uv[1].0,
            self.corner_uv[1].1,
            self.corner_uv[2].0,
            self.corner_uv[2].1,
            self.corner_uv[3].0,
            self.corner_uv[3].1,
        ];
        self.t.transform_points(&mut pts);
        vec![
            ResultPoint::new(pts[0], pts[1]),
            ResultPoint::new(pts[2], pts[3]),
            ResultPoint::new(pts[4], pts[5]),
            ResultPoint::new(pts[6], pts[7]),
        ]
    }

    pub fn grids_and_corners(&self) -> (Vec<BitMatrix>, Vec<ResultPoint>) {
        (threshold_luminance_grids(&self.lum, self.d), self.corners())
    }

    /// Refines the separable Stage 1 warp with a bilinear bottom-right corner
    /// offset followed by a bounded 3x3 2D residual grid using local-mean
    /// module bipolarity.
    pub fn refine_nonseparable(&mut self) -> (Vec<BitMatrix>, Vec<ResultPoint>) {
        let d = self.d;
        let inv_dm1 = 1.0 / (d - 1).max(1) as f32;
        let max_disp = (d as f32 * 0.16).clamp(2.5, 5.5);

        // Step 2a: Bilinear bottom-right corner correction (uv_du * fx * fy, uv_dv * fx * fy).
        let fixed_w: f32 = self.fixed.iter().map(|fp| fp.weight).sum::<f32>().max(1.0);
        let inv_fw = 1.0 / fixed_w;
        let inv_n1 = 1.0 / self.grid_samples.len().max(1) as f32;
        let score_uv = |uv_du: f32, uv_dv: f32| -> f32 {
            let mut fs = 0.0f32;
            for fp in &self.fixed {
                let idx = fp.y * d + fp.x;
                let xy = (fp.x as f32 * inv_dm1) * (fp.y as f32 * inv_dm1);
                let val = sample_uv(
                    self.gray,
                    self.w,
                    self.h,
                    self.inverted,
                    &self.t,
                    self.base_u[idx] + uv_du * xy,
                    self.base_v[idx] + uv_dv * xy,
                );
                fs += fp.weight * fp.sign * ((val - self.mid) * self.inv_scale).clamp(-1.2, 1.2);
            }
            let mut bs = 0.0f32;
            for &(x, y) in &self.grid_samples {
                let idx = y * d + x;
                let xy = (x as f32 * inv_dm1) * (y as f32 * inv_dm1);
                let val = sample_uv(
                    self.gray,
                    self.w,
                    self.h,
                    self.inverted,
                    &self.t,
                    self.base_u[idx] + uv_du * xy,
                    self.base_v[idx] + uv_dv * xy,
                );
                bs += ((val - self.mid).abs() * self.inv_scale).min(1.2);
            }
            fs * inv_fw + 0.65 * (bs * inv_n1) - 0.002 * (uv_du * uv_du + uv_dv * uv_dv)
        };

        let mut uv_du = 0.0f32;
        let mut uv_dv = 0.0f32;
        let mut best_uv = score_uv(uv_du, uv_dv);
        for &(step, half_iters) in &[(0.8f32, 3i32), (0.3f32, 2i32), (0.12f32, 2i32)] {
            for _ in 0..2 {
                let mut improved = false;
                for axis in 0..2 {
                    let cur = if axis == 0 { uv_du } else { uv_dv };
                    let mut best_val = cur;
                    for m in -half_iters..=half_iters {
                        if m == 0 {
                            continue;
                        }
                        let cand = (cur + m as f32 * step).clamp(-max_disp, max_disp);
                        let (cu, cv) = if axis == 0 {
                            (cand, uv_dv)
                        } else {
                            (uv_du, cand)
                        };
                        let sc = score_uv(cu, cv);
                        if sc > best_uv + 1e-4 {
                            best_uv = sc;
                            best_val = cand;
                            improved = true;
                        }
                    }
                    if axis == 0 {
                        uv_du = best_val;
                    } else {
                        uv_dv = best_val;
                    }
                }
                if !improved {
                    break;
                }
            }
        }

        if uv_du != 0.0 || uv_dv != 0.0 {
            for y in 0..d {
                let fy = y as f32 * inv_dm1;
                let row = y * d;
                for x in 0..d {
                    let xy = (x as f32 * inv_dm1) * fy;
                    let idx = row + x;
                    self.base_u[idx] += uv_du * xy;
                    self.base_v[idx] += uv_dv * xy;
                    self.lum[idx] = sample_uv(
                        self.gray,
                        self.w,
                        self.h,
                        self.inverted,
                        &self.t,
                        self.base_u[idx],
                        self.base_v[idx],
                    );
                }
            }
            self.corner_uv[3].0 += uv_du;
            self.corner_uv[3].1 += uv_dv;
        }

        // Step 2b: Local 9x9 module mean for illumination-invariant 2D residual fit.
        let integ = build_integral(&self.lum, d);
        let mut local_m = vec![0.0f32; d * d];
        for y in 0..d {
            let row = y * d;
            for x in 0..d {
                local_m[row + x] = box_mean(&integ, d, x, y, 4);
            }
        }

        let stride2 = (d / 18).max(1);
        let mut grid2: Vec<(usize, usize)> = Vec::new();
        for y in (1..d - 1).step_by(stride2) {
            for x in (1..d - 1).step_by(stride2) {
                grid2.push((x, y));
            }
        }
        let inv_n2 = 1.0 / grid2.len().max(1) as f32;

        // Precompute per-node support lists so testing a knot updates only its
        // affected neighborhood instead of rescanning the entire symbol.
        let mut node_fixed: [Vec<usize>; 9] = std::array::from_fn(|_| Vec::new());
        let mut node_grid2: [Vec<usize>; 9] = std::array::from_fn(|_| Vec::new());
        for (fi, fp) in self.fixed.iter().enumerate() {
            let fx = fp.x as f32 * inv_dm1;
            let fy = fp.y as f32 * inv_dm1;
            for r in 0..GRID_RES {
                for c in 0..GRID_RES {
                    if node_in_support(r, c, fx, fy) {
                        node_fixed[r * GRID_RES + c].push(fi);
                    }
                }
            }
        }
        for (gi, &(x, y)) in grid2.iter().enumerate() {
            let fx = x as f32 * inv_dm1;
            let fy = y as f32 * inv_dm1;
            for r in 0..GRID_RES {
                for c in 0..GRID_RES {
                    if node_in_support(r, c, fx, fy) {
                        node_grid2[r * GRID_RES + c].push(gi);
                    }
                }
            }
        }

        let mut rdu = [[0.0f32; GRID_RES]; GRID_RES];
        let mut rdv = [[0.0f32; GRID_RES]; GRID_RES];

        let mut fixed_terms = vec![0.0f32; self.fixed.len()];
        let mut fixed_sum = 0.0f32;
        for (fi, fp) in self.fixed.iter().enumerate() {
            let idx = fp.y * d + fp.x;
            let term = fp.weight
                * fp.sign
                * ((self.lum[idx] - local_m[idx]) * self.inv_scale).clamp(-1.2, 1.2);
            fixed_terms[fi] = term;
            fixed_sum += term;
        }
        let mut grid2_terms = vec![0.0f32; grid2.len()];
        let mut grid2_sum = 0.0f32;
        for (gi, &(x, y)) in grid2.iter().enumerate() {
            let idx = y * d + x;
            let term = ((self.lum[idx] - local_m[idx]).abs() * self.inv_scale).min(1.2);
            grid2_terms[gi] = term;
            grid2_sum += term;
        }
        let mut reg_sum = 0.0f32;
        let mut best = fixed_sum * inv_fw + grid2_sum * inv_n2;

        let max_res = 0.75f32;
        for &(step, half_iters) in &[(0.28f32, 2i32), (0.12f32, 2i32)] {
            for _pass in 0..2 {
                let mut improved = false;
                for r in 0..GRID_RES {
                    for c in 0..GRID_RES {
                        let node = r * GRID_RES + c;
                        let nf = &node_fixed[node];
                        let ng = &node_grid2[node];
                        for axis in 0..2 {
                            let cur = if axis == 0 { rdu[r][c] } else { rdv[r][c] };
                            let mut best_val = cur;
                            for m in -half_iters..=half_iters {
                                if m == 0 {
                                    continue;
                                }
                                let cand = (cur + m as f32 * step).clamp(-max_res, max_res);
                                if axis == 0 {
                                    rdu[r][c] = cand;
                                } else {
                                    rdv[r][c] = cand;
                                }
                                let mut df = 0.0f32;
                                for &fi in nf {
                                    let fp = &self.fixed[fi];
                                    let idx = fp.y * d + fp.x;
                                    let fx = fp.x as f32 * inv_dm1;
                                    let fy = fp.y as f32 * inv_dm1;
                                    let val = sample_uv(
                                        self.gray,
                                        self.w,
                                        self.h,
                                        self.inverted,
                                        &self.t,
                                        self.base_u[idx] + eval_bilinear_3x3(&rdu, fx, fy),
                                        self.base_v[idx] + eval_bilinear_3x3(&rdv, fx, fy),
                                    );
                                    let term = fp.weight
                                        * fp.sign
                                        * ((val - local_m[idx]) * self.inv_scale).clamp(-1.2, 1.2);
                                    df += term - fixed_terms[fi];
                                }
                                let mut dg = 0.0f32;
                                for &gi in ng {
                                    let (x, y) = grid2[gi];
                                    let idx = y * d + x;
                                    let fx = x as f32 * inv_dm1;
                                    let fy = y as f32 * inv_dm1;
                                    let val = sample_uv(
                                        self.gray,
                                        self.w,
                                        self.h,
                                        self.inverted,
                                        &self.t,
                                        self.base_u[idx] + eval_bilinear_3x3(&rdu, fx, fy),
                                        self.base_v[idx] + eval_bilinear_3x3(&rdv, fx, fy),
                                    );
                                    let term =
                                        ((val - local_m[idx]).abs() * self.inv_scale).min(1.2);
                                    dg += term - grid2_terms[gi];
                                }
                                let dreg = cand * cand - cur * cur;
                                let sc = (fixed_sum + df) * inv_fw + (grid2_sum + dg) * inv_n2
                                    - 0.015 * (reg_sum + dreg);
                                if sc > best + 1e-4 {
                                    best = sc;
                                    best_val = cand;
                                    improved = true;
                                }
                            }
                            if axis == 0 {
                                rdu[r][c] = best_val;
                            } else {
                                rdv[r][c] = best_val;
                            }
                            if best_val != cur {
                                reg_sum += best_val * best_val - cur * cur;
                                for &fi in nf {
                                    let fp = &self.fixed[fi];
                                    let idx = fp.y * d + fp.x;
                                    let fx = fp.x as f32 * inv_dm1;
                                    let fy = fp.y as f32 * inv_dm1;
                                    let val = sample_uv(
                                        self.gray,
                                        self.w,
                                        self.h,
                                        self.inverted,
                                        &self.t,
                                        self.base_u[idx] + eval_bilinear_3x3(&rdu, fx, fy),
                                        self.base_v[idx] + eval_bilinear_3x3(&rdv, fx, fy),
                                    );
                                    let term = fp.weight
                                        * fp.sign
                                        * ((val - local_m[idx]) * self.inv_scale).clamp(-1.2, 1.2);
                                    fixed_sum += term - fixed_terms[fi];
                                    fixed_terms[fi] = term;
                                }
                                for &gi in ng {
                                    let (x, y) = grid2[gi];
                                    let idx = y * d + x;
                                    let fx = x as f32 * inv_dm1;
                                    let fy = y as f32 * inv_dm1;
                                    let val = sample_uv(
                                        self.gray,
                                        self.w,
                                        self.h,
                                        self.inverted,
                                        &self.t,
                                        self.base_u[idx] + eval_bilinear_3x3(&rdu, fx, fy),
                                        self.base_v[idx] + eval_bilinear_3x3(&rdv, fx, fy),
                                    );
                                    let term =
                                        ((val - local_m[idx]).abs() * self.inv_scale).min(1.2);
                                    grid2_sum += term - grid2_terms[gi];
                                    grid2_terms[gi] = term;
                                }
                            }
                        }
                    }
                }
                if !improved {
                    break;
                }
            }
        }

        for y in 0..d {
            let fy = y as f32 * inv_dm1;
            let row = y * d;
            for x in 0..d {
                let fx = x as f32 * inv_dm1;
                let idx = row + x;
                let u = self.base_u[idx] + eval_bilinear_3x3(&rdu, fx, fy);
                let v = self.base_v[idx] + eval_bilinear_3x3(&rdv, fx, fy);
                self.base_u[idx] = u;
                self.base_v[idx] = v;
                self.lum[idx] = sample_uv(self.gray, self.w, self.h, self.inverted, &self.t, u, v);
            }
        }
        // Update warped corners: BL=(0,2), TL=(0,0), TR=(2,0), BR=(2,2) in (c, r).
        self.corner_uv[0].0 += rdu[2][0];
        self.corner_uv[0].1 += rdv[2][0];
        self.corner_uv[1].0 += rdu[0][0];
        self.corner_uv[1].1 += rdv[0][0];
        self.corner_uv[2].0 += rdu[0][2];
        self.corner_uv[2].1 += rdv[0][2];
        self.corner_uv[3].0 += rdu[2][2];
        self.corner_uv[3].1 += rdv[2][2];

        self.grids_and_corners()
    }
}

/// Fits a smooth separable spline warp around `t` and returns the fit state so
/// callers can try Stage 1 grids first and optionally invoke Stage 2
/// non-separable refinement on near-miss decodes.
pub fn fit_nonplanar<'a>(
    gray: &'a [u8],
    w: usize,
    h: usize,
    inverted: bool,
    d: usize,
    t: &PerspectiveTransform,
) -> Option<NonplanarFit<'a>> {
    let fixed = build_fixed_points(d);
    if fixed.is_empty() {
        return None;
    }
    let stride = (d / 9).max(2);
    let mut grid_samples = Vec::new();
    for y in (1..d - 1).step_by(stride) {
        for x in (1..d - 1).step_by(stride) {
            grid_samples.push((x, y));
        }
    }

    let mut min_v = f32::INFINITY;
    let mut max_v = f32::NEG_INFINITY;
    let mut sum = 0.0f32;
    for &(x, y) in &grid_samples {
        let v = sample_uv(gray, w, h, inverted, t, x as f32 + 0.5, y as f32 + 0.5);
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
        sum += v;
    }
    if max_v - min_v < 8.0 {
        return None;
    }
    let mid = sum / grid_samples.len().max(1) as f32;
    let inv_scale = 1.0 / ((max_v - min_v) * 0.45).max(12.0);

    let mut buf_hdu = vec![0.0f32; d];
    let mut buf_hdv = vec![0.0f32; d];
    let mut buf_vdu = vec![0.0f32; d];
    let mut buf_vdv = vec![0.0f32; d];

    let mut warp = SplineWarp::default();
    let mut best = score_warp(
        gray,
        w,
        h,
        inverted,
        t,
        d,
        &fixed,
        &grid_samples,
        mid,
        inv_scale,
        &warp,
        &mut buf_hdu,
        &mut buf_hdv,
        &mut buf_vdu,
        &mut buf_vdv,
    );

    let max_disp = (d as f32 * 0.16).clamp(2.5, 5.5);
    for &(step, half_iters) in &[(0.8f32, 3i32), (0.35f32, 2i32), (0.14f32, 2i32)] {
        for _pass in 0..2 {
            let mut improved = false;
            for axis in 0..4 {
                for ki in 0..5 {
                    let cur = match axis {
                        0 => warp.h_du[ki],
                        1 => warp.h_dv[ki],
                        2 => warp.v_du[ki],
                        _ => warp.v_dv[ki],
                    };
                    let mut best_val = cur;
                    for m in -half_iters..=half_iters {
                        if m == 0 {
                            continue;
                        }
                        let cand = (cur + m as f32 * step).clamp(-max_disp, max_disp);
                        match axis {
                            0 => warp.h_du[ki] = cand,
                            1 => warp.h_dv[ki] = cand,
                            2 => warp.v_du[ki] = cand,
                            _ => warp.v_dv[ki] = cand,
                        }
                        let sc = score_warp(
                            gray,
                            w,
                            h,
                            inverted,
                            t,
                            d,
                            &fixed,
                            &grid_samples,
                            mid,
                            inv_scale,
                            &warp,
                            &mut buf_hdu,
                            &mut buf_hdv,
                            &mut buf_vdu,
                            &mut buf_vdv,
                        );
                        if sc > best + 1e-4 {
                            best = sc;
                            best_val = cand;
                            improved = true;
                        }
                    }
                    match axis {
                        0 => warp.h_du[ki] = best_val,
                        1 => warp.h_dv[ki] = best_val,
                        2 => warp.v_du[ki] = best_val,
                        _ => warp.v_dv[ki] = best_val,
                    }
                }
            }
            if !improved {
                break;
            }
        }
    }

    eval_curve(&warp.h_du, d, &mut buf_hdu);
    eval_curve(&warp.h_dv, d, &mut buf_hdv);
    eval_curve(&warp.v_du, d, &mut buf_vdu);
    eval_curve(&warp.v_dv, d, &mut buf_vdv);

    let mut base_u = vec![0.0f32; d * d];
    let mut base_v = vec![0.0f32; d * d];
    let mut lum = vec![0.0f32; d * d];
    for y in 0..d {
        let row = y * d;
        for x in 0..d {
            let u = x as f32 + 0.5 + buf_hdu[x] + buf_vdu[y];
            let v = y as f32 + 0.5 + buf_hdv[x] + buf_vdv[y];
            base_u[row + x] = u;
            base_v[row + x] = v;
            lum[row + x] = sample_uv(gray, w, h, inverted, t, u, v);
        }
    }

    let df = d as f32;
    let corner_uv = [
        (
            buf_hdu[0] + buf_vdu[d - 1],
            df + buf_hdv[0] + buf_vdv[d - 1],
        ),
        (buf_hdu[0] + buf_vdu[0], buf_hdv[0] + buf_vdv[0]),
        (
            df + buf_hdu[d - 1] + buf_vdu[0],
            buf_hdv[d - 1] + buf_vdv[0],
        ),
        (
            df + buf_hdu[d - 1] + buf_vdu[d - 1],
            df + buf_hdv[d - 1] + buf_vdv[d - 1],
        ),
    ];

    Some(NonplanarFit {
        gray,
        w,
        h,
        inverted,
        d,
        t: *t,
        fixed,
        grid_samples,
        mid,
        inv_scale,
        base_u,
        base_v,
        lum,
        corner_uv,
    })
}

/// Fits a smooth separable spline warp around `t` and returns candidate
/// thresholded module grids along with the warped corner polygon.
pub fn sample_nonplanar_grids(
    gray: &[u8],
    w: usize,
    h: usize,
    inverted: bool,
    d: usize,
    t: &PerspectiveTransform,
) -> (Vec<BitMatrix>, Vec<ResultPoint>) {
    match fit_nonplanar(gray, w, h, inverted, d, t) {
        Some(fit) => fit.grids_and_corners(),
        None => (Vec::new(), Vec::new()),
    }
}
