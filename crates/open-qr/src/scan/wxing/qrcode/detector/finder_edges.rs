//! Fit the image-to-module homography to the three finder patterns' ring edges.
//! This gives a fourth-corner estimate even when no alignment pattern exists.
use super::finder_pattern::FinderPatternInfo;
use crate::scan::wxing::common::{
    bitmatrix::BitMatrix, grayscale_sampler::bilinear_sample,
    perspective_transform::PerspectiveTransform,
};
use crate::scan::wxing::result::ResultPoint;

struct Constraint {
    point: [f64; 2],
    axis: usize,
    value: f64,
}

struct Fit {
    mean: [f64; 2],
    scale: f64,
    h: [f64; 8],
    dimension: f64,
}

impl Fit {
    fn from_edges(edges: &[Constraint], dimension: f64) -> Option<Self> {
        if edges.len() < 8 {
            return None;
        }
        let mut mean = [0.; 2];
        for e in edges {
            mean[0] += e.point[0];
            mean[1] += e.point[1];
        }
        for v in &mut mean {
            *v /= edges.len() as f64;
        }
        let distance: f64 = edges
            .iter()
            .map(|e| (e.point[0] - mean[0]).hypot(e.point[1] - mean[1]))
            .sum();
        if distance <= 0. {
            return None;
        }
        let scale = 2f64.sqrt() * edges.len() as f64 / distance;

        // Incremental QR factorization of the normalized least-squares system.
        // Givens rotations keep only eight triangular rows, plus the RHS.
        let mut upper = [[0f64; 9]; 8];
        for edge in edges {
            let x = (edge.point[0] - mean[0]) * scale;
            let y = (edge.point[1] - mean[1]) * scale;
            let v = edge.value / dimension;
            let mut row = [0., 0., 0., 0., 0., 0., -v * x, -v * y, v];
            row[3 * edge.axis..3 * edge.axis + 3].copy_from_slice(&[x, y, 1.]);
            for (i, pivot) in upper.iter_mut().enumerate() {
                if row[i] == 0. {
                    continue;
                }
                let norm = pivot[i].hypot(row[i]);
                let (c, s) = (pivot[i] / norm, row[i] / norm);
                for j in i..9 {
                    let old = pivot[j];
                    pivot[j] = c * old + s * row[j];
                    row[j] = -s * old + c * row[j];
                }
            }
        }
        let mut h = [0.; 8];
        for i in (0..8).rev() {
            if upper[i][i].abs() < 1e-12 {
                return None;
            }
            let sum: f64 = (i + 1..8).map(|j| upper[i][j] * h[j]).sum();
            h[i] = (upper[i][8] - sum) / upper[i][i];
        }
        Some(Self {
            mean,
            scale,
            h,
            dimension,
        })
    }

    fn error(&self, edge: &Constraint) -> f64 {
        let x = (edge.point[0] - self.mean[0]) * self.scale;
        let y = (edge.point[1] - self.mean[1]) * self.scale;
        let offset = edge.axis * 3;
        let denom = self.h[6] * x + self.h[7] * y + 1.;
        if denom.abs() < 1e-12 {
            return f64::INFINITY;
        }
        ((self.h[offset] * x + self.h[offset + 1] * y + self.h[offset + 2]) * self.dimension
            / denom
            - edge.value)
            .abs()
    }

    fn project_to_image(&self, u: f32, v: f32) -> Option<[f32; 2]> {
        let (u, v) = (f64::from(u) / self.dimension, f64::from(v) / self.dimension);
        let h = &self.h;
        let (a, b, c, d) = (
            h[0] - u * h[6],
            h[1] - u * h[7],
            h[3] - v * h[6],
            h[4] - v * h[7],
        );
        let det = a * d - b * c;
        if det.abs() < 1e-12 {
            return None;
        }
        let (p, q) = (u - h[2], v - h[5]);
        Some([
            ((p * d - b * q) / det / self.scale + self.mean[0]) as f32,
            ((a * q - p * c) / det / self.scale + self.mean[1]) as f32,
        ])
    }
}

