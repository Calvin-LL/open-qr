use crate::generate::{
    canvas::PixelCanvas,
    utils::{RowCol, XY, round_up_to_odd::RoundUpToOdd},
};
use fast_image_resize::{
    ResizeOptions, Resizer,
    images::{Image, ImageRef},
};
use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};

#[derive(Debug, Clone)]
pub enum ImageData {
    NoAlpha {
        file_url: Box<str>,
        width: u16,
        height: u16,
    },
    Svg {
        svg: Box<str>,
        alpha_data: ImageAlphaData,
        width: u16,
        height: u16,
    },
    WithAlpha {
        file_url: Box<str>,
        alpha_data: ImageAlphaData,
        width: u16,
        height: u16,
    },
}
impl ImageData {
    pub fn new(file_url: &str, alpha_data: Option<&[u8]>, width: u16, height: u16) -> Self {
        if let Some(alpha_data) = alpha_data
            && alpha_data.len() == width as usize * height as usize
        {
            Self::WithAlpha {
                file_url: Box::from(file_url),
                alpha_data: ImageAlphaData::new_from_slice(alpha_data, width, height),
                width,
                height,
            }
        } else {
            Self::NoAlpha {
                file_url: Box::from(file_url),
                width,
                height,
            }
        }
    }

    pub fn new_svg(svg: &str, alpha_data: &[u8], width: u16, height: u16) -> Self {
        Self::Svg {
            svg: Box::from(svg),
            alpha_data: ImageAlphaData::new_from_slice(alpha_data, width, height),
            width,
            height,
        }
    }

    pub fn width(&self) -> u16 {
        match self {
            Self::NoAlpha { width, .. }
            | Self::Svg { width, .. }
            | Self::WithAlpha { width, .. } => *width,
        }
    }

    pub fn height(&self) -> u16 {
        match self {
            Self::NoAlpha { height, .. }
            | Self::Svg { height, .. }
            | Self::WithAlpha { height, .. } => *height,
        }
    }

    pub(crate) fn get_alpha_at(&self, coordinates: XY<u16>) -> u8 {
        match self {
            Self::NoAlpha { .. } => 255,
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                alpha_data.get_alpha_at(coordinates)
            }
        }
    }

    pub(crate) fn get_average_alpha_at_square(&self, coordinates: XY<i32>, size: u16) -> u8 {
        match self {
            Self::NoAlpha { .. } => 255,
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                alpha_data.get_average_alpha_at_square(coordinates, size)
            }
        }
    }

    pub(crate) fn file_url(&self) -> &str {
        match self {
            Self::NoAlpha { file_url, .. } => file_url,
            Self::Svg { .. } => panic!("SVG images do not have a file URL"),
            Self::WithAlpha { file_url, .. } => file_url,
        }
    }

    pub(crate) fn resized(&self, width: u16) -> Self {
        match self {
            Self::NoAlpha { .. } => {
                let height =
                    (self.height() as f32 * (width as f32 / self.width() as f32)).round() as u16;

                Self::NoAlpha {
                    file_url: Box::from(self.file_url()),
                    width,
                    height,
                }
            }
            Self::Svg {
                svg, alpha_data, ..
            } => {
                let resized_alpha_data = alpha_data.resized(width);
                let width = resized_alpha_data.width;
                let height = resized_alpha_data.height;

                Self::Svg {
                    svg: svg.clone(),
                    alpha_data: resized_alpha_data,
                    width,
                    height,
                }
            }
            Self::WithAlpha { alpha_data, .. } => {
                let resized_alpha_data = alpha_data.resized(width);
                let width = resized_alpha_data.width;
                let height = resized_alpha_data.height;

                Self::WithAlpha {
                    file_url: Box::from(self.file_url()),
                    alpha_data: resized_alpha_data,
                    width,
                    height,
                }
            }
        }
    }

    pub(crate) fn iter<'a>(&'a self) -> Box<dyn Iterator<Item = (XY<u16>, u8)> + 'a> {
        match self {
            Self::NoAlpha { .. } => Box::new(
                (0..self.width() as usize * self.height() as usize).map(|index| {
                    let y = index / self.width() as usize;
                    let x = index % self.width() as usize;
                    (XY(x as u16, y as u16), 255)
                }),
            ),
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                Box::new(alpha_data.iter())
            }
        }
    }

    /// Returns the dimensions and opaque pixel runs of the image capped to at
    /// most 100 px wide (matching `resized(100)`), caching the downscaled alpha
    /// data and first threshold's runs on `self` so repeated QR generations and
    /// version probes reuse them without rescanning.
    pub(crate) fn search_dims_and_opaque_runs(
        &self,
        alpha_threshold: u8,
    ) -> (u16, u16, Cow<'_, [(i64, i64, i64)]>) {
        match self {
            Self::NoAlpha { width, height, .. } => {
                let (w, h) = if *width > 100 {
                    let h = (*height as f32 * (100.0 / *width as f32)).round() as u16;
                    (100, h)
                } else {
                    (*width, *height)
                };
                let mut runs = Vec::with_capacity(h as usize);
                if w > 0 {
                    for pixel_y in 0..h as i64 {
                        runs.push((pixel_y, 0, w as i64 - 1));
                    }
                }
                (w, h, Cow::Owned(runs))
            }
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                let search_alpha = if alpha_data.width > 100 {
                    alpha_data.resized_cached_100()
                } else {
                    alpha_data
                };
                (
                    search_alpha.width,
                    search_alpha.height,
                    search_alpha.opaque_runs_cached(alpha_threshold),
                )
            }
        }
    }

    pub(crate) fn opaque_runs_cached(&self, alpha_threshold: u8) -> Cow<'_, [(i64, i64, i64)]> {
        if self.width() == 0 {
            return Cow::Borrowed(&[]);
        }
        match self {
            Self::NoAlpha { width, height, .. } => {
                let mut runs = Vec::with_capacity(*height as usize);
                for pixel_y in 0..*height as i64 {
                    runs.push((pixel_y, 0, *width as i64 - 1));
                }
                Cow::Owned(runs)
            }
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                alpha_data.opaque_runs_cached(alpha_threshold)
            }
        }
    }

    /// horizontal runs of pixels with alpha >= alpha_threshold, as
    /// (pixel_y, run_start_x, run_end_x) tuples with inclusive ends, in row
    /// major order
    #[cfg(test)]
    pub(crate) fn opaque_runs(&self, alpha_threshold: u8) -> Vec<(i64, i64, i64)> {
        self.opaque_runs_cached(alpha_threshold).into_owned()
    }
}

