//! Fit the image-to-module homography to the three finder patterns' ring edges.
//! This gives a fourth-corner estimate even when no alignment pattern exists.
use super::finder_pattern::FinderPatternInfo;
use crate::scan::wxing::common::{
    bitmatrix::BitMatrix, perspective_transform::PerspectiveTransform,
};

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