fn ray_edges(image: &BitMatrix, center: [f32; 2], direction: [f32; 2], max_u: f32) -> Vec<f32> {
    let step = 0.5 / direction[0].hypot(direction[1]);
    let mut color = image.get(center[0] as usize, center[1] as usize);
    let mut start = None;
    let mut found = Vec::with_capacity(3);
    let mut u = step;
    while u <= max_u && found.len() < 3 {
        let x = (center[0] + u * direction[0]) as i32;
        let y = (center[1] + u * direction[1]) as i32;
        if x < 0 || y < 0 || x as usize >= image.width() || y as usize >= image.height() {
            break;
        }
        let next = image.get(x as usize, y as usize);
        if next == color {
            start = None;
        } else {
            let from = *start.get_or_insert(u);
            if u - from >= 0.3 {
                found.push(from - step / 2.);
                color = next;
                start = None;
            }
        }
        u += step;
    }
    found
}

pub(super) fn transform(
    image: &BitMatrix,
    info: FinderPatternInfo,
    dimension: i32,
) -> Option<PerspectiveTransform> {
    transform_with_options(image, info, dimension, false)
}

pub(super) fn transform_projective(
    image: &BitMatrix,
    info: FinderPatternInfo,
    dimension: i32,
) -> Option<PerspectiveTransform> {
    transform_with_options(image, info, dimension, true)
}

fn transform_with_options(
    image: &BitMatrix,
    info: FinderPatternInfo,
    dimension: i32,
    wide: bool,
) -> Option<PerspectiveTransform> {
    if !(21..=177).contains(&dimension) {
        return None;
    }
    let max_u = if wide { 7.5 } else { 5.5 };
    let (min_len, max_len) = if wide { (0.35, 2.5) } else { (0.5, 2.0) };
    let d = dimension as f32;
    let tl = info.top_left.point;
    let tr = info.top_right.point;
    let bl = info.bottom_left.point;
    let axis_x = [(tr.x - tl.x) / (d - 7.), (tr.y - tl.y) / (d - 7.)];
    let axis_y = [(bl.x - tl.x) / (d - 7.), (bl.y - tl.y) / (d - 7.)];
    let finders = [(tl, [3.5, 3.5]), (tr, [d - 3.5, 3.5]), (bl, [3.5, d - 3.5])];
    let mut edges = Vec::new();
    for (point, coords) in finders {
        if point.x < 0.
            || point.y < 0.
            || point.x >= image.width() as f32
            || point.y >= image.height() as f32
            || image.get(point.x as usize, point.y as usize) == 0
        {
            continue;
        }
        for axis in 0..2 {
            edges.push(Constraint {
                point: [point.x.into(), point.y.into()],
                axis,
                value: coords[axis].into(),
            });
            for sign in [-1., 1.] {
                for ray in 0..7 {
                    let slope = 0.36 * (ray as f32 / 3. - 1.);
                    let (a, b) = if axis == 0 {
                        (sign, slope)
                    } else {
                        (slope, sign)
                    };
                    let dir = [a * axis_x[0] + b * axis_y[0], a * axis_x[1] + b * axis_y[1]];
                    let hits = ray_edges(image, [point.x, point.y], dir, max_u);
                    if hits.len() < 2 {
                        continue;
                    }
                    let length = hits
                        .iter()
                        .enumerate()
                        .map(|(i, &t)| t / (1.5 + i as f32))
                        .sum::<f32>()
                        / hits.len() as f32;
                    if !(min_len..=max_len).contains(&length)
                        || hits
                            .iter()
                            .enumerate()
                            .any(|(i, &t)| (t - (1.5 + i as f32) * length).abs() > 0.4 * length)
                    {
                        continue;
                    }
                    for (i, t) in hits.into_iter().enumerate() {
                        edges.push(Constraint {
                            point: [(point.x + t * dir[0]).into(), (point.y + t * dir[1]).into()],
                            axis,
                            value: (coords[axis] + sign * (1.5 + i as f32)).into(),
                        });
                    }
                }
            }
        }
    }
    let mut fit = Fit::from_edges(&edges, d.into())?;
    for _ in 0..2 {
        let mut errors: Vec<_> = edges.iter().map(|e| fit.error(e)).collect();
        let mid = errors.len() / 2;
        let (_, median, _) = errors.select_nth_unstable_by(mid, f64::total_cmp);
        let threshold = (3. * *median).max(0.2);
        let old = edges.len();
        edges.retain(|e| fit.error(e) <= threshold);
        if edges.len() == old {
            break;
        }
        fit = Fit::from_edges(&edges, d.into())?;
    }
    let (a, b) = (3.5, d - 3.5);
    let [x0, y0] = fit.project_to_image(a, a)?;
    let [x1, y1] = fit.project_to_image(b, a)?;
    let [x2, y2] = fit.project_to_image(b, b)?;
    let [x3, y3] = fit.project_to_image(a, b)?;
    let tolerance = 1.5
        * if wide {
            axis_x[0].hypot(axis_x[1]).max(axis_y[0].hypot(axis_y[1]))
        } else {
            axis_x[0].hypot(axis_x[1])
        };
    for (x, y, p) in [(x0, y0, tl), (x1, y1, tr), (x3, y3, bl)] {
        if (x - p.x).hypot(y - p.y) > tolerance {
            return None;
        }
    }
    Some(PerspectiveTransform::quadrilateral_to_quadrilateral(
        a, a, b, a, b, b, a, b, x0, y0, x1, y1, x2, y2, x3, y3,
    ))
}