#[derive(Debug, Clone)]
pub struct ImageAlphaData {
    data: Box<[u8]>,
    width: u16,
    height: u16,
    /// Lazily cached 100 px wide downscale used by the logo width search.
    resized_100: Arc<OnceLock<Box<ImageAlphaData>>>,
    /// Lazily cached opaque runs for the first queried alpha threshold.
    cached_runs: Arc<OnceLock<(u8, Box<[(i64, i64, i64)]>)>>,
}
impl ImageAlphaData {
    pub fn new(data: Vec<u8>, width: u16, height: u16) -> Self {
        Self {
            data: data.into_boxed_slice(),
            width,
            height,
            resized_100: Arc::new(OnceLock::new()),
            cached_runs: Arc::new(OnceLock::new()),
        }
    }

    pub fn new_from_slice(data: &[u8], width: u16, height: u16) -> Self {
        Self {
            data: Box::from(data),
            width,
            height,
            resized_100: Arc::new(OnceLock::new()),
            cached_runs: Arc::new(OnceLock::new()),
        }
    }

    fn resized_cached_100(&self) -> &ImageAlphaData {
        self.resized_100
            .get_or_init(|| Box::new(self.resized(100)))
            .as_ref()
    }

    fn opaque_runs_cached(&self, alpha_threshold: u8) -> Cow<'_, [(i64, i64, i64)]> {
        let (cached_threshold, runs) = self.cached_runs.get_or_init(|| {
            (
                alpha_threshold,
                self.opaque_runs(alpha_threshold).into_boxed_slice(),
            )
        });
        if *cached_threshold == alpha_threshold {
            Cow::Borrowed(runs)
        } else {
            Cow::Owned(self.opaque_runs(alpha_threshold))
        }
    }

    pub(crate) fn opaque_runs(&self, alpha_threshold: u8) -> Vec<(i64, i64, i64)> {
        if self.width == 0 {
            return Vec::new();
        }
        let width = self.width as usize;
        let mut runs = Vec::with_capacity(self.height as usize);
        if alpha_threshold == 0 {
            for pixel_y in 0..self.height as i64 {
                runs.push((pixel_y, 0, width as i64 - 1));
            }
            return runs;
        }
        for (pixel_y, row) in self.data.chunks_exact(width).enumerate() {
            let mut x = 0usize;
            while x < width {
                // Fast-skip 8-byte runs of fully transparent (0) pixels.
                while x + 8 <= width {
                    let word = u64::from_ne_bytes(row[x..x + 8].try_into().unwrap());
                    if word == 0 {
                        x += 8;
                    } else {
                        break;
                    }
                }
                while x < width && row[x] < alpha_threshold {
                    x += 1;
                }
                if x >= width {
                    break;
                }
                let run_start_x = x;
                x += 1;
                // Fast-skip 8-byte runs of fully opaque (255) pixels.
                while x + 8 <= width {
                    let word = u64::from_ne_bytes(row[x..x + 8].try_into().unwrap());
                    if word == u64::MAX {
                        x += 8;
                    } else {
                        break;
                    }
                }
                while x < width && row[x] >= alpha_threshold {
                    x += 1;
                }
                runs.push((pixel_y as i64, run_start_x as i64, x as i64 - 1));
            }
        }
        runs
    }

    pub fn get_alpha_at(&self, coordinates: XY<u16>) -> u8 {
        let index = coordinates.y() * self.width + coordinates.x();
        // if the index is out of bounds, return 0 for transparent
        if index >= self.data.len() as u16 {
            return 0;
        }
        self.data[index as usize]
    }

    fn get_average_alpha_at_square(&self, coordinates: XY<i32>, size: u16) -> u8 {
        let mut alpha_sum = 0u64;
        for y2 in coordinates.y()..coordinates.y() + size as i32 {
            for x2 in coordinates.x()..coordinates.x() + size as i32 {
                if x2 < 0 || x2 >= self.width as i32 || y2 < 0 || y2 >= self.height as i32 {
                    continue;
                }

                alpha_sum += self.get_alpha_at(XY(x2 as u16, y2 as u16)) as u64;
            }
        }

        let pixel_count = size as u64 * size as u64;

        (alpha_sum / pixel_count) as u8
    }

    fn resized_data(&self, width: u16, height: u16) -> Vec<u8> {
        let src_image = ImageRef::new(
            self.width as u32,
            self.height as u32,
            &self.data,
            fast_image_resize::PixelType::U8,
        )
        .unwrap();
        let mut dst_image = Image::new(
            width as u32,
            height as u32,
            fast_image_resize::PixelType::U8,
        );

        let mut resizer = Resizer::new();
        resizer
            .resize(
                &src_image,
                &mut dst_image,
                Some(
                    &ResizeOptions::new()
                        .resize_alg(fast_image_resize::ResizeAlg::Interpolation(
                            fast_image_resize::FilterType::Bilinear,
                        ))
                        .fit_into_destination(None),
                ),
            )
            .unwrap();

        dst_image.into_vec()
    }

    pub fn resized(&self, width: u16) -> Self {
        let height = (self.height as f32 * (width as f32 / self.width as f32)).round() as u16;
        let data = self.resized_data(width, height);
        Self {
            data: data.into_boxed_slice(),
            width,
            height,
            resized_100: Arc::new(OnceLock::new()),
            cached_runs: Arc::new(OnceLock::new()),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (XY<u16>, u8)> {
        self.data.iter().enumerate().map(|(index, alpha)| {
            let y = index / self.width as usize;
            let x = index % self.width as usize;
            (XY(x as u16, y as u16), *alpha)
        })
    }
}

/// The largest squared integer distance whose f32 square root stays below the
/// given limit, or None when even a distance of zero does not.
///
/// This is an exact replacement for per pixel
/// `((dx * dx + dy * dy) as f32).sqrt() < limit` checks: the mapping from a
/// non negative integer to the f32 square root of its f32 value is monotone
/// non decreasing, so the predicate is downward closed over the integers and
/// has a single threshold, found here by binary search on the same expression.
fn max_squared_distance_below(limit: f32) -> Option<i64> {
    let below = |squared_distance: i64| ((squared_distance as f32).sqrt()) < limit;
    if !below(0) {
        return None;
    }
    let mut within = 0i64;
    let mut beyond = 1i64;
    while below(beyond) {
        within = beyond;
        beyond *= 2;
    }
    while beyond - within > 1 {
        let middle = within + (beyond - within) / 2;
        if below(middle) {
            within = middle;
        } else {
            beyond = middle;
        }
    }
    Some(within)
}

impl ImageData {
    // check if any opaque image pixel is within the given radius of the given point
    // x and y are in the image's coordinate system, (0, 0) is the top left corner of the image
    // radius is the radius in pixels
    // alpha_threshold is the alpha threshold below which the pixel is considered transparent
    //
    // distances are measured from the point (snapped to a half pixel grid) to the
    // nearest edge of each pixel's unit box, so opposite sides of a shape get the
    // same clearance; measuring to the pixel's integer index instead would shift
    // the shape's area half a pixel toward the top left
    pub fn is_opaque_around(&self, x: f32, y: f32, radius: f32, alpha_threshold: u8) -> bool {
        // everything below works in half pixel units: the point rounds to an
        // integer on that grid and pixel boxes keep exact integer edges, so the
        // squared distance comparisons stay exact integer arithmetic
        let Some(max_squared_distance) = max_squared_distance_below(radius * 2.0) else {
            return false;
        };
        let width = self.width() as i64;
        let height = self.height() as i64;
        if width == 0 || height == 0 {
            return false;
        }
        let x = (x * 2.0).round_ties_even() as i64;
        let y = (y * 2.0).round_ties_even() as i64;
        let alpha_data = match self {
            Self::NoAlpha { .. } => None,
            Self::Svg { alpha_data, .. } | Self::WithAlpha { alpha_data, .. } => {
                Some(&alpha_data.data)
            }
        };
        let reach = max_squared_distance.isqrt();
        // pixel row check_y covers [2 * check_y, 2 * check_y + 2] in half pixel
        // units; it is within reach when 2 * check_y <= y + reach and
        // 2 * check_y + 2 >= y - reach
        let from_y = ((y - reach - 1).div_euclid(2)).max(0);
        let to_y = ((y + reach).div_euclid(2)).min(height - 1);
        for check_y in from_y..=to_y {
            let y_offset = (2 * check_y - y).max(y - (2 * check_y + 2)).max(0);
            let remaining = max_squared_distance - y_offset * y_offset;
            if remaining < 0 {
                continue;
            }
            let max_x_offset = remaining.isqrt();
            let from_x = ((x - max_x_offset - 1).div_euclid(2)).max(0);
            let to_x = ((x + max_x_offset).div_euclid(2)).min(width - 1);
            if from_x > to_x {
                continue;
            }
            // pixels without alpha data are fully opaque, and a zero threshold
            // accepts any alpha value, so any pixel in range is a hit
            let Some(alpha_data) = alpha_data else {
                return true;
            };
            if alpha_threshold == 0 {
                return true;
            }
            let row_start = (check_y * width) as usize;
            let start = row_start + from_x as usize;
            let end = (row_start + to_x as usize + 1).min(alpha_data.len());
            if start < end
                && alpha_data[start..end]
                    .iter()
                    .any(|&alpha| alpha >= alpha_threshold)
            {
                return true;
            }
        }

        false
    }
}

/// Reusable scratch buffers for `PixelCanvas::get_pixels_blocked_by_image_into`
/// across the binary-search probes in `search_max_image_width`.
pub(crate) struct BlockedPixelsScratch {
    module_centers_x: Vec<i64>,
    module_centers_y: Vec<i64>,
    blocked_bits: Vec<u64>,
}

impl BlockedPixelsScratch {
    pub(crate) fn new() -> Self {
        Self {
            module_centers_x: Vec::new(),
            module_centers_y: Vec::new(),
            blocked_bits: Vec::new(),
        }
    }
}

/// Exact integer square root for non-negative `n`, using hardware `f64::sqrt`
/// where IEEE-754 double precision is mathematically exact for `floor(sqrt(n))`
/// (all `0 <= n < 2^50`).
#[inline(always)]
fn fast_isqrt(n: i64) -> i64 {
    if n < (1i64 << 50) {
        (n as f64).sqrt() as i64
    } else {
        n.isqrt()
    }
}

/// Exact replacement for `centers.partition_point(|&c| c < target)` using the
/// known linear spacing `centers[i] ~= base + i * step` for an O(1) estimate
/// followed by exact boundary adjustment.
#[inline(always)]
fn linear_partition_lt(centers: &[i64], target: i64, base: f32, inv_step: f32) -> usize {
    let len = centers.len();
    let est = (target as f32 - base) * inv_step;
    let mut idx = if est <= 0.0 {
        0
    } else if est >= len as f32 {
        len
    } else {
        est as usize
    };
    while idx > 0 && centers[idx - 1] >= target {
        idx -= 1;
    }
    while idx < len && centers[idx] < target {
        idx += 1;
    }
    idx
}

/// Exact replacement for `centers.partition_point(|&c| c <= target)`.
#[inline(always)]
fn linear_partition_le(centers: &[i64], target: i64, base: f32, inv_step: f32) -> usize {
    let len = centers.len();
    let est = (target as f32 - base) * inv_step;
    let mut idx = if est <= 0.0 {
        0
    } else if est >= len as f32 {
        len
    } else {
        est as usize
    };
    while idx > 0 && centers[idx - 1] > target {
        idx -= 1;
    }
    while idx < len && centers[idx] <= target {
        idx += 1;
    }
    idx
}

impl PixelCanvas {
    /// draw a low resolution image to the canvas
    /// for every module that has half or more of its image pixels being opaque, set the module to black
    pub fn draw_image(&mut self, image_data: &ImageData, resized_width: f32) {
        let resized_height =
            image_data.height() as f32 * (resized_width / image_data.width() as f32);
        let draw_module_width = resized_width.round_up_to_odd() as u8;
        let draw_module_height = resized_height.round_up_to_odd() as u8;
        let draw_module_x = (self.size() - draw_module_width) / 2;
        let draw_module_y = (self.size() - draw_module_height) / 2;

        let image_offset_x = (self.size() as f32 - resized_width) / 2.0;
        let image_offset_y = (self.size() as f32 - resized_height) / 2.0;

        // the multiplier is the ratio of the image width to the resized width
        // so we can multiply the qr code pixel coordinates by the multiplier to get the image pixel coordinates
        let multiplier = image_data.width() as f32 / resized_width;

        let image_square_size = 1 * multiplier as u16;

        for y in draw_module_y..draw_module_y + draw_module_height {
            for x in draw_module_x..draw_module_x + draw_module_width {
                let image_x = (x as f32 - image_offset_x) * multiplier;
                let image_y = (y as f32 - image_offset_y) * multiplier;
                if image_data.get_average_alpha_at_square(
                    XY(image_x as i32, image_y as i32),
                    image_square_size,
                ) > 64
                {
                    self.set_pixel_value(RowCol(y, x), true);
                }
            }
        }
    }

    /// returns the pixels on canvas that are blocked by the image, sorted by
    /// row then column
    pub fn get_pixels_blocked_by_image(
        &self,
        image_data: &ImageData,
        resized_width: f32,
        margin_modules: f32,
        alpha_threshold: u8,
    ) -> Vec<XY<u8>> {
        let opaque_runs = image_data.opaque_runs_cached(alpha_threshold);
        self.get_pixels_blocked_by_image_with_runs(
            image_data,
            resized_width,
            margin_modules,
            &opaque_runs,
        )
    }

    /// same as [`Self::get_pixels_blocked_by_image`], but with the opaque
    /// runs precomputed by [`ImageData::opaque_runs`] so callers probing many
    /// widths of one image scan its alpha data only once; the runs must come
    /// from this same `image_data` at the caller's alpha threshold, since
    /// runs for other geometry silently mark the wrong modules
    pub(crate) fn get_pixels_blocked_by_image_with_runs(
        &self,
        image_data: &ImageData,
        resized_width: f32,
        margin_modules: f32,
        opaque_runs: &[(i64, i64, i64)],
    ) -> Vec<XY<u8>> {
        let mut scratch = BlockedPixelsScratch::new();
        let mut blocked_modules = Vec::new();
        self.get_pixels_blocked_by_image_into(
            image_data.width(),
            image_data.height(),
            resized_width,
            margin_modules,
            opaque_runs,
            &mut scratch,
            &mut blocked_modules,
        );
        blocked_modules
    }

    pub(crate) fn get_pixels_blocked_by_image_into(
        &self,
        image_width: u16,
        image_height: u16,
        resized_width: f32,
        margin_modules: f32,
        opaque_runs: &[(i64, i64, i64)],
        scratch: &mut BlockedPixelsScratch,
        blocked_modules: &mut Vec<XY<u8>>,
    ) {
        blocked_modules.clear();
        debug_assert!(
            opaque_runs
                .iter()
                .all(|&(pixel_y, run_start_x, run_end_x)| {
                    0 <= pixel_y
                        && pixel_y < image_height as i64
                        && 0 <= run_start_x
                        && run_start_x <= run_end_x
                        && run_end_x < image_width as i64
                }),
            "opaque runs out of bounds for the image, computed from other \
             geometry?",
        );
        let resized_height = image_height as f32 * (resized_width / image_width as f32);

        // the number of modules in the middle of the image we should bother checking
        let check_module_width = ((resized_width + 2.0 * (0.5 + margin_modules)).round_up_to_odd()
            as u8)
            .min(self.size());
        let check_module_height =
            ((resized_height + 2.0 * (0.5 + margin_modules)).round_up_to_odd() as u8)
                .min(self.size());
        let check_module_x = (self.size() - check_module_width) / 2;
        let check_module_y = (self.size() - check_module_height) / 2;

        // the multiplier is the ratio of the image width to the resized width
        // so we can multiply the qr code pixel coordinates by the multiplier to get the image pixel coordinates
        let multiplier = image_width as f32 / resized_width;
        let image_offset_x = (self.size() as f32 - resized_width) / 2.0;
        let image_offset_y = (self.size() as f32 - resized_height) / 2.0;

        let margin_pixels = (0.51 + margin_modules) * multiplier;

        let Some(max_squared_distance) = max_squared_distance_below(margin_pixels * 2.0) else {
            return;
        };
        let reach = max_squared_distance.isqrt();

        let words_per_row = (check_module_width as usize).div_ceil(64);
        if words_per_row == 0 {
            return;
        }

        // module centers on the image coordinate system in half pixel units,
        // with the same rounding as the per module search; the +0.5 is to get
        // the center of the module
        // every step of the computation is monotone, so both lists are sorted
        let step = multiplier * 2.0;
        let inv_step = 1.0 / step;
        let base_x = (check_module_x as f32 - image_offset_x + 0.5) * step;

        scratch.module_centers_x.clear();
        scratch
            .module_centers_x
            .extend(
                (check_module_x..check_module_x + check_module_width).map(|module_x| {
                    ((module_x as f32 - image_offset_x + 0.5) * multiplier * 2.0).round_ties_even()
                        as i64
                }),
            );
        scratch.module_centers_y.clear();
        scratch.module_centers_y.extend(
            (check_module_y..check_module_y + check_module_height).map(|module_y| {
                ((module_y as f32 - image_offset_y + 0.5) * multiplier * 2.0).round_ties_even()
                    as i64
            }),
        );

        let bits_len = words_per_row * check_module_height as usize;
        scratch.blocked_bits.clear();
        scratch.blocked_bits.resize(bits_len, 0);

        let centers_x = &scratch.module_centers_x;
        let centers_y = &scratch.module_centers_y;
        let num_rows = centers_y.len();

        // Opaque runs are in row-major order (pixel_y ascending), so group runs
        // by pixel_y to advance [first_row, last_row) monotonically and compute
        // each affected module row's y_offset and isqrt once across all runs on
        // that image row.
        let mut run_idx = 0usize;
        let mut first_row = 0usize;
        let mut last_row = 0usize;
        while run_idx < opaque_runs.len() {
            let pixel_y = opaque_runs[run_idx].0;
            let group_start = run_idx;
            run_idx += 1;
            while run_idx < opaque_runs.len() && opaque_runs[run_idx].0 == pixel_y {
                run_idx += 1;
            }

            let y_lo = 2 * pixel_y - reach;
            let y_hi = 2 * pixel_y + 2 + reach;
            while first_row < num_rows && centers_y[first_row] < y_lo {
                first_row += 1;
            }
            if last_row < first_row {
                last_row = first_row;
            }
            while last_row < num_rows && centers_y[last_row] <= y_hi {
                last_row += 1;
            }
            if first_row == last_row {
                continue;
            }

            let row_runs = &opaque_runs[group_start..run_idx];
            for row_index in first_row..last_row {
                let center_y = centers_y[row_index];
                let y_offset = (2 * pixel_y - center_y)
                    .max(center_y - (2 * pixel_y + 2))
                    .max(0);
                let max_x_offset = if y_offset == 0 {
                    reach
                } else {
                    fast_isqrt(max_squared_distance - y_offset * y_offset)
                };
                let row_bits = &mut scratch.blocked_bits
                    [row_index * words_per_row..(row_index + 1) * words_per_row];
                for &(_, run_start_x, run_end_x) in row_runs {
                    let first_col = linear_partition_lt(
                        centers_x,
                        2 * run_start_x - max_x_offset,
                        base_x,
                        inv_step,
                    );
                    let last_col = linear_partition_le(
                        centers_x,
                        2 * run_end_x + 2 + max_x_offset,
                        base_x,
                        inv_step,
                    );
                    if words_per_row == 1 {
                        if first_col < last_col {
                            let count = last_col - first_col;
                            row_bits[0] |= (u64::MAX >> (64 - count)) << first_col;
                        }
                    } else {
                        let mut col = first_col;
                        while col < last_col {
                            let bit = col & 63;
                            let count = (64 - bit).min(last_col - col);
                            row_bits[col >> 6] |= (u64::MAX >> (64 - count)) << bit;
                            col += count;
                        }
                    }
                }
            }
        }

        for row_index in 0..check_module_height as usize {
            for word_index in 0..words_per_row {
                let mut word = scratch.blocked_bits[row_index * words_per_row + word_index];
                while word != 0 {
                    let col = word_index * 64 + word.trailing_zeros() as usize;
                    word &= word - 1;
                    blocked_modules.push(XY(
                        check_module_x + col as u8,
                        check_module_y + row_index as u8,
                    ));
                }
            }
        }
    }

    pub fn remove_pixels(&mut self, pixels: &[XY<u8>]) {
        for xy in pixels {
            self.set_pixel_value(xy.to_row_col(), false);
        }
    }

    pub fn remove_pixels_blocked_by_image(
        &mut self,
        image_data: &ImageData,
        resized_width: f32,
        margin_modules: f32,
        alpha_threshold: u8,
    ) {
        let pixels = self.get_pixels_blocked_by_image(
            image_data,
            resized_width,
            margin_modules,
            alpha_threshold,
        );
        self.remove_pixels(&pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn get_pixels_blocked_by_image_reference(
        canvas: &PixelCanvas,
        image_data: &ImageData,
        resized_width: f32,
        margin_modules: f32,
        alpha_threshold: u8,
    ) -> HashSet<XY<u8>> {
        let resized_height =
            image_data.height() as f32 * (resized_width / image_data.width() as f32);
        let check_module_width = ((resized_width + 2.0 * (0.5 + margin_modules)).round_up_to_odd()
            as u8)
            .min(canvas.size());
        let check_module_height =
            ((resized_height + 2.0 * (0.5 + margin_modules)).round_up_to_odd() as u8)
                .min(canvas.size());
        let check_module_x = (canvas.size() - check_module_width) / 2;
        let check_module_y = (canvas.size() - check_module_height) / 2;
        let multiplier = image_data.width() as f32 / resized_width;
        let image_offset_x = (canvas.size() as f32 - resized_width) / 2.0;
        let image_offset_y = (canvas.size() as f32 - resized_height) / 2.0;
        let margin_pixels = (0.51 + margin_modules) * multiplier;
        let mut blocked_modules = HashSet::new();

        // half pixel units: the pixel at index (image_x, image_y) covers the box
        // [2 * image_x, 2 * image_x + 2] x [2 * image_y, 2 * image_y + 2], and
        // the module center rounds to an integer on the same grid
        for (XY(image_x, image_y), alpha) in image_data.iter() {
            if alpha < alpha_threshold {
                continue;
            }
            for module_y in check_module_y..check_module_y + check_module_height {
                for module_x in check_module_x..check_module_x + check_module_width {
                    let module_half_x =
                        ((module_x as f32 - image_offset_x + 0.5) * multiplier * 2.0)
                            .round_ties_even() as i64;
                    let module_half_y =
                        ((module_y as f32 - image_offset_y + 0.5) * multiplier * 2.0)
                            .round_ties_even() as i64;
                    let x_distance = (2 * image_x as i64 - module_half_x)
                        .max(module_half_x - (2 * image_x as i64 + 2))
                        .max(0);
                    let y_distance = (2 * image_y as i64 - module_half_y)
                        .max(module_half_y - (2 * image_y as i64 + 2))
                        .max(0);
                    let distance = ((x_distance.pow(2) + y_distance.pow(2)) as f32).sqrt();
                    if distance < margin_pixels * 2.0 {
                        blocked_modules.insert(XY(module_x, module_y));
                    }
                }
            }
        }

        blocked_modules
    }

    fn is_opaque_around_reference(
        image_data: &ImageData,
        x: f32,
        y: f32,
        radius: f32,
        alpha_threshold: u8,
    ) -> bool {
        let half_x = (x * 2.0).round_ties_even() as i64;
        let half_y = (y * 2.0).round_ties_even() as i64;
        for check_y in 0..image_data.height() {
            for check_x in 0..image_data.width() {
                let x_distance = (2 * check_x as i64 - half_x)
                    .max(half_x - (2 * check_x as i64 + 2))
                    .max(0);
                let y_distance = (2 * check_y as i64 - half_y)
                    .max(half_y - (2 * check_y as i64 + 2))
                    .max(0);
                let distance = ((x_distance.pow(2) + y_distance.pow(2)) as f32).sqrt();
                if distance >= radius * 2.0 {
                    continue;
                }
                let alpha = image_data.get_alpha_at(XY(check_x, check_y));
                if alpha >= alpha_threshold {
                    return true;
                }
            }
        }

        false
    }

    #[test]
    fn opaque_around_matches_reference_search() {
        let alpha_data = [
            0, 1, 64, 128, 255, 255, 128, 64, 1, 0, 32, 96, 160, 224, 32, 0, 255, 0, 255, 0,
        ];
        let with_alpha = ImageData::new("fixture", Some(&alpha_data), 5, 4);
        let no_alpha = ImageData::new("fixture", None, 5, 4);

        for image_data in [&with_alpha, &no_alpha] {
            for x_step in -12..32 {
                for y_step in -12..28 {
                    let x = x_step as f32 * 0.25;
                    let y = y_step as f32 * 0.25;
                    for radius in [0.0, 0.5, 1.0, 2.0, 3.7, 6.0, 20.0] {
                        for alpha_threshold in [0, 1, 100, 255] {
                            assert_eq!(
                                image_data.is_opaque_around(x, y, radius, alpha_threshold),
                                is_opaque_around_reference(
                                    image_data,
                                    x,
                                    y,
                                    radius,
                                    alpha_threshold
                                ),
                                "x={x} y={y} radius={radius} alpha_threshold={alpha_threshold}",
                            );
                        }
                    }
                }
            }
        }
    }

    fn point_in_star(x: f32, y: f32, vertices: &[(f32, f32)]) -> bool {
        // even-odd rule
        let mut inside = false;
        for i in 0..vertices.len() {
            let (x1, y1) = vertices[i];
            let (x2, y2) = vertices[(i + 1) % vertices.len()];
            if ((y1 > y) != (y2 > y)) && (x < (x2 - x1) * (y - y1) / (y2 - y1) + x1) {
                inside = !inside;
            }
        }
        inside
    }

    /// A supersampled five point star with exact mirror symmetry across the
    /// vertical centerline of the bitmap.
    fn star_alpha(size: usize) -> Vec<u8> {
        let center = size as f32 / 2.0;
        let outer_radius = size as f32 * 0.48;
        let inner_radius = size as f32 * 0.20;
        let mut vertices = Vec::new();
        for point in 0..5 {
            let outer_angle = (-90.0f32 + point as f32 * 72.0).to_radians();
            let inner_angle = (-90.0f32 + 36.0 + point as f32 * 72.0).to_radians();
            vertices.push((
                center + outer_radius * outer_angle.cos(),
                center + outer_radius * outer_angle.sin(),
            ));
            vertices.push((
                center + inner_radius * inner_angle.cos(),
                center + inner_radius * inner_angle.sin(),
            ));
        }

        let supersample = 4usize;
        let mut alpha = vec![0u8; size * size];
        for y in 0..size {
            for x in 0..size / 2 + 1 {
                let mut hits = 0usize;
                for sub_y in 0..supersample {
                    for sub_x in 0..supersample {
                        let sample_x = x as f32 + (sub_x as f32 + 0.5) / supersample as f32;
                        let sample_y = y as f32 + (sub_y as f32 + 0.5) / supersample as f32;
                        if point_in_star(sample_x, sample_y, &vertices) {
                            hits += 1;
                        }
                    }
                }
                let value = (hits * 255 / (supersample * supersample)) as u8;
                alpha[y * size + x] = value;
                alpha[y * size + (size - 1 - x)] = value;
            }
        }
        alpha
    }

    /// A mirror symmetric image must block a mirror symmetric set of modules;
    /// this used to fail because distances were measured to each pixel's top
    /// left corner, which gave the right side of the image one pixel less
    /// clearance than the left side.
    #[test]
    fn symmetric_image_blocks_symmetrically() {
        let image_size = 100usize;
        let alpha = star_alpha(image_size);
        let transposed_alpha = (0..alpha.len())
            .map(|index| alpha[(index % image_size) * image_size + index / image_size])
            .collect::<Vec<_>>();

        for (canvas_size, resized_width, margin_modules, alpha_threshold) in [
            (65u8, 20.0f32, 2.0f32, 255u8),
            (65, 23.7, 3.25, 128),
            (65, 28.0, 0.0, 255),
            // the built in star demo at max version and max image size
            (177, 124.42782, 2.655, 255),
        ] {
            let canvas = PixelCanvas::new(canvas_size);
            // the star is left right symmetric, its transpose is top bottom
            // symmetric
            for (alpha, mirror_horizontally) in [(&alpha, true), (&transposed_alpha, false)] {
                let image_data =
                    ImageData::new("star", Some(alpha), image_size as u16, image_size as u16);
                let blocked = canvas
                    .get_pixels_blocked_by_image(
                        &image_data,
                        resized_width,
                        margin_modules,
                        alpha_threshold,
                    )
                    .into_iter()
                    .collect::<HashSet<_>>();
                for xy in &blocked {
                    let mirrored = if mirror_horizontally {
                        XY(canvas_size - 1 - xy.x(), xy.y())
                    } else {
                        XY(xy.x(), canvas_size - 1 - xy.y())
                    };
                    assert!(
                        blocked.contains(&mirrored),
                        "blocked module {:?} has no blocked mirror (canvas_size={canvas_size} \
                         resized_width={resized_width} margin_modules={margin_modules} \
                         alpha_threshold={alpha_threshold})",
                        xy,
                    );
                }
            }
        }
    }

    #[test]
    fn blocked_image_pixels_match_reference_search() {
        let alpha_data = [
            0, 1, 64, 128, 255, 255, 128, 64, 1, 0, 32, 96, 160, 224, 32, 0, 255, 0, 255, 0,
        ];
        let image_data = ImageData::new("fixture", Some(&alpha_data), 5, 4);
        let canvas = PixelCanvas::new(21);

        for resized_width in [1.0, 5.5, 12.25] {
            for margin_modules in [0.0, 1.0, 2.5] {
                for alpha_threshold in [0, 1, 100, 255] {
                    let blocked = canvas.get_pixels_blocked_by_image(
                        &image_data,
                        resized_width,
                        margin_modules,
                        alpha_threshold,
                    );
                    let mut sorted_blocked = blocked.clone();
                    sorted_blocked.sort_by_key(|xy| (xy.y(), xy.x()));
                    assert_eq!(blocked, sorted_blocked, "output must stay sorted");
                    assert_eq!(
                        blocked.into_iter().collect::<HashSet<_>>(),
                        get_pixels_blocked_by_image_reference(
                            &canvas,
                            &image_data,
                            resized_width,
                            margin_modules,
                            alpha_threshold,
                        ),
                    );
                }
            }
        }
    }

    #[test]
    fn opaque_runs_of_zero_width_images_are_empty() {
        for image_data in [
            ImageData::new("empty", Some(&[]), 0, 0),
            ImageData::new_svg("<svg/>", &[], 0, 3),
            ImageData::new("no-alpha", None, 0, 3),
        ] {
            assert!(image_data.opaque_runs(128).is_empty());
        }
    }
}