fn ray_edges_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    threshold: f32,
    center: [f32; 2],
    direction: [f32; 2],
    max_u: f32,
) -> Vec<f32> {
    let dir_len = direction[0].hypot(direction[1]);
    if dir_len < 1e-3 {
        return Vec::new();
    }
    let step = 0.25 / dir_len;
    let sample = |u: f32| -> Option<f32> {
        let fx = center[0] + u * direction[0];
        let fy = center[1] + u * direction[1];
        if fx < 0.0 || fy < 0.0 || fx >= width as f32 || fy >= height as f32 {
            return None;
        }
        let v = bilinear_sample(gray, width, height, fx, fy);
        Some(if inverted { 255.0 - v } else { v })
    };
    let Some(mut prev_v) = sample(0.0) else {
        return Vec::new();
    };
    let mut dark = prev_v < threshold;
    if !dark {
        return Vec::new();
    }
    let mut found = Vec::with_capacity(3);
    let mut u = step;
    while u <= max_u && found.len() < 3 {
        let Some(v) = sample(u) else {
            break;
        };
        let next_dark = v < threshold;
        if next_dark != dark {
            let denom = v - prev_v;
            let frac = if denom.abs() > 1e-4 {
                ((threshold - prev_v) / denom).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let cross_u = (u - step) + frac * step;
            // Ignore tiny sub-0.3 module speckles
            if found.last().is_none_or(|&prev_u| cross_u - prev_u >= 0.35) {
                found.push(cross_u);
                dark = next_dark;
            }
        }
        prev_v = v;
        u += step;
    }
    found
}

/// Solves a 3-parameter affine coordinate fit `target = c0*nx + c1*ny + c2`
/// using normal equations with centered, scaled coordinates.
fn solve_linear_3(pts: &[([f64; 2], f64)], mean: [f64; 2], scale: f64) -> Option<[f64; 3]> {
    if pts.len() < 4 {
        return None;
    }
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [0.0f64; 3];
    for &(p, val) in pts {
        let x = (p[0] - mean[0]) * scale;
        let y = (p[1] - mean[1]) * scale;
        let row = [x, y, 1.0];
        for i in 0..3 {
            b[i] += row[i] * val;
            for j in 0..3 {
                a[i][j] += row[i] * row[j];
            }
        }
    }
    // Gaussian elimination with partial pivoting
    let mut m = [
        [a[0][0], a[0][1], a[0][2], b[0]],
        [a[1][0], a[1][1], a[1][2], b[1]],
        [a[2][0], a[2][1], a[2][2], b[2]],
    ];
    for col in 0..3 {
        let mut pivot = col;
        for row in (col + 1)..3 {
            if m[row][col].abs() > m[pivot][col].abs() {
                pivot = row;
            }
        }
        if m[pivot][col].abs() < 1e-12 {
            return None;
        }
        m.swap(col, pivot);
        let div = m[col][col];
        for j in col..4 {
            m[col][j] /= div;
        }
        for row in 0..3 {
            if row == col {
                continue;
            }
            let factor = m[row][col];
            for j in col..4 {
                m[row][j] -= factor * m[col][j];
            }
        }
    }
    Some([m[0][3], m[1][3], m[2][3]])
}

fn fit_axis_robust(mut pts: Vec<([f64; 2], f64)>, mean: [f64; 2], scale: f64) -> Option<[f64; 3]> {
    let mut coeff = solve_linear_3(&pts, mean, scale)?;
    for _ in 0..2 {
        let mut errs: Vec<f64> = pts
            .iter()
            .map(|&(p, v)| {
                let x = (p[0] - mean[0]) * scale;
                let y = (p[1] - mean[1]) * scale;
                (coeff[0] * x + coeff[1] * y + coeff[2] - v).abs()
            })
            .collect();
        let mid = errs.len() / 2;
        let (_, median, _) = errs.select_nth_unstable_by(mid, f64::total_cmp);
        let thr = (2.5 * *median).max(0.2);
        let old = pts.len();
        pts.retain(|&(p, v)| {
            let x = (p[0] - mean[0]) * scale;
            let y = (p[1] - mean[1]) * scale;
            (coeff[0] * x + coeff[1] * y + coeff[2] - v).abs() <= thr
        });
        if pts.len() == old {
            break;
        }
        coeff = solve_linear_3(&pts, mean, scale)?;
    }
    Some(coeff)
}

/// Fits a 6-DOF affine transform to the ring edges of two intact finder
/// patterns in continuous grayscale, allowing recovery when the third finder
/// pattern is missing or destroyed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn transform_affine_two_finders_gray(
    gray: &[u8],
    width: usize,
    height: usize,
    inverted: bool,
    threshold: f32,
    tl: ResultPoint,
    tr: ResultPoint,
    bl: ResultPoint,
    present: [bool; 3],
    dimension: i32,
) -> Option<PerspectiveTransform> {
    if !(21..=177).contains(&dimension) || width < 2 || height < 2 {
        return None;
    }
    let d = dimension as f32;
    let axis_x = [(tr.x - tl.x) / (d - 7.0), (tr.y - tl.y) / (d - 7.0)];
    let axis_y = [(bl.x - tl.x) / (d - 7.0), (bl.y - tl.y) / (d - 7.0)];
    let init_ms = axis_x[0].hypot(axis_x[1]).max(axis_y[0].hypot(axis_y[1]));
    if init_ms < 1.2 {
        return None;
    }

    let finders = [
        (tl, [3.5f32, 3.5], present[0]),
        (tr, [d - 3.5, 3.5], present[1]),
        (bl, [3.5, d - 3.5], present[2]),
    ];
    let mut u_pts: Vec<([f64; 2], f64)> = Vec::new();
    let mut v_pts: Vec<([f64; 2], f64)> = Vec::new();
    for (point, coords, is_present) in finders {
        if !is_present {
            continue;
        }
        if point.x < 0.0 || point.y < 0.0 || point.x >= width as f32 || point.y >= height as f32 {
            continue;
        }
        for axis in 0..2 {
            let target = if axis == 0 { &mut u_pts } else { &mut v_pts };
            target.push(([point.x.into(), point.y.into()], coords[axis].into()));
            for sign in [-1.0f32, 1.0] {
                for ray in 0..7 {
                    let slope = 0.36 * (ray as f32 / 3.0 - 1.0);
                    let (a, b) = if axis == 0 {
                        (sign, slope)
                    } else {
                        (slope, sign)
                    };
                    let dir = [a * axis_x[0] + b * axis_y[0], a * axis_x[1] + b * axis_y[1]];
                    let hits = ray_edges_gray(
                        gray,
                        width,
                        height,
                        inverted,
                        threshold,
                        [point.x, point.y],
                        dir,
                        5.2,
                    );
                    if hits.len() < 2 {
                        continue;
                    }
                    let length = hits
                        .iter()
                        .enumerate()
                        .map(|(i, &t)| t / (1.5 + i as f32))
                        .sum::<f32>()
                        / hits.len() as f32;
                    if !(0.65..=1.5).contains(&length)
                        || hits
                            .iter()
                            .enumerate()
                            .any(|(i, &t)| (t - (1.5 + i as f32) * length).abs() > 0.35 * length)
                    {
                        continue;
                    }
                    for (i, t) in hits.into_iter().enumerate() {
                        target.push((
                            [(point.x + t * dir[0]).into(), (point.y + t * dir[1]).into()],
                            (coords[axis] + sign * (1.5 + i as f32)).into(),
                        ));
                    }
                }
            }
        }
    }
    if u_pts.len() < 8 || v_pts.len() < 8 {
        return None;
    }

    let mut mean = [0.0f64; 2];
    let total = (u_pts.len() + v_pts.len()) as f64;
    for &(p, _) in u_pts.iter().chain(v_pts.iter()) {
        mean[0] += p[0];
        mean[1] += p[1];
    }
    mean[0] /= total;
    mean[1] /= total;
    let dist_sum: f64 = u_pts
        .iter()
        .chain(v_pts.iter())
        .map(|&(p, _)| (p[0] - mean[0]).hypot(p[1] - mean[1]))
        .sum();
    if dist_sum <= 1e-6 {
        return None;
    }
    let scale = 2.0f64.sqrt() * total / dist_sum;

    let cu = fit_axis_robust(u_pts, mean, scale)?;
    let cv = fit_axis_robust(v_pts, mean, scale)?;
    let det = cu[0] * cv[1] - cu[1] * cv[0];
    if det.abs() < 1e-12 {
        return None;
    }
    let project = |u: f32, v: f32| -> [f32; 2] {
        let pu = f64::from(u) - cu[2];
        let pv = f64::from(v) - cv[2];
        let nx = (pu * cv[1] - cu[1] * pv) / det;
        let ny = (cu[0] * pv - pu * cv[0]) / det;
        [(nx / scale + mean[0]) as f32, (ny / scale + mean[1]) as f32]
    };

    let (a, b) = (3.5, d - 3.5);
    let [x0, y0] = project(a, a);
    let [x1, y1] = project(b, a);
    let [x2, y2] = project(b, b);
    let [x3, y3] = project(a, b);

    // Reject runaway extrapolations: present finders must stay close and axis
    // lengths must stay near the initial module scale.
    let tol = 1.5 * init_ms;
    for ((x, y), (p, is_present)) in [
        ((x0, y0), (tl, present[0])),
        ((x1, y1), (tr, present[1])),
        ((x3, y3), (bl, present[2])),
    ] {
        if is_present && (x - p.x).hypot(y - p.y) > tol {
            return None;
        }
    }
    let fitted_ux = (x1 - x0).hypot(y1 - y0) / (d - 7.0);
    let fitted_vy = (x3 - x0).hypot(y3 - y0) / (d - 7.0);
    if !(0.7..=1.45).contains(&(fitted_ux / init_ms))
        || !(0.7..=1.45).contains(&(fitted_vy / init_ms))
    {
        return None;
    }

    Some(PerspectiveTransform::quadrilateral_to_quadrilateral(
        a, a, b, a, b, b, a, b, x0, y0, x1, y1, x2, y2, x3, y3,
    ))
}
