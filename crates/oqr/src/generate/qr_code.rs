use crate::generate::{
    bit_buffer::{BitBufferLike, FixedSizeBitBuffer},
    bit_matrix::BitMatrix,
    canvas::{
        ColoringStyle, CornerRadius, Direction2, DirectionMask, GridPolygonBuilder, Pixel,
        PixelCanvas, Rectangle, ShapeCanvas, ShapeType, Vertex, color::Color,
    },
    data_mode::CharacterCountIndicatorBitLengthVersionRange,
    eci::CHARSETS,
    error_correction::ErrorCorrectionLevel,
    format_info::{format_info_coordinates, format_info_encoded_bits},
    image_data::{BlockedPixelsScratch, ImageData},
    input::{
        EncodingOptions, Fnc1, GenerateQrCodeInput, InputData, KanjiMode, Segmentation,
        StructuredAppend,
    },
    mask::{MASK_PATTERN_TABLE, MaskPattern},
    segment::{ByteCharset, DATA_TOO_LARGE, HumanReadableSegment, Segments, TextEncoding},
    source::{SourceExternal, SourceInternal},
    url::with_uppercase_host,
    utils::{RowCol, XY, to_precision::ToPrecision},
    version::Version,
};
use serde::{Deserialize, Serialize};
use std::{cell::LazyCell, hash::Hash};
use strum::{IntoEnumIterator, VariantArray};
use strum_macros::VariantArray;
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct QrCode {
    version: Version,
    error_correction_level: ErrorCorrectionLevel,
    mask_pattern: MaskPattern,
    segments: Vec<HumanReadableSegment>,
    // pixels_canvas: PixelCanvas,
    svg: String,
    /// number of modules in the qr code
    qr_size: u8,
    /// size of the svg in pixels
    svg_size: f32,
    #[cfg_attr(
        feature = "wasm",
        tsify(type = "[Extract<SourceExternal, string> | `segment_${number}`, number][]")
    )]
    statistics: Vec<(String, u16)>,

    rects: ResultRects,

    /// The symbol itself, before any module makes way for an image.
    #[serde(skip)]
    #[cfg_attr(feature = "wasm", tsify(skip))]
    modules: BitMatrix,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ResultRects {
    qr_code_size: u8,
    svg_size: f32,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    background: Option<ResultSquare>,
    finder_inner: Vec<ResultSquare>,
    finder_outer: Vec<ResultSquare>,
    alignment_inner: Vec<ResultSquare>,
    alignment_outer: Vec<ResultSquare>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    alignment_center_inner: Option<ResultSquare>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    alignment_center_outer: Option<ResultSquare>,
    modules: Vec<ResultSquare>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    fillets: Option<Vec<ResultFillet>>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    image: Option<ResultImage>,
}
impl ResultRects {
    pub fn new(qr_code_size: u8, svg_size: f32) -> Self {
        Self {
            qr_code_size,
            svg_size,
            background: None,
            finder_inner: Vec::new(),
            finder_outer: Vec::new(),
            alignment_inner: Vec::new(),
            alignment_outer: Vec::new(),
            alignment_center_inner: None,
            alignment_center_outer: None,
            modules: Vec::new(),
            fillets: None,
            image: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ResultImage {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}
impl ResultImage {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ResultSquare {
    x: f32,
    y: f32,
    size: f32,
    corner_radius: CornerRadius,
    color: Color,
    coloring_style: ColoringStyle,
    rotation: i8,
}
impl ResultSquare {
    pub fn new(
        x: f32,
        y: f32,
        size: f32,
        corner_radius: CornerRadius,
        color: Color,
        coloring_style: ColoringStyle,
        rotation: i8,
    ) -> Self {
        Self {
            x,
            y,
            size,
            corner_radius,
            color,
            coloring_style,
            rotation,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub enum ResultFilletCorner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ResultFillet {
    x: f32,
    y: f32,
    corner: ResultFilletCorner,
    radius: f32,
    color: Color,
}
impl ResultFillet {
    pub fn new(x: f32, y: f32, corner: ResultFilletCorner, radius: f32, color: Color) -> Self {
        Self {
            x,
            y,
            corner,
            radius,
            color,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ShapeStylingInput {
    color: Color,
    top_left_radius: f32,
    top_right_radius: f32,
    bottom_right_radius: f32,
    bottom_left_radius: f32,
}
impl ShapeStylingInput {
    pub fn new(
        color: Color,
        top_left_radius: f32,
        top_right_radius: f32,
        bottom_right_radius: f32,
        bottom_left_radius: f32,
    ) -> Self {
        Self {
            color,
            top_left_radius: top_left_radius.to_precision(6),
            top_right_radius: top_right_radius.to_precision(6),
            bottom_right_radius: bottom_right_radius.to_precision(6),
            bottom_left_radius: bottom_left_radius.to_precision(6),
        }
    }

    pub fn corner_radius(&self) -> CornerRadius {
        CornerRadius::new(
            self.top_left_radius,
            self.top_right_radius,
            self.bottom_right_radius,
            self.bottom_left_radius,
        )
    }

    pub fn is_all_zero(&self) -> bool {
        self.top_left_radius == 0.0
            && self.top_right_radius == 0.0
            && self.bottom_right_radius == 0.0
            && self.bottom_left_radius == 0.0
    }
}

/// The fields of a `ShapeStylingInput` to change. A field left out keeps
/// the value of the style being changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct ShapeStylingOverrides {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub color: Option<Color>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_left_radius: Option<f32>,
}

impl ShapeStylingInput {
    /// This styling with the fields `overrides` names replaced.
    pub fn with(&self, overrides: &ShapeStylingOverrides) -> Self {
        Self::new(
            overrides
                .color
                .clone()
                .unwrap_or_else(|| self.color.clone()),
            overrides.top_left_radius.unwrap_or(self.top_left_radius),
            overrides.top_right_radius.unwrap_or(self.top_right_radius),
            overrides
                .bottom_right_radius
                .unwrap_or(self.bottom_right_radius),
            overrides
                .bottom_left_radius
                .unwrap_or(self.bottom_left_radius),
        )
    }
}

/// The fields of a `ShapeStylingInputWithRotation` to change. A field left
/// out keeps the value of the style being changed.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[serde(rename_all = "camelCase", default)]
pub struct ShapeStylingWithRotationOverrides {
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub color: Option<Color>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub top_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_right_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub bottom_left_radius: Option<f32>,
    #[cfg_attr(feature = "wasm", tsify(optional))]
    pub rotate: Option<bool>,
}

impl ShapeStylingInputWithRotation {
    /// This styling with the fields `overrides` names replaced.
    pub fn with(&self, overrides: &ShapeStylingWithRotationOverrides) -> Self {
        Self::new(
            overrides
                .color
                .clone()
                .unwrap_or_else(|| self.color.clone()),
            overrides.top_left_radius.unwrap_or(self.top_left_radius),
            overrides.top_right_radius.unwrap_or(self.top_right_radius),
            overrides
                .bottom_right_radius
                .unwrap_or(self.bottom_right_radius),
            overrides
                .bottom_left_radius
                .unwrap_or(self.bottom_left_radius),
            overrides.rotate.unwrap_or(self.rotate),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ShapeStylingInputWithRotation {
    color: Color,
    top_left_radius: f32,
    top_right_radius: f32,
    bottom_right_radius: f32,
    bottom_left_radius: f32,
    // whether to rotate the shape according to their position
    rotate: bool,
}
impl ShapeStylingInputWithRotation {
    pub fn new(
        color: Color,
        top_left_radius: f32,
        top_right_radius: f32,
        bottom_right_radius: f32,
        bottom_left_radius: f32,
        rotate: bool,
    ) -> Self {
        Self {
            color,
            top_left_radius: top_left_radius.to_precision(6),
            top_right_radius: top_right_radius.to_precision(6),
            bottom_right_radius: bottom_right_radius.to_precision(6),
            bottom_left_radius: bottom_left_radius.to_precision(6),
            rotate,
        }
    }

    pub fn corner_radius(&self, rotation_quarter: i8) -> CornerRadius {
        CornerRadius::new(
            self.top_left_radius,
            self.top_right_radius,
            self.bottom_right_radius,
            self.bottom_left_radius,
        )
        .to_rotated(rotation_quarter)
    }

    pub fn is_all_zero(&self) -> bool {
        self.top_left_radius == 0.0
            && self.top_right_radius == 0.0
            && self.bottom_right_radius == 0.0
            && self.bottom_left_radius == 0.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct ImageConfig {
    /// the percentage of the qr code size (without background)
    /// e.g. 0.5 means 50% of the qr code size
    max_image_size: f32,
    /// the percentage of the qr code size (without background) to add as margin to the image
    /// e.g. 0.1 means 10% of the qr code size
    image_margin: f32,
    /// when set, try exactly this width (as a fraction of the qr code size)
    /// before searching; a probe already found it scannable, so this usually
    /// skips the whole width search
    #[serde(default)]
    #[cfg_attr(feature = "wasm", tsify(optional))]
    fixed_image_width: Option<f32>,
}

impl ImageConfig {
    /// Room for an image at most `max_image_size` wide with `image_margin`
    /// of clear space around it, both as fractions of the code's width
    /// without its background padding.
    pub fn new(max_image_size: f32, image_margin: f32) -> Self {
        Self {
            max_image_size,
            image_margin,
            fixed_image_width: None,
        }
    }
}

struct ImageSearchResult {
    image_width: f32,
    image_margin_pixels: f32,
    image_alpha_threshold: u8,
    mask_pattern: Option<MaskPattern>,
}

#[derive(Debug, Clone, Copy, VariantArray, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "kebab-case")]
pub enum ModuleRectNeighborStyle {
    /// show the modules individually
    Individual,
    /// show the modules as a single shape, with the inside corners rounded
    /// i.e. the rounded corners only show on the outside corners
    CombinedCurved,
    /// show the modules as a single shape, with the inside corners not rounded
    /// i.e. the rounded corners show on all corners
    CombinedFlat,
}

impl QrCode {
    /// Encodes and draws one symbol. `image_data` is only used when the
    /// input asks for an image.
    pub fn new(
        input: &GenerateQrCodeInput,
        image_data: Option<&ImageData>,
    ) -> Result<Self, String> {
        let style = &input.style;
        let background_padding = style.background_padding.to_precision(6);

        let encoding = QrEncoding::new(
            &input.data,
            input.fnc1,
            input.structured_append,
            &input.encoding,
        )?;
        let version = encoding.version;
        let error_correction_level = encoding.error_correction_level;
        let mut pixels_canvas = encoding.unmasked_modules();

        let mut shape_canvas = ShapeCanvas::new();
        let mut result_rects = ResultRects::new(
            version.pixel_size(),
            version.pixel_size() as f32 + background_padding * 2.0,
        );
        Self::add_finder_shapes(
            &mut shape_canvas,
            &mut result_rects,
            &version,
            &style.finder_outer,
            &style.finder_inner,
        );
        Self::add_alignment_shapes(
            &mut shape_canvas,
            &mut result_rects,
            &version,
            &style.alignment_outer,
            &style.alignment_inner,
            &style.alignment_center_outer,
            &style.alignment_center_inner,
        );
        let mask_patterns =
            pixels_canvas.ranked_masks(error_correction_level, input.encoding.mask_pattern);

        let mut mask_pattern = mask_patterns[0];

        let mut image_width = 0.0f32;
        let mut image_margin_pixels = 0.0f32;
        let mut image_alpha_threshold = 0u8;

        if let Some(image_config) = &input.image
            && let Some(image_data) = image_data
        {
            let search_result = Self::search_max_image_width(
                &style.finder_outer,
                style.round_bottom_right,
                error_correction_level,
                &version,
                &pixels_canvas,
                &mask_patterns,
                image_config,
                image_data,
                0.0002,
                true,
            );
            image_width = search_result.image_width;
            image_margin_pixels = search_result.image_margin_pixels;
            image_alpha_threshold = search_result.image_alpha_threshold;

            if image_width > 0.0 {
                mask_pattern = search_result.mask_pattern.unwrap();

                let image_height =
                    image_data.height() as f32 * (image_width / image_data.width() as f32);
                let image_x = (version.pixel_size() as f32 - image_width) / 2.0;
                let image_y = (version.pixel_size() as f32 - image_height) / 2.0;

                shape_canvas.add_image(
                    image_data,
                    XY(image_x, image_y),
                    XY(image_width, image_height),
                );
                shape_canvas
                    .remove_rectangles_blocked_by_image(image_margin_pixels, image_alpha_threshold);
            }
        }

        pixels_canvas.apply_mask_and_format(error_correction_level, mask_pattern);
        let modules = BitMatrix::new(&pixels_canvas);
        if let Some(image_data) = image_data
            && image_width > 0.0
        {
            pixels_canvas.remove_pixels_blocked_by_image(
                image_data,
                image_width,
                image_margin_pixels,
                image_alpha_threshold,
            );

            let image_height =
                image_data.height() as f32 * (image_width / image_data.width() as f32);
            let image_x = (version.pixel_size() as f32 - image_width) / 2.0;
            let image_y = (version.pixel_size() as f32 - image_height) / 2.0;
            result_rects.image.replace(ResultImage::new(
                image_x,
                image_y,
                image_width,
                image_height,
            ));
        }
        if style.round_bottom_right {
            pixels_canvas.round_bottom_right_if_needed(&style.modules, &style.finder_outer);
        }

        let module_corner_radius = style.modules.corner_radius();

        // add data and error correction codewords, format info, terminator,
        // padding, dark module, timing pattern, and version pattern to the shape canvas
        let estimated_dark_modules =
            (pixels_canvas.size() as usize * pixels_canvas.size() as usize) / 2;
        result_rects.modules.reserve(estimated_dark_modules);
        match (
            style.modules_neighbor_style,
            module_corner_radius.is_all_zero(),
        ) {
            (ModuleRectNeighborStyle::Individual, false) => {
                shape_canvas.reserve_rectangles(estimated_dark_modules);
                for (coords, pixel) in pixels_canvas.iter() {
                    if let Some(pixel) = pixel
                        && pixel.value
                    {
                        match pixel.source() {
                            SourceInternal::Segment { .. }
                            | SourceInternal::ErrorCorrection
                            | SourceInternal::Format
                            | SourceInternal::Terminator
                            | SourceInternal::Padding
                            | SourceInternal::DarkModule
                            | SourceInternal::Timing
                            | SourceInternal::Version => {
                                let mut module_corner_radius = module_corner_radius;

                                if coords.y() == pixels_canvas.size() - 1
                                    && coords.x() == pixels_canvas.size() - 1
                                {
                                    let finder_bottom_right_radius = if style.finder_outer.rotate {
                                        style.finder_outer.top_left_radius
                                    } else {
                                        style.finder_outer.bottom_right_radius
                                    };

                                    module_corner_radius = module_corner_radius
                                        .with_bottom_right(finder_bottom_right_radius);
                                }

                                shape_canvas.add_rectangle(
                                    Rectangle::new_square(
                                        coords.to_vertex(),
                                        1.0,
                                        module_corner_radius,
                                        Some(style.modules.color),
                                        ColoringStyle::Fill,
                                    ),
                                    ShapeType::Module,
                                );

                                result_rects.modules.push(ResultSquare::new(
                                    coords.x() as f32,
                                    coords.y() as f32,
                                    1.0,
                                    module_corner_radius,
                                    style.modules.color,
                                    ColoringStyle::Fill,
                                    0,
                                ));
                            }
                            _ => {}
                        }
                    }
                }
            }
            (ModuleRectNeighborStyle::Individual, true)
            | (ModuleRectNeighborStyle::CombinedCurved, _)
            | (ModuleRectNeighborStyle::CombinedFlat, _) => {
                let mut include_alignment_outer = false;
                let mut include_alignment_center_outer = false;

                if module_corner_radius.is_all_zero() {
                    if style.alignment_outer.is_all_zero() && !style.alignment_outer.rotate {
                        shape_canvas.remove_rectangles_types(&[ShapeType::AlignmentOuter]);
                        include_alignment_outer = true;
                    }
                    if style.alignment_center_outer.is_all_zero() {
                        shape_canvas.remove_rectangles_types(&[ShapeType::AlignmentCenterOuter]);
                        include_alignment_center_outer = true;
                    }
                }

                let keep_concave_rounded =
                    style.modules_neighbor_style == ModuleRectNeighborStyle::CombinedCurved;
                let canvas_size = pixels_canvas.size();
                let finder_bottom_right_radius = if style.finder_outer.rotate {
                    style.finder_outer.top_left_radius
                } else {
                    style.finder_outer.bottom_right_radius
                };
                let bottom_right_override = if finder_bottom_right_radius <= 1.0 {
                    Some((
                        (canvas_size - 1, canvas_size - 1),
                        finder_bottom_right_radius,
                    ))
                } else {
                    None
                };

                let pixels = pixels_canvas.pixels();
                let size_usize = canvas_size as usize;
                let mut polygon_builder = GridPolygonBuilder::new();
                let mut component_cells = Vec::<(u8, u8)>::new();

                Self::for_each_continuous_component(
                    &pixels_canvas,
                    include_alignment_outer,
                    include_alignment_center_outer,
                    |component| {
                        component_cells.clear();
                        component_cells.reserve(component.len());
                        for &(coords, occupied_module_direction) in component {
                            let mut cell_corner_radius = module_corner_radius;
                            if let Some(((ov_x, ov_y), ov_r)) = bottom_right_override
                                && coords.x() == ov_x
                                && coords.y() == ov_y
                            {
                                cell_corner_radius = cell_corner_radius.with_bottom_right(ov_r);
                            }
                            component_cells.push((coords.x(), coords.y()));
                            result_rects.modules.push(ResultSquare::new(
                                coords.x() as f32,
                                coords.y() as f32,
                                1.0,
                                cell_corner_radius.zero_directions(occupied_module_direction),
                                style.modules.color,
                                ColoringStyle::Fill,
                                0,
                            ));
                        }

                        let polygon = polygon_builder.build_unit_squares(
                            &component_cells,
                            module_corner_radius,
                            bottom_right_override,
                            Some(style.modules.color),
                            keep_concave_rounded,
                            |wx, wy| {
                                pixels[wy as usize * size_usize + wx as usize]
                                    .is_some_and(|p| !p.value)
                            },
                        );
                        shape_canvas.add_polygon(polygon, ShapeType::Module);
                    },
                );

                if style.modules_neighbor_style == ModuleRectNeighborStyle::CombinedCurved {
                    let mut fillets = Vec::new();
                    let r_tl = module_corner_radius.top_left();
                    let r_tr = module_corner_radius.top_right();
                    let r_br = module_corner_radius.bottom_right();
                    let r_bl = module_corner_radius.bottom_left();
                    for row in 0..size_usize.saturating_sub(1) {
                        let upper = &pixels[row * size_usize..(row + 1) * size_usize];
                        let lower = &pixels[(row + 1) * size_usize..(row + 2) * size_usize];
                        for col in 0..size_usize - 1 {
                            let (Some(p0), Some(p1), Some(p2), Some(p3)) =
                                (upper[col], upper[col + 1], lower[col], lower[col + 1])
                            else {
                                continue;
                            };
                            if !p0.source().is_module()
                                || !p1.source().is_module()
                                || !p2.source().is_module()
                                || !p3.source().is_module()
                            {
                                continue;
                            }
                            match [p0.value, p1.value, p2.value, p3.value] {
                                // [ F T ]
                                // [ T T ]
                                [false, true, true, true] => {
                                    if r_br > 0.0 {
                                        fillets.push(ResultFillet::new(
                                            col as f32,
                                            row as f32,
                                            ResultFilletCorner::BottomRight,
                                            r_br,
                                            style.modules.color,
                                        ));
                                    }
                                }
                                // [ T F ]
                                // [ T T ]
                                [true, false, true, true] => {
                                    if r_bl > 0.0 {
                                        fillets.push(ResultFillet::new(
                                            (col + 1) as f32,
                                            row as f32,
                                            ResultFilletCorner::BottomLeft,
                                            r_bl,
                                            style.modules.color,
                                        ));
                                    }
                                }
                                // [ T T ]
                                // [ F T ]
                                [true, true, false, true] => {
                                    if r_tr > 0.0 {
                                        fillets.push(ResultFillet::new(
                                            col as f32,
                                            (row + 1) as f32,
                                            ResultFilletCorner::TopRight,
                                            r_tr,
                                            style.modules.color,
                                        ));
                                    }
                                }
                                // [ T T ]
                                // [ T F ]
                                [true, true, true, false] => {
                                    if r_tl > 0.0 {
                                        fillets.push(ResultFillet::new(
                                            (col + 1) as f32,
                                            (row + 1) as f32,
                                            ResultFilletCorner::TopLeft,
                                            r_tl,
                                            style.modules.color,
                                        ));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    result_rects.fillets.replace(fillets);
                }
            }
        }

        if input.svg.with_overlay {
            for (coords, pixel) in pixels_canvas.iter() {
                if let Some(pixel) = pixel {
                    shape_canvas.add_overlay_rectangle(
                        Rectangle::new_square(
                            coords.to_vertex(),
                            1.0,
                            CornerRadius::new_all(0.0),
                            None,
                            ColoringStyle::Fill,
                        ),
                        *pixel.source(),
                    );
                }
            }
        }

        if style.background.color != Color::TRANSPARENT {
            shape_canvas.add_background(Rectangle::new_square(
                Vertex::new(-background_padding, -background_padding),
                version.pixel_size() as f32 + 2.0 * background_padding,
                style.background.corner_radius(),
                Some(style.background.color),
                ColoringStyle::Fill,
            ));
            result_rects.background.replace(ResultSquare::new(
                -background_padding,
                -background_padding,
                version.pixel_size() as f32 + 2.0 * background_padding,
                style.background.corner_radius(),
                style.background.color,
                ColoringStyle::Fill,
                0,
            ));
        }

        let svg_string =
            shape_canvas.to_svg_string(input.svg.assume_default_colors, input.svg.minify);

        // counted into flat arrays instead of a hash map, which also makes
        // the order deterministic: fixed sources first, then segments by
        // index
        const COUNTED_SOURCES: [SourceExternal; 10] = [
            SourceExternal::Finder,
            SourceExternal::Timing,
            SourceExternal::Alignment,
            SourceExternal::Version,
            SourceExternal::Format,
            SourceExternal::Terminator,
            SourceExternal::Padding,
            SourceExternal::ErrorCorrection,
            SourceExternal::DarkModule,
            SourceExternal::Image,
        ];
        let mut source_counts = [0u16; COUNTED_SOURCES.len()];
        let mut segment_counts = Vec::<u16>::new();
        for pixel in pixels_canvas.pixels() {
            if let Some(pixel) = pixel {
                match *pixel.source() {
                    SourceInternal::FinderInner
                    | SourceInternal::FinderOuter
                    | SourceInternal::FinderPadding
                    | SourceInternal::FinderMargin => source_counts[0] += 1,
                    SourceInternal::Timing => source_counts[1] += 1,
                    SourceInternal::AlignmentInner
                    | SourceInternal::AlignmentOuter
                    | SourceInternal::AlignmentPadding
                    | SourceInternal::AlignmentCenterInner
                    | SourceInternal::AlignmentCenterOuter
                    | SourceInternal::AlignmentCenterPadding => source_counts[2] += 1,
                    SourceInternal::Version => source_counts[3] += 1,
                    SourceInternal::Format => source_counts[4] += 1,
                    SourceInternal::Terminator => source_counts[5] += 1,
                    SourceInternal::Padding => source_counts[6] += 1,
                    SourceInternal::ErrorCorrection => source_counts[7] += 1,
                    SourceInternal::DarkModule => source_counts[8] += 1,
                    SourceInternal::Image => source_counts[9] += 1,
                    SourceInternal::Segment { index } => {
                        let index = index as usize;
                        if segment_counts.len() <= index {
                            segment_counts.resize(index + 1, 0);
                        }
                        segment_counts[index] += 1;
                    }
                }
            }
        }
        let statistics = COUNTED_SOURCES
            .iter()
            .zip(source_counts)
            .filter(|(_, count)| *count > 0)
            .map(|(source, count)| (source.to_string(), count))
            .chain(
                segment_counts
                    .into_iter()
                    .enumerate()
                    .filter(|(_, count)| *count > 0)
                    .map(|(index, count)| {
                        (
                            SourceExternal::Segment {
                                index: index as u16,
                            }
                            .to_string(),
                            count,
                        )
                    }),
            )
            .collect::<Vec<_>>();

        Ok(Self {
            version,
            error_correction_level,
            mask_pattern,
            segments: encoding.segments.to_human_readable(),
            // pixels_canvas,
            svg: svg_string,
            svg_size: shape_canvas.max_dimension_size(),
            qr_size: version.pixel_size(),
            statistics,
            rects: result_rects,
            modules,
        })
    }
}

pub(crate) struct QrEncoding {
    version: Version,
    error_correction_level: ErrorCorrectionLevel,
    segments: Segments,
}

impl QrEncoding {
    /// Encodes the data as given, unless a rewrite the options allow comes
    /// out better: a web address with its host in upper case,
    /// Byte segments in a charset an ECI declares, or both.
    pub(crate) fn new(
        data: &InputData,
        fnc1: Option<Fnc1>,
        structured_append: Option<StructuredAppend>,
        options: &EncodingOptions,
    ) -> Result<Self, String> {
        let encode = |data: &InputData, byte_charset| {
            Self::encode(data, fnc1, structured_append, options, byte_charset)
        };
        let mut best = encode(data, ByteCharset::Utf8);
        let InputData::Text(text) = data else {
            return best;
        };

        let upper = options
            .auto_capitalize_domain
            .then(|| with_uppercase_host(text))
            .flatten()
            .map(InputData::Text);
        // a charset is worth an ECI only if it holds some character that
        // UTF-8 needs more than one byte for
        let charsets = CHARSETS.iter().filter(|charset| {
            options.auto_eci
                && options.segmentation == Segmentation::Optimal
                && text
                    .chars()
                    .any(|ch| !ch.is_ascii() && charset.encode(ch).is_some())
        });
        // from the fewest changes to the most, so that a tie keeps the
        // symbol closest to what was asked for
        let rewrites = std::iter::once((upper.as_ref(), ByteCharset::Utf8)).chain(
            charsets.flat_map(|charset| {
                [
                    (Some(data), ByteCharset::Eci(charset)),
                    (upper.as_ref(), ByteCharset::Eci(charset)),
                ]
            }),
        );
        for (data, byte_charset) in rewrites {
            if let Some(data) = data
                && let Ok(rewrite) = encode(data, byte_charset)
                && best
                    .as_ref()
                    .map_or(true, |best| rewrite.is_better_than(best))
            {
                best = Ok(rewrite);
            }
        }
        best
    }

    fn encode(
        data: &InputData,
        fnc1: Option<Fnc1>,
        structured_append: Option<StructuredAppend>,
        options: &EncodingOptions,
        byte_charset: ByteCharset,
    ) -> Result<Self, String> {
        let (version, segments) =
            Self::pick_version_and_segments(data, fnc1, structured_append, options, byte_charset)?;
        let error_correction_level = Self::upgrade_error_correction_level(
            &version,
            options.error_correction_level,
            options.auto_upgrade_error_correction_level,
            &segments,
        );
        Ok(Self {
            version,
            error_correction_level,
            segments,
        })
    }

    /// A smaller symbol, or one of the same size that survives more damage.
    fn is_better_than(&self, other: &Self) -> bool {
        self.version < other.version
            || (self.version == other.version
                && self.error_correction_level > other.error_correction_level)
    }

    pub(crate) fn version(&self) -> Version {
        self.version
    }

    /// See `Segments::parity`.
    pub(crate) fn parity(&self) -> u8 {
        self.segments.parity()
    }

    pub(crate) fn into_masked_modules(self) -> PixelCanvas {
        let mut modules = self.unmasked_modules();
        let mask = modules.ranked_masks(self.error_correction_level, None)[0];
        modules.apply_mask_and_format(self.error_correction_level, mask);
        modules
    }

    fn unmasked_modules(&self) -> PixelCanvas {
        let bits = Self::build_interleaved_bit_buffer(
            &self.version,
            &self.error_correction_level,
            &self.segments,
        );
        let mut modules = PixelCanvas::new(self.version.pixel_size());
        modules.add_finder_patterns(&self.version);
        modules.add_alignment_patterns(&self.version);
        modules.add_timing_patterns();
        modules.add_dark_module();
        modules.add_version_info(&self.version);
        modules.set_format_info(&self.error_correction_level, None);
        modules.set_data(&bits);
        modules
    }

    /// Pick the smallest version at or above the minimum version that fits
    /// the data at the given error correction level, along with its segments.
    fn pick_version_and_segments(
        data: &InputData,
        fnc1: Option<Fnc1>,
        structured_append: Option<StructuredAppend>,
        options: &EncodingOptions,
        byte_charset: ByteCharset,
    ) -> Result<(Version, Segments), String> {
        let error_correction_level = &options.error_correction_level;
        let min_possible_bits = Segments::min_bit_len(data);

        // segments are laid out once per range of versions that share
        // character count indicator widths
        for version_range in CharacterCountIndicatorBitLengthVersionRange::iter() {
            let versions = version_range.versions();
            let max_version = *versions.last().unwrap();
            if max_version < options.min_version
                || (max_version.data_bit_capacity(error_correction_level) as usize)
                    < min_possible_bits
            {
                continue;
            }

            let segments = Segments::new(
                data,
                fnc1,
                structured_append,
                options.segmentation,
                TextEncoding {
                    kanji: options.kanji_mode == KanjiMode::Auto,
                    byte_charset,
                },
                version_range,
            )?;
            let encoded_bit_len = segments.encoded_bit_len();
            let fitting_version = versions.iter().find(|version| {
                **version >= options.min_version
                    && version.data_bit_capacity(error_correction_level) as usize >= encoded_bit_len
            });
            if let Some(&version) = fitting_version {
                return Ok((version, segments));
            }
        }

        Err(DATA_TOO_LARGE.to_string())
    }

    /// Upgrade the error correction level as far as the version's capacity
    /// allows, when auto upgrading is enabled.
    fn upgrade_error_correction_level(
        version: &Version,
        error_correction_level: ErrorCorrectionLevel,
        auto_upgrade_error_correction_level: bool,
        segments: &Segments,
    ) -> ErrorCorrectionLevel {
        let mut error_correction_level = error_correction_level;
        if auto_upgrade_error_correction_level {
            for try_error_correction_level in ErrorCorrectionLevel::iter() {
                if try_error_correction_level <= error_correction_level {
                    continue;
                }

                let bit_capacity = version.data_bit_capacity(&try_error_correction_level);
                if bit_capacity as usize >= segments.encoded_bit_len() {
                    error_correction_level = try_error_correction_level;
                } else {
                    break;
                }
            }
        }
        error_correction_level
    }

    /// Encode the segments, split them into blocks, compute error correction
    /// bytes, and interleave everything into the final bit buffer.
    fn build_interleaved_bit_buffer(
        version: &Version,
        error_correction_level: &ErrorCorrectionLevel,
        segments: &Segments,
    ) -> FixedSizeBitBuffer {
        let mut data_bit_buffer =
            FixedSizeBitBuffer::new_with_size(version.data_bit_capacity(error_correction_level));
        segments.write_to_bit_buffer(&mut data_bit_buffer);
        data_bit_buffer.add_terminator_and_padding();

        // divide the data into blocks
        let mut curr_index: usize = 0;
        let blocks = error_correction_level
            .codewords_in_blocks(version)
            .iter()
            .map(|codeword_count| {
                let block =
                    &data_bit_buffer.buffer()[curr_index..curr_index + *codeword_count as usize];
                let sources = &data_bit_buffer.sources()
                    [curr_index * 8..(curr_index + *codeword_count as usize) * 8];
                curr_index += *codeword_count as usize;
                (block, sources)
            })
            .collect::<Vec<(&[u8], &[SourceInternal])>>();
        // get the error correction bytes for each block
        let error_correction_bytes = error_correction_level.get_error_correction_bytes(
            &blocks.iter().map(|(block, _)| *block).collect::<Vec<_>>(),
            version,
        );
        // Interleave the blocks
        let mut bit_buffer = FixedSizeBitBuffer::new_with_size(version.total_bit_capacity());
        for codeword_index in 0..blocks.iter().map(|(block, _)| block.len()).max().unwrap() {
            for (block, sources) in blocks.iter() {
                if codeword_index < block.len() {
                    bit_buffer.write_byte(
                        block[codeword_index],
                        &sources[codeword_index * 8..(codeword_index + 1) * 8],
                    );
                }
            }
        }
        // all error_correction_bytes's vecs should have the same length
        for codeword_index in 0..error_correction_bytes[0].len() {
            for error_correction_bytes in error_correction_bytes.iter() {
                bit_buffer.write_byte_same_source(
                    error_correction_bytes[codeword_index],
                    SourceInternal::ErrorCorrection,
                );
            }
        }

        bit_buffer
    }
}

impl QrCode {
    /// Find the largest scannable image width on an already prepared pixel
    /// canvas by binary searching the width and trying each mask pattern.
    fn search_max_image_width(
        finder_outer_styling: &ShapeStylingInputWithRotation,
        round_bottom_right: bool,
        error_correction_level: ErrorCorrectionLevel,
        version: &Version,
        pixels_canvas: &PixelCanvas,
        mask_patterns: &[MaskPattern],
        image_config: &ImageConfig,
        image_data: &ImageData,
        // the width precision as a fraction of the qr code size
        precision: f32,
        // whether the returned mask has to be the best (penalty sorted) valid
        // one; probes only care about the width and pass false
        refine_mask_pattern: bool,
    ) -> ImageSearchResult {
        // the largest image width that can be scanned with the current mask and image margin
        let mut max_image_width = 0.0f32;
        let mut max_image_mask_pattern = None;
        let mut image_search_cache = Vec::<(Vec<XY<u8>>, Option<MaskPattern>)>::new();
        let mut mask_damage_checker = MaskDamageChecker::new(
            pixels_canvas,
            version,
            error_correction_level,
            round_bottom_right,
            finder_outer_styling,
        );

        // try image sizes to find the largest scannable image size
        // using binary search
        // and try each mask pattern
        let image_margin = image_config.image_margin.clamp(0.0, 0.5); // max 50% of the qr code size
        let image_margin_pixels =
            ((image_margin * 200.0).floor() / 200.0) * version.pixel_size() as f32;
        let image_alpha_threshold = (255.0
            * (1.0 - ((image_margin * 200.0) - (image_margin * 200.0).floor())))
        .floor() as u8;

        let max_search_image_width =
            pixels_canvas.size() as f32 * image_config.max_image_size.clamp(0.0, 1.0);
        let image_width_lo = 1.0 as f32;
        // the image and its margins have to fit between the finder patterns,
        // but the requested cap applies to the image alone, so the margins
        // only shrink the geometric bound and never the cap
        let image_width_hi = ((version.pixel_size() - 7 * 2) as f32 - image_margin_pixels * 2.0)
            .min(max_search_image_width);
        // cap the image width to 100 px (cached on ImageData so repeated
        // generations and probes reuse the resized alpha data)
        // shared by every width check below, but only computed when one runs:
        // a degenerate search range can reject probing entirely
        let search_runs =
            LazyCell::new(|| image_data.search_dims_and_opaque_runs(image_alpha_threshold));
        let mut blocked_scratch = BlockedPixelsScratch::new();
        let mut blocked_pixels_buf = Vec::<XY<u8>>::new();

        let mut check_width = |image_width: f32, preferred_mask_pattern: Option<MaskPattern>| {
            let (search_width, search_height, opaque_runs) = &*search_runs;
            pixels_canvas.get_pixels_blocked_by_image_into(
                *search_width,
                *search_height,
                image_width,
                image_margin_pixels + 1.0,
                opaque_runs,
                &mut blocked_scratch,
                &mut blocked_pixels_buf,
            );
            image_search_cache
                .iter()
                .find(|(cached_pixels, _)| cached_pixels == &blocked_pixels_buf)
                .map(|(_, mask_pattern)| *mask_pattern)
                .unwrap_or_else(|| {
                    let mask_pattern = mask_damage_checker.best_valid_mask_pattern(
                        mask_patterns,
                        preferred_mask_pattern,
                        &blocked_pixels_buf,
                    );
                    image_search_cache.push((blocked_pixels_buf.clone(), mask_pattern));
                    mask_pattern
                })
        };

        // a width a probe already confirmed is checked first and usually
        // settles the search in a single scannability check
        let fixed_image_width = image_config
            .fixed_image_width
            .map(|fixed_image_width| {
                (fixed_image_width * version.pixel_size() as f32).min(image_width_hi)
            })
            .filter(|fixed_image_width| *fixed_image_width >= image_width_lo);
        if let Some(fixed_image_width) = fixed_image_width
            && let Some(valid_mask_pattern) = check_width(fixed_image_width, None)
        {
            max_image_width = fixed_image_width;
            max_image_mask_pattern = Some(valid_mask_pattern);
        }
        // try the whole range next: when the top of the range is scannable
        // this finds it exactly instead of creeping toward it, and skips the
        // binary search entirely, which is the common case when the requested
        // size was capped to something a probe confirmed fits
        else if image_width_hi >= image_width_lo
            && let Some(valid_mask_pattern) = check_width(image_width_hi, None)
        {
            max_image_width = image_width_hi;
            max_image_mask_pattern = Some(valid_mask_pattern);
        } else {
            let mut image_width_lo = image_width_lo;
            let mut image_width_hi = image_width_hi;
            let unit_size = precision * version.pixel_size() as f32;
            while image_width_hi - image_width_lo > unit_size {
                let image_width_mid = (image_width_lo + image_width_hi) / 2.0;
                let best_valid_mask_pattern = check_width(image_width_mid, max_image_mask_pattern);

                if let Some(best_valid_mask_pattern) = best_valid_mask_pattern {
                    max_image_width = max_image_width.max(image_width_mid);
                    max_image_mask_pattern = Some(best_valid_mask_pattern);
                    image_width_lo = image_width_mid;
                } else {
                    image_width_hi = image_width_mid;
                }
            }

            // the preferred first checks above may have settled on a mask with
            // a worse penalty than necessary, so re-pick the mask at the final
            // width in the penalty sorted order; when the found mask already
            // is the first in that order no other mask can win
            if refine_mask_pattern
                && max_image_width > 0.0
                && max_image_mask_pattern != mask_patterns.first().copied()
            {
                let (search_width, search_height, opaque_runs) = &*search_runs;
                pixels_canvas.get_pixels_blocked_by_image_into(
                    *search_width,
                    *search_height,
                    max_image_width,
                    image_margin_pixels + 1.0,
                    opaque_runs,
                    &mut blocked_scratch,
                    &mut blocked_pixels_buf,
                );
                max_image_mask_pattern = mask_damage_checker
                    .best_valid_mask_pattern(mask_patterns, None, &blocked_pixels_buf)
                    .or(max_image_mask_pattern);
            }
        }

        ImageSearchResult {
            image_width: max_image_width.clamp(0.0, max_search_image_width),
            image_margin_pixels,
            image_alpha_threshold,
            mask_pattern: max_image_mask_pattern,
        }
    }

    /// The largest image width achievable at exactly the given version, as a
    /// fraction of the version's pixel size, without building any shapes.
    ///
    /// Used by the client to probe many versions (in parallel workers) when
    /// searching for the version that allows the largest logo. Errors when the
    /// data does not fit in the given version at the given error correction
    /// level.
    pub fn probe_max_image_fraction(
        input: &GenerateQrCodeInput,
        version: Version,
        image_data: Option<&ImageData>,
    ) -> Result<f32, String> {
        let (Some(image_config), Some(image_data)) = (&input.image, image_data) else {
            return Ok(0.0);
        };

        let encoding = QrEncoding::new(
            &input.data,
            input.fnc1,
            input.structured_append,
            &EncodingOptions {
                min_version: version,
                ..input.encoding.clone()
            },
        )?;
        if encoding.version != version {
            return Err("Data does not fit in the requested version".to_string());
        }
        let error_correction_level = encoding.error_correction_level;
        let pixels_canvas = encoding.unmasked_modules();

        // width feasibility only needs some valid mask per width, so the
        // penalty sort new() does to pick the nicest looking mask is skipped
        let mask_patterns = if let Some(mask_pattern) = input.encoding.mask_pattern {
            vec![mask_pattern]
        } else {
            MaskPattern::VARIANTS.to_vec()
        };

        // probes only feed the version picker and the slider cap, which work
        // in 0.1% steps, so a coarser width precision saves a few search steps
        let search_result = Self::search_max_image_width(
            &input.style.finder_outer,
            input.style.round_bottom_right,
            error_correction_level,
            &version,
            &pixels_canvas,
            &mask_patterns,
            image_config,
            image_data,
            0.001,
            false,
        );

        Ok(search_result.image_width / version.pixel_size() as f32)
    }

    /// Number of modules along one side of the code, without any padding
    pub fn version(&self) -> Version {
        self.version
    }

    /// The level the code ended up with, which is higher than the one asked
    /// for when the version had room to spare.
    pub fn error_correction_level(&self) -> ErrorCorrectionLevel {
        self.error_correction_level
    }

    pub fn mask_pattern(&self) -> MaskPattern {
        self.mask_pattern
    }

    /// The segments the message was encoded as, in order.
    pub fn segments(&self) -> &[HumanReadableSegment] {
        &self.segments
    }

    pub fn svg(&self) -> &str {
        &self.svg
    }

    /// Width and height of the SVG in its own units, where a module is 1.
    pub fn svg_size(&self) -> f32 {
        self.svg_size
    }

    pub fn module_count(&self) -> u8 {
        self.qr_size
    }

    /// The symbol as plain modules, dark or light, without the styling, the
    /// padding or the image.
    pub fn modules(&self) -> &BitMatrix {
        &self.modules
    }

    /// How many modules each part of the symbol takes: the function
    /// patterns by name and the segments as `segment_0`, `segment_1`, ...
    pub fn statistics(&self) -> &[(String, u16)] {
        &self.statistics
    }

    /// Where every finder, alignment pattern, module and image sits in the
    /// SVG, for drawing over or around them.
    pub fn rects(&self) -> &ResultRects {
        &self.rects
    }

    pub fn to_pixmap(&self, image_size: Option<u32>) -> tiny_skia::Pixmap {
        render_svg(&self.svg, self.svg_size, image_size)
    }

    pub fn to_png(&self, image_size: Option<u32>) -> Vec<u8> {
        let pixmap = self.to_pixmap(image_size);
        pixmap.encode_png().unwrap()
    }
}

fn render_svg(svg: &str, svg_size: f32, image_size: Option<u32>) -> tiny_skia::Pixmap {
    let mut options = usvg::Options::default();
    options.default_size = tiny_skia::Size::from_wh(svg_size, svg_size).unwrap();

    let tree = usvg::Tree::from_data(svg.as_bytes(), &options).unwrap();

    let image_size = image_size.unwrap_or(svg_size as u32);
    let mut pixmap = tiny_skia::Pixmap::new(image_size, image_size).unwrap();
    let scale = image_size as f32 / svg_size as f32;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
}

/// A PNG of the SVG of a code, `svg_size` units wide (`QrCode::svg_size`),
/// `image_size` pixels wide, or at the SVG's own size when left out.
pub fn svg_to_png(svg: &str, svg_size: f32, image_size: Option<u32>) -> Vec<u8> {
    render_svg(svg, svg_size, image_size).encode_png().unwrap()
}

impl QrCode {
    #[inline]
    fn matches_module_filter(
        source: SourceInternal,
        include_alignment_outer: bool,
        include_alignment_center_outer: bool,
    ) -> bool {
        match source {
            SourceInternal::Segment { .. }
            | SourceInternal::ErrorCorrection
            | SourceInternal::Format
            | SourceInternal::Terminator
            | SourceInternal::Padding
            | SourceInternal::DarkModule
            | SourceInternal::Timing
            | SourceInternal::Version => true,
            SourceInternal::AlignmentOuter => include_alignment_outer,
            SourceInternal::AlignmentCenterOuter => include_alignment_center_outer,
            _ => false,
        }
    }

    /// Visits every 4-connected component of dark pixels matching the module
    /// filter in deterministic row-major start order and stack-based DFS order,
    /// reusing a single visited grid, stack, and component buffer across the
    /// whole canvas.
    fn for_each_continuous_component(
        pixels_canvas: &PixelCanvas,
        include_alignment_outer: bool,
        include_alignment_center_outer: bool,
        mut visitor: impl FnMut(&[(RowCol<u8>, DirectionMask)]),
    ) {
        let size = pixels_canvas.size() as usize;
        let pixels = pixels_canvas.pixels();
        let mut used_pixels = vec![false; size * size];
        let mut stack = Vec::<RowCol<u8>>::new();
        let mut component = Vec::<(RowCol<u8>, DirectionMask)>::new();

        for start_row in 0..size {
            let row_offset = start_row * size;
            for start_col in 0..size {
                let start_idx = row_offset + start_col;
                if used_pixels[start_idx] {
                    continue;
                }
                let Some(pixel) = pixels[start_idx] else {
                    continue;
                };
                if !pixel.value
                    || !Self::matches_module_filter(
                        *pixel.source(),
                        include_alignment_outer,
                        include_alignment_center_outer,
                    )
                {
                    continue;
                }

                component.clear();
                stack.push(RowCol(start_row as u8, start_col as u8));

                while let Some(coords) = stack.pop() {
                    let row = coords.row() as usize;
                    let col = coords.col() as usize;
                    let idx = row * size + col;
                    if used_pixels[idx] {
                        continue;
                    }
                    used_pixels[idx] = true;

                    let mut occupied_module_direction = DirectionMask::none();

                    // Push matching unvisited neighbors in exact Right, Left, Down, Up
                    // order so DFS pop order matches the reference flood fill.
                    if col + 1 < size {
                        if let Some(neighbor) = pixels[idx + 1]
                            && neighbor.value
                        {
                            if neighbor.source().is_module() {
                                occupied_module_direction |= DirectionMask::Right;
                            }
                            if !used_pixels[idx + 1]
                                && Self::matches_module_filter(
                                    *neighbor.source(),
                                    include_alignment_outer,
                                    include_alignment_center_outer,
                                )
                            {
                                stack.push(RowCol(row as u8, (col + 1) as u8));
                            }
                        }
                    }
                    if col > 0 {
                        if let Some(neighbor) = pixels[idx - 1]
                            && neighbor.value
                        {
                            if neighbor.source().is_module() {
                                occupied_module_direction |= DirectionMask::Left;
                            }
                            if !used_pixels[idx - 1]
                                && Self::matches_module_filter(
                                    *neighbor.source(),
                                    include_alignment_outer,
                                    include_alignment_center_outer,
                                )
                            {
                                stack.push(RowCol(row as u8, (col - 1) as u8));
                            }
                        }
                    }
                    if row + 1 < size {
                        if let Some(neighbor) = pixels[idx + size]
                            && neighbor.value
                        {
                            if neighbor.source().is_module() {
                                occupied_module_direction |= DirectionMask::Down;
                            }
                            if !used_pixels[idx + size]
                                && Self::matches_module_filter(
                                    *neighbor.source(),
                                    include_alignment_outer,
                                    include_alignment_center_outer,
                                )
                            {
                                stack.push(RowCol((row + 1) as u8, col as u8));
                            }
                        }
                    }
                    if row > 0 {
                        if let Some(neighbor) = pixels[idx - size]
                            && neighbor.value
                        {
                            if neighbor.source().is_module() {
                                occupied_module_direction |= DirectionMask::Up;
                            }
                            if !used_pixels[idx - size]
                                && Self::matches_module_filter(
                                    *neighbor.source(),
                                    include_alignment_outer,
                                    include_alignment_center_outer,
                                )
                            {
                                stack.push(RowCol((row - 1) as u8, col as u8));
                            }
                        }
                    }

                    component.push((coords, occupied_module_direction));
                }

                visitor(&component);
            }
        }
    }
}

impl QrCode {
    fn add_finder_shapes(
        shape_canvas: &mut ShapeCanvas,
        result_rects: &mut ResultRects,
        version: &Version,
        finder_outer_styling: &ShapeStylingInputWithRotation,
        finder_inner_styling: &ShapeStylingInputWithRotation,
    ) {
        let finder_pattern_positions = version.finder_pattern_positions();
        for finder_pattern_position in finder_pattern_positions {
            let (finder_origin_x, finder_origin_y, direction) = finder_pattern_position;

            let rotate_quarter = if finder_outer_styling.rotate {
                match direction {
                    Direction2::TopLeft => 0,
                    Direction2::TopRight => 1,
                    Direction2::BottomLeft => -1,

                    Direction2::Center
                    | Direction2::TopMiddle
                    | Direction2::RightMiddle
                    | Direction2::LeftMiddle
                    | Direction2::BottomMiddle
                    | Direction2::BottomRight => unreachable!(),
                }
            } else {
                0
            };

            shape_canvas.add_rectangle(
                Rectangle::new_square(
                    Vertex::new(finder_origin_x as f32, finder_origin_y as f32),
                    7.0,
                    finder_outer_styling.corner_radius(rotate_quarter),
                    Some(finder_outer_styling.color),
                    ColoringStyle::StrokeInside(1.0),
                ),
                ShapeType::FinderOuter,
            );
            shape_canvas.add_rectangle(
                Rectangle::new_square(
                    Vertex::new(finder_origin_x as f32 + 2.0, finder_origin_y as f32 + 2.0),
                    3.0,
                    finder_inner_styling.corner_radius(rotate_quarter),
                    Some(finder_inner_styling.color),
                    ColoringStyle::Fill,
                ),
                ShapeType::FinderInner,
            );

            result_rects.finder_outer.push(ResultSquare::new(
                finder_origin_x as f32,
                finder_origin_y as f32,
                7.0,
                finder_outer_styling.corner_radius(rotate_quarter),
                finder_outer_styling.color,
                ColoringStyle::StrokeInside(1.0),
                0,
            ));
            result_rects.finder_inner.push(ResultSquare::new(
                finder_origin_x as f32 + 2.0,
                finder_origin_y as f32 + 2.0,
                3.0,
                finder_inner_styling.corner_radius(rotate_quarter),
                finder_inner_styling.color,
                ColoringStyle::Fill,
                0,
            ));
        }
    }

    fn add_alignment_shapes(
        shape_canvas: &mut ShapeCanvas,
        result_rects: &mut ResultRects,
        version: &Version,
        alignment_outer_styling: &ShapeStylingInputWithRotation,
        alignment_inner_styling: &ShapeStylingInputWithRotation,
        alignment_center_outer_styling: &ShapeStylingInput,
        alignment_center_inner_styling: &ShapeStylingInput,
    ) {
        let alignment_pattern_positions = version.alignment_pattern_positions();
        for alignment_pattern_position in alignment_pattern_positions {
            let (alignment_center_x, alignment_center_y, direction) = alignment_pattern_position;

            if direction == Direction2::Center {
                shape_canvas.add_rectangle(
                    Rectangle::new_square(
                        Vertex::new(
                            (alignment_center_x - 2) as f32,
                            (alignment_center_y - 2) as f32,
                        ),
                        5.0,
                        alignment_center_outer_styling.corner_radius(),
                        Some(alignment_center_outer_styling.color),
                        ColoringStyle::StrokeInside(1.0),
                    ),
                    ShapeType::AlignmentCenterOuter,
                );
                shape_canvas.add_rectangle(
                    Rectangle::new_square(
                        Vertex::new(alignment_center_x as f32, alignment_center_y as f32),
                        1.0,
                        alignment_center_inner_styling.corner_radius(),
                        Some(alignment_center_inner_styling.color),
                        ColoringStyle::Fill,
                    ),
                    ShapeType::AlignmentCenterInner,
                );

                result_rects
                    .alignment_center_outer
                    .replace(ResultSquare::new(
                        (alignment_center_x - 2) as f32,
                        (alignment_center_y - 2) as f32,
                        5.0,
                        alignment_center_outer_styling.corner_radius(),
                        alignment_center_outer_styling.color,
                        ColoringStyle::StrokeInside(1.0),
                        0,
                    ));
                result_rects
                    .alignment_center_inner
                    .replace(ResultSquare::new(
                        alignment_center_x as f32,
                        alignment_center_y as f32,
                        1.0,
                        alignment_center_inner_styling.corner_radius(),
                        alignment_center_inner_styling.color,
                        ColoringStyle::Fill,
                        0,
                    ));
            } else {
                let rotate_octant = match direction {
                    Direction2::TopLeft => 0,
                    Direction2::TopMiddle => 1,
                    Direction2::TopRight => 2,
                    Direction2::RightMiddle => 3,
                    Direction2::BottomRight => 4,
                    Direction2::BottomMiddle => 5,
                    Direction2::BottomLeft => 6,
                    Direction2::LeftMiddle => 7,

                    Direction2::Center => unreachable!(),
                };

                shape_canvas.add_rectangle(
                    Rectangle::new_square_with_rotation(
                        Vertex::new(
                            (alignment_center_x - 2) as f32,
                            (alignment_center_y - 2) as f32,
                        ),
                        5.0,
                        alignment_outer_styling.corner_radius(if alignment_outer_styling.rotate {
                            rotate_octant / 2
                        } else {
                            0
                        }),
                        Some(alignment_outer_styling.color),
                        ColoringStyle::StrokeInside(1.0),
                        if alignment_outer_styling.rotate {
                            rotate_octant % 2
                        } else {
                            0
                        },
                    ),
                    ShapeType::AlignmentOuter,
                );
                shape_canvas.add_rectangle(
                    Rectangle::new_square_with_rotation(
                        Vertex::new(alignment_center_x as f32, alignment_center_y as f32),
                        1.0,
                        alignment_inner_styling.corner_radius(if alignment_inner_styling.rotate {
                            rotate_octant / 2
                        } else {
                            0
                        }),
                        Some(alignment_inner_styling.color),
                        ColoringStyle::Fill,
                        if alignment_inner_styling.rotate {
                            rotate_octant % 2
                        } else {
                            0
                        },
                    ),
                    ShapeType::AlignmentInner,
                );

                result_rects.alignment_outer.push(ResultSquare::new(
                    (alignment_center_x - 2) as f32,
                    (alignment_center_y - 2) as f32,
                    5.0,
                    alignment_outer_styling.corner_radius(if alignment_outer_styling.rotate {
                        rotate_octant / 2
                    } else {
                        0
                    }),
                    alignment_outer_styling.color,
                    ColoringStyle::StrokeInside(1.0),
                    if alignment_outer_styling.rotate {
                        rotate_octant % 2 * 45
                    } else {
                        0
                    },
                ));
                result_rects.alignment_inner.push(ResultSquare::new(
                    alignment_center_x as f32,
                    alignment_center_y as f32,
                    1.0,
                    alignment_inner_styling.corner_radius(if alignment_inner_styling.rotate {
                        rotate_octant / 2
                    } else {
                        0
                    }),
                    alignment_inner_styling.color,
                    ColoringStyle::Fill,
                    if alignment_inner_styling.rotate {
                        rotate_octant % 2 * 45
                    } else {
                        0
                    },
                ));
            }
        }
    }
}

impl FixedSizeBitBuffer {
    const PADDING_BYTES: [u8; 2] = [0b11101100, 0b00010001];
    fn add_terminator_and_padding(&mut self) {
        // add terminator, at most 4 bits of 0 to the end of the bit buffer
        for _ in 0..4 {
            if self.bit_len() >= self.max_bit_len() {
                return;
            }
            self.write_bit(false, SourceInternal::Terminator);
        }

        // add padding, 0s to make the length of the bit buffer a multiple of 8
        while self.bit_len() % 8 != 0 {
            if self.bit_len() >= self.max_bit_len() {
                return;
            }
            self.write_bit(false, SourceInternal::Padding);
        }

        // add padding bytes to the end of the bit buffer until it is at capacity
        loop {
            for byte in Self::PADDING_BYTES {
                if self.bit_len() >= self.max_bit_len() {
                    return;
                }
                self.write_byte_same_source(byte, SourceInternal::Padding);
            }
        }
    }
}

/// Coordinate roles for the mask validity checks: a bit of one of the two
/// format info copies, a bit of an interleaved data codeword (with its
/// unmasked value and EC block index packed in), or neither.
const ROLE_NONE: u32 = u32::MAX;
const ROLE_FORMAT: u32 = 0x8000_0000;
const ROLE_DARK: u32 = 0x4000_0000;
const ROLE_FORMAT_VERTICAL: u32 = 0x0001_0000;

const fn build_row_mod_table() -> [[u8; 177]; 7] {
    let mut table = [[0u8; 177]; 7];
    let mut period = 1usize;
    while period <= 6 {
        let mut row = 0usize;
        while row < 177 {
            table[period][row] = (row % period) as u8;
            row += 1;
        }
        period += 1;
    }
    table
}

static ROW_MOD_TABLE: [[u8; 177]; 7] = build_row_mod_table();

/// Decides whether a QR code stays decodable when the pixels hidden by an
/// image are painted white, without building the damaged canvas.
///
/// Painting a pixel white changes it exactly when its expected final value
/// under a mask is dark, so the damage a candidate mask would suffer can be
/// read off the original canvas and the blocked coordinates directly:
/// format info copies survive 3 wrong bits each (BCH(15, 5) corrects 3),
/// and each Reed-Solomon block repairs up to half its error correction
/// codewords, with any changed bit making its codeword one damaged symbol.
struct MaskDamageChecker {
    size: usize,
    error_correction_level: ErrorCorrectionLevel,
    /// the role of every canvas coordinate, row major
    role_map: Vec<u32>,
    /// pixels the bottom right rounding paints white, treated as damage on
    /// top of the blocked pixels, pre-resolved to `(row, col, role)`
    rounded_out_entries: Vec<(u8, u8, u32)>,
    max_errors_per_block: u16,
    /// scratch reused across masks: generation stamp of damaged codewords
    damaged_stamp: Vec<u32>,
    stamp: u32,
    /// scratch reused across masks: damaged codeword count per block
    block_errors: Vec<u16>,
    /// scratch reused across masks 2..8 when the first mask fails
    active_entries: Vec<(u8, u8, u32)>,
}

impl MaskDamageChecker {
    fn new(
        pixels_canvas: &PixelCanvas,
        version: &Version,
        error_correction_level: ErrorCorrectionLevel,
        round_bottom_right: bool,
        finder_outer_styling: &ShapeStylingInputWithRotation,
    ) -> Self {
        let size = pixels_canvas.size();
        let size_usize = size as usize;
        let pixels = pixels_canvas.pixels();
        let data_bit_coordinates = pixels_canvas.data_bit_coordinates(version.total_bit_capacity());
        debug_assert_eq!(
            data_bit_coordinates.len(),
            version.total_bit_capacity() as usize
        );

        let interleaved_codeword_blocks =
            error_correction_level.interleaved_codeword_blocks(version);
        let index_of =
            |coords: RowCol<u8>| coords.row() as usize * size_usize + coords.col() as usize;
        let mut role_map = vec![ROLE_NONE; size_usize * size_usize];
        for (codeword_index, coordinates) in data_bit_coordinates.chunks_exact(8).enumerate() {
            let block_bits = (interleaved_codeword_blocks[codeword_index] as u32) << 16;
            let base_role = block_bits | (codeword_index as u32);
            for &coords in coordinates {
                let idx = index_of(coords);
                let dark_bit = if pixels[idx].unwrap().value {
                    ROLE_DARK
                } else {
                    0
                };
                role_map[idx] = base_role | dark_bit;
            }
        }
        for bit_index in 0..15u8 {
            let (vertical, horizontal) = format_info_coordinates(size, bit_index);
            role_map[index_of(vertical)] = ROLE_FORMAT | ROLE_FORMAT_VERTICAL | bit_index as u32;
            role_map[index_of(horizontal)] = ROLE_FORMAT | bit_index as u32;
        }

        let rounded_out_entries = if round_bottom_right {
            PixelCanvas::rounded_bottom_right_coords(size, finder_outer_styling)
                .into_iter()
                .filter_map(|coords| {
                    let role = role_map[index_of(coords)];
                    (role != ROLE_NONE).then_some((coords.row(), coords.col(), role))
                })
                .collect()
        } else {
            Vec::new()
        };

        let block_count = error_correction_level.ec_blocks_count(version) as usize;
        let max_errors_per_block =
            error_correction_level.ec_codewords_count(version) / block_count as u16 / 2;

        Self {
            size: size_usize,
            error_correction_level,
            role_map,
            rounded_out_entries,
            max_errors_per_block,
            damaged_stamp: vec![0u32; version.codewords_count() as usize],
            stamp: 0,
            block_errors: vec![0u16; block_count],
            active_entries: Vec::new(),
        }
    }

    #[inline]
    fn next_stamp(&mut self) -> u32 {
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.damaged_stamp.fill(0);
            self.stamp = 1;
        }
        self.stamp
    }

    /// Checks a pre-resolved slice of `(row, col, role)` entries against one mask.
    fn is_valid_entries(&mut self, mask_pattern: &MaskPattern, entries: &[(u8, u8, u32)]) -> bool {
        let current_stamp = self.next_stamp();
        let format_info = format_info_encoded_bits(&self.error_correction_level, mask_pattern);
        let period = mask_pattern.row_period() as usize;
        let mod_row = &ROW_MOD_TABLE[period];
        let pattern_rows = &MASK_PATTERN_TABLE[*mask_pattern as usize];
        let mut vertical_damaged = 0u16;
        let mut horizontal_damaged = 0u16;
        self.block_errors.fill(0);

        for &(row, col, role) in entries {
            if role & ROLE_FORMAT != 0 {
                let bit_index = role & 0xff;
                if (format_info >> bit_index) & 1 == 1 {
                    if role & ROLE_FORMAT_VERTICAL != 0 {
                        vertical_damaged |= 1 << bit_index;
                    } else {
                        horizontal_damaged |= 1 << bit_index;
                    }
                }
                continue;
            }
            let codeword_index = (role & 0xffff) as usize;
            if self.damaged_stamp[codeword_index] == current_stamp {
                continue;
            }
            let unmasked_dark = (role & ROLE_DARK) != 0;
            let col_usize = col as usize;
            let mask_bit = ((pattern_rows[mod_row[row as usize] as usize][col_usize >> 6]
                >> (col_usize & 63))
                & 1)
                != 0;
            if !(unmasked_dark ^ mask_bit) {
                continue;
            }
            self.damaged_stamp[codeword_index] = current_stamp;
            let block_index = ((role >> 16) & 0xff) as usize;
            self.block_errors[block_index] += 1;
            if self.block_errors[block_index] > self.max_errors_per_block {
                return false;
            }
        }

        vertical_damaged.count_ones() <= 3 || horizontal_damaged.count_ones() <= 3
    }

    /// Whether the code stays decodable under the given mask when every
    /// blocked pixel is painted white.
    fn is_valid_for_mask(&mut self, mask_pattern: &MaskPattern, blocked_pixels: &[XY<u8>]) -> bool {
        let current_stamp = self.next_stamp();
        let size = self.size;
        let format_info = format_info_encoded_bits(&self.error_correction_level, mask_pattern);
        let period = mask_pattern.row_period() as usize;
        let mod_row = &ROW_MOD_TABLE[period];
        let pattern_rows = &MASK_PATTERN_TABLE[*mask_pattern as usize];
        // bit sets of damaged format bits, so a pixel painted twice (blocked
        // and rounded) still counts once
        let mut vertical_damaged = 0u16;
        let mut horizontal_damaged = 0u16;
        self.block_errors.fill(0);

        let entries = blocked_pixels
            .iter()
            .filter_map(|xy| {
                let row = xy.row();
                let col = xy.col();
                let role = self.role_map[row as usize * size + col as usize];
                (role != ROLE_NONE).then_some((row, col, role))
            })
            .chain(self.rounded_out_entries.iter().copied());

        for (row, col, role) in entries {
            if role & ROLE_FORMAT != 0 {
                let bit_index = role & 0xff;
                // painting white only changes bits whose expected value is
                // dark
                if (format_info >> bit_index) & 1 == 1 {
                    if role & ROLE_FORMAT_VERTICAL != 0 {
                        vertical_damaged |= 1 << bit_index;
                    } else {
                        horizontal_damaged |= 1 << bit_index;
                    }
                }
                continue;
            }
            let codeword_index = (role & 0xffff) as usize;
            if self.damaged_stamp[codeword_index] == current_stamp {
                continue;
            }
            let unmasked_dark = (role & ROLE_DARK) != 0;
            let col_usize = col as usize;
            let mask_bit = ((pattern_rows[mod_row[row as usize] as usize][col_usize >> 6]
                >> (col_usize & 63))
                & 1)
                != 0;
            if !(unmasked_dark ^ mask_bit) {
                continue;
            }
            self.damaged_stamp[codeword_index] = current_stamp;
            let block_index = ((role >> 16) & 0xff) as usize;
            self.block_errors[block_index] += 1;
            if self.block_errors[block_index] > self.max_errors_per_block {
                return false;
            }
        }

        vertical_damaged.count_ones() <= 3 || horizontal_damaged.count_ones() <= 3
    }

    /// The first mask in penalty order (after the preferred one, when given)
    /// that keeps the code decodable with the blocked pixels painted white.
    fn best_valid_mask_pattern(
        &mut self,
        mask_patterns: &[MaskPattern],
        preferred_mask_pattern: Option<MaskPattern>,
        blocked_pixels: &[XY<u8>],
    ) -> Option<MaskPattern> {
        let mut ordered = [MaskPattern::P0; 8];
        let mut count = 0usize;
        if let Some(preferred) = preferred_mask_pattern {
            ordered[count] = preferred;
            count += 1;
        }
        for &mask_pattern in mask_patterns {
            if Some(mask_pattern) != preferred_mask_pattern {
                ordered[count] = mask_pattern;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        // Fast path: check the first candidate directly without materializing
        // `active_entries`, since preferred-first hits often succeed immediately.
        if self.is_valid_for_mask(&ordered[0], blocked_pixels) {
            return Some(ordered[0]);
        }
        if count == 1 {
            return None;
        }
        // Resolve `role_map` once for all remaining masks.
        let size = self.size;
        self.active_entries.clear();
        for xy in blocked_pixels {
            let row = xy.row();
            let col = xy.col();
            let role = self.role_map[row as usize * size + col as usize];
            if role != ROLE_NONE {
                self.active_entries.push((row, col, role));
            }
        }
        self.active_entries
            .extend_from_slice(&self.rounded_out_entries);

        let entries = std::mem::take(&mut self.active_entries);
        let mut found = None;
        for &mask_pattern in &ordered[1..count] {
            if self.is_valid_entries(&mask_pattern, &entries) {
                found = Some(mask_pattern);
                break;
            }
        }
        self.active_entries = entries;
        found
    }
}

impl PixelCanvas {
    fn ranked_masks(
        &self,
        level: ErrorCorrectionLevel,
        requested: Option<MaskPattern>,
    ) -> Vec<MaskPattern> {
        if let Some(mask) = requested {
            return vec![mask];
        }
        let mut masks = MaskPattern::VARIANTS.to_vec();
        let mut scorer = self.mask_penalty_scorer(level);
        masks.sort_by_cached_key(|mask| scorer.penalty(mask));
        masks
    }

    fn apply_mask_and_format(&mut self, level: ErrorCorrectionLevel, mask: MaskPattern) {
        self.apply_mask(&mask);
        self.set_format_info(&level, Some(&mask));
    }

    fn add_finder_patterns(&mut self, version: &Version) {
        for (finder_origin_x, finder_origin_y, _) in version.finder_pattern_positions() {
            for x_offset in -1..=7i8 {
                for y_offset in -1..=7i8 {
                    let pixel_x = finder_origin_x as i16 + x_offset as i16;
                    let pixel_y = finder_origin_y as i16 + y_offset as i16;
                    if pixel_x < 0
                        || pixel_x >= version.pixel_size() as i16
                        || pixel_y < 0
                        || pixel_y >= version.pixel_size() as i16
                    {
                        continue;
                    }

                    if (y_offset >= 0 && y_offset <= 6 && (x_offset == 0 || x_offset == 6))
                        || (x_offset >= 0 && x_offset <= 6 && (y_offset == 0 || y_offset == 6))
                    {
                        let pixel = Pixel::new(true, true, SourceInternal::FinderOuter);
                        self.set_pixel(RowCol(pixel_y as u8, pixel_x as u8), pixel);
                    } else if y_offset >= 2 && y_offset <= 4 && x_offset >= 2 && x_offset <= 4 {
                        let pixel = Pixel::new(true, true, SourceInternal::FinderInner);
                        self.set_pixel(RowCol(pixel_y as u8, pixel_x as u8), pixel);
                    } else if x_offset >= 0 && x_offset <= 6 && y_offset >= 0 && y_offset <= 6 {
                        let pixel = Pixel::new(false, true, SourceInternal::FinderPadding);
                        self.set_pixel(RowCol(pixel_y as u8, pixel_x as u8), pixel);
                    } else {
                        let pixel = Pixel::new(false, true, SourceInternal::FinderMargin);
                        self.set_pixel(RowCol(pixel_y as u8, pixel_x as u8), pixel);
                    }
                }
            }
        }
    }

    fn add_alignment_patterns(&mut self, version: &Version) {
        for (alignment_center_x, alignment_center_y, direction) in
            version.alignment_pattern_positions()
        {
            let alignment_top_left_x = alignment_center_x - 2;
            let alignment_top_left_y = alignment_center_y - 2;

            for r in 0..=4_u8 {
                for c in 0..=4_u8 {
                    if r == 0 || r == 4 || c == 0 || c == 4 {
                        self.set_pixel(
                            RowCol(alignment_top_left_y + r, alignment_top_left_x + c),
                            Pixel::new(
                                true,
                                true,
                                if direction == Direction2::Center {
                                    SourceInternal::AlignmentCenterOuter
                                } else {
                                    SourceInternal::AlignmentOuter
                                },
                            ),
                        );
                    } else if r == 2 && c == 2 {
                        self.set_pixel(
                            RowCol(alignment_top_left_y + r, alignment_top_left_x + c),
                            Pixel::new(
                                true,
                                true,
                                if direction == Direction2::Center {
                                    SourceInternal::AlignmentCenterInner
                                } else {
                                    SourceInternal::AlignmentInner
                                },
                            ),
                        );
                    } else {
                        self.set_pixel(
                            RowCol(alignment_top_left_y + r, alignment_top_left_x + c),
                            Pixel::new(
                                false,
                                true,
                                if direction == Direction2::Center {
                                    SourceInternal::AlignmentCenterPadding
                                } else {
                                    SourceInternal::AlignmentPadding
                                },
                            ),
                        );
                    }
                }
            }
        }
    }

    /// Coordinates for bits in the interleaved codeword stream, in placement
    /// order. Remainder modules after the requested bit length are omitted.
    fn data_bit_coordinates(&self, bit_len: u16) -> Vec<RowCol<u8>> {
        let size = self.size();
        let mut coordinates = Vec::with_capacity(bit_len as usize);
        let mut moving_down = false;
        let mut row = size - 1;
        let mut col = size - 1;

        while col > 0 && coordinates.len() < bit_len as usize {
            if col == 6 {
                col -= 1;
            }

            loop {
                for offset in 0..2 {
                    let coordinates_to_check = RowCol(row, col - offset);
                    if !self.get_pixel(coordinates_to_check).unwrap().reserved() {
                        coordinates.push(coordinates_to_check);
                        if coordinates.len() == bit_len as usize {
                            return coordinates;
                        }
                    }
                }

                let should_change_direction =
                    (row == 0 && !moving_down) || (row == size - 1 && moving_down);
                if should_change_direction {
                    moving_down = !moving_down;
                    break;
                }
                if moving_down {
                    row += 1;
                } else {
                    row -= 1;
                }
            }

            if col >= 2 {
                col -= 2;
            } else {
                break;
            }
        }

        coordinates
    }

    fn add_timing_patterns(&mut self) {
        for r in 8..self.size() - 8 {
            let value = r % 2 == 0;

            if !self.has_pixel(RowCol(r, 6)) {
                self.set_pixel(
                    RowCol(r, 6),
                    Pixel::new(value, true, SourceInternal::Timing),
                );
            }
            if !self.has_pixel(RowCol(6, r)) {
                self.set_pixel(
                    RowCol(6, r),
                    Pixel::new(value, true, SourceInternal::Timing),
                );
            }
        }
    }

    fn add_dark_module(&mut self) {
        let dark_module_x = 8u8;
        let dark_module_y = self.size() - 8;

        self.set_pixel(
            RowCol(dark_module_y, dark_module_x),
            Pixel::new(true, true, SourceInternal::DarkModule),
        );
    }

    /// Add the version pattern to the shape canvas and pixel canvas
    /// The version pattern is only added if the version is 7 or above
    fn add_version_info(&mut self, version: &Version) {
        if (*version as u8) < 7 {
            return;
        }

        let size = version.pixel_size();
        let bits = version.encoded_bits();
        for i in 0..18 {
            let row = i / 3;
            let col = i % 3 + size - 8 - 3;
            let value = ((bits >> i) & 1) == 1;

            self.set_pixel(
                RowCol(row, col),
                Pixel::new(value, true, SourceInternal::Version),
            );
            self.set_pixel(
                RowCol(col, row),
                Pixel::new(value, true, SourceInternal::Version),
            );
        }
    }

    /// Set the format info to the pixel canvas
    /// If mask pattern is not provided, the format info will be reserved and set to 0
    fn set_format_info(
        &mut self,
        error_correction_level: &ErrorCorrectionLevel,
        mask_pattern: Option<&MaskPattern>,
    ) {
        let set_pixel = |pixels_canvas: &mut PixelCanvas, coords: RowCol<u8>, value: bool| {
            if pixels_canvas.has_pixel(coords) {
                pixels_canvas.set_pixel_value(coords, value);
            } else {
                pixels_canvas.set_pixel(coords, Pixel::new(value, true, SourceInternal::Format));
            }
        };

        let format_info = match mask_pattern {
            Some(mask_pattern) => format_info_encoded_bits(error_correction_level, mask_pattern),
            None => 0,
        };

        for i in 0..15 {
            let value = ((format_info >> i) & 1) == 1;
            let (vertical, horizontal) = format_info_coordinates(self.size(), i);
            set_pixel(self, vertical, value);
            set_pixel(self, horizontal, value);
        }
    }

    fn set_data(&mut self, data: &FixedSizeBitBuffer) {
        let size = self.size() as usize;
        let pixels = self.pixels_mut();
        let buffer = data.buffer();
        let sources = data.sources();
        let data_bit_len = data.bit_len() as usize;
        // the direction of the row increment
        // false means up, true means down
        let mut inc = false;
        let mut row = size - 1;
        let mut bit_index = 0usize;

        let mut col = size - 1;
        while col > 0 {
            // skip the vertical timing pattern column
            if col == 6 {
                col -= 1;
            }

            loop {
                let row_offset = row * size;
                // since the codewords are at least 2 modules wide
                for c in 0..2 {
                    let slot = &mut pixels[row_offset + col - c];
                    if !slot.is_some_and(|pixel| pixel.reserved()) {
                        let (dark, source) = if bit_index < data_bit_len {
                            let dark = ((buffer[bit_index >> 3] >> (7 - (bit_index & 7))) & 1) != 0;
                            (dark, sources[bit_index])
                        } else {
                            (false, SourceInternal::Padding)
                        };

                        *slot = Some(Pixel::new(dark, false, source));
                        bit_index += 1;
                    }
                }

                let should_change_direction = (row == 0 && !inc) || (row == size - 1 && inc);
                if should_change_direction {
                    inc = !inc;
                    break;
                }
                if inc {
                    row += 1;
                } else {
                    row -= 1;
                }
            }

            if col >= 2 {
                col -= 2;
            } else {
                break;
            }
        }
    }

    /// remove the bottom right modules according to the border radius of the finders
    fn round_bottom_right_if_needed(
        &mut self,
        modules_styling: &ShapeStylingInput,
        finder_outer_styling: &ShapeStylingInputWithRotation,
    ) {
        let finder_bottom_right_radius = if finder_outer_styling.rotate {
            finder_outer_styling.top_left_radius
        } else {
            finder_outer_styling.bottom_right_radius
        };

        if finder_bottom_right_radius + modules_styling.top_right_radius <= 1.0
            && finder_bottom_right_radius + modules_styling.bottom_left_radius <= 1.0
        {
            return;
        }

        self.round_bottom_right(finder_outer_styling);
    }

    /// remove the bottom right modules according to the border radius of the finders
    /// The pixels `round_bottom_right` paints white.
    fn rounded_bottom_right_coords(
        size: u8,
        finder_outer_styling: &ShapeStylingInputWithRotation,
    ) -> Vec<RowCol<u8>> {
        let mut coords = vec![RowCol(size - 1, size - 1)];

        let finder_bottom_right_radius = if finder_outer_styling.rotate {
            finder_outer_styling.top_left_radius
        } else {
            finder_outer_styling.bottom_right_radius
        };

        let bottom_right_radius_center = size as f32 - finder_bottom_right_radius;

        for y in (bottom_right_radius_center as u8)..size {
            for x in (bottom_right_radius_center as u8)..size {
                if x as f32 > bottom_right_radius_center
                    && y as f32 > bottom_right_radius_center
                    && ((x as f32 - bottom_right_radius_center).powi(2)
                        + (y as f32 - bottom_right_radius_center).powi(2))
                    .sqrt()
                        >= finder_bottom_right_radius - 0.85
                {
                    coords.push(RowCol(y, x));
                }
            }
        }

        coords
    }

    fn round_bottom_right(&mut self, finder_outer_styling: &ShapeStylingInputWithRotation) {
        for coords in Self::rounded_bottom_right_coords(self.size(), finder_outer_styling) {
            self.set_pixel_value(coords, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::generate::input::{InputSegment, Segmentation, Style, SvgOptions};

    use super::*;
    use insta::assert_snapshot;

    impl QrCode {
        /// rxing uses luma (grayscale) images to decode qr codes, so we need to convert the svg to a luma image
        pub fn to_luma(&self, image_size_multiplier: u8) -> (Vec<u8>, u16, u16) {
            let image_size = self.svg_size as u32 * image_size_multiplier as u32;
            let pixmap = self.to_pixmap(Some(image_size));
            let pixels = pixmap
                .pixels()
                .iter()
                .map(|p| {
                    (((p.red() as f32 + p.green() as f32 + p.blue() as f32) / 3.0)
                        * (p.alpha() as f32 / 255.0)) as u8
                })
                .collect();
            (pixels, pixmap.width() as u16, pixmap.height() as u16)
        }
    }

    fn test_pixel_canvas(
        data: &str,
        version: Version,
        error_correction_level: ErrorCorrectionLevel,
    ) -> (PixelCanvas, Vec<RowCol<u8>>, Vec<u8>) {
        let encoding = QrEncoding::new(
            &InputData::text(data),
            None,
            None,
            &EncodingOptions {
                min_version: version,
                error_correction_level,
                auto_upgrade_error_correction_level: false,
                ..EncodingOptions::default()
            },
        )
        .unwrap();
        assert_eq!(encoding.version, version);
        let pixels_canvas = encoding.unmasked_modules();
        let data_bit_coordinates = pixels_canvas.data_bit_coordinates(version.total_bit_capacity());
        let interleaved_codeword_blocks =
            error_correction_level.interleaved_codeword_blocks(&version);

        (
            pixels_canvas,
            data_bit_coordinates,
            interleaved_codeword_blocks,
        )
    }

    #[test]
    fn mask_penalty_scorer_matches_canvas_scoring() {
        let version = Version::V5;
        let error_correction_level = ErrorCorrectionLevel::Q;
        let (pixels_canvas, _, _) = test_pixel_canvas(
            "https://calvin.sh/tools/qr",
            version,
            error_correction_level,
        );
        let mut reference_canvas = pixels_canvas.clone();
        let mut scorer = pixels_canvas.mask_penalty_scorer(error_correction_level);

        for mask_pattern in MaskPattern::VARIANTS {
            reference_canvas.set_format_info(&error_correction_level, Some(mask_pattern));
            assert_eq!(
                scorer.penalty(mask_pattern),
                reference_canvas.total_penalty_with_mask(mask_pattern),
                "mask={mask_pattern:?}",
            );
        }
    }

    #[test]
    fn correctability_check_honors_reed_solomon_block_limits() {
        let data = "https://calvin.sh/tools/qr";
        let version = Version::V5;
        let error_correction_level = ErrorCorrectionLevel::Q;
        let (pixels_canvas, data_bit_coordinates, interleaved_codeword_blocks) =
            test_pixel_canvas(data, version, error_correction_level);
        let block_count = error_correction_level.ec_blocks_count(&version) as usize;
        let max_errors_per_block =
            error_correction_level.ec_codewords_count(&version) / block_count as u16 / 2;

        let styling_with_rotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, true);
        let mut mask_damage_checker = MaskDamageChecker::new(
            &pixels_canvas,
            &version,
            error_correction_level,
            false,
            &styling_with_rotation,
        );

        for mask_pattern in [MaskPattern::P0, MaskPattern::P3, MaskPattern::P7] {
            let mut expected_canvas = pixels_canvas.clone();
            expected_canvas.apply_mask(&mask_pattern);
            expected_canvas.set_format_info(&error_correction_level, Some(&mask_pattern));
            assert!(
                rqrr::Grid::new(expected_canvas.to_simple_grid())
                    .decode()
                    .is_ok_and(|(_, decoded_data)| decoded_data == data),
                "undamaged version={version:?} level={error_correction_level:?} \
                 mask={mask_pattern:?}",
            );

            for block_index in 0..block_count {
                let mut damaged_canvas = expected_canvas.clone();
                let mut damaged_pixels = Vec::<XY<u8>>::new();
                let mut damaged_codewords = 0u16;
                let mut checked_limit = false;
                let mut checked_over_limit = false;

                for (codeword_index, coordinates) in
                    data_bit_coordinates.chunks_exact(8).enumerate()
                {
                    if interleaved_codeword_blocks[codeword_index] as usize != block_index {
                        continue;
                    }
                    let Some(coordinates) = coordinates.iter().find(|coordinates| {
                        expected_canvas.get_pixel(**coordinates).unwrap().value
                    }) else {
                        continue;
                    };
                    damaged_canvas.set_pixel_value(*coordinates, false);
                    damaged_pixels.push(XY(coordinates.col(), coordinates.row()));
                    damaged_codewords += 1;

                    let check_result =
                        mask_damage_checker.is_valid_for_mask(&mask_pattern, &damaged_pixels);
                    let decoder_result = rqrr::Grid::new(damaged_canvas.to_simple_grid()).decode();
                    let decoder_matches = decoder_result
                        .as_ref()
                        .is_ok_and(|(_, decoded_data)| decoded_data == data);

                    assert_eq!(
                        check_result,
                        damaged_codewords <= max_errors_per_block,
                        "version={version:?} level={error_correction_level:?} \
                         mask={mask_pattern:?} block={block_index} \
                         errors={damaged_codewords} max={max_errors_per_block} \
                         decoder={decoder_result:?}",
                    );
                    if damaged_codewords < max_errors_per_block {
                        assert!(decoder_matches);
                    } else if damaged_codewords > max_errors_per_block {
                        assert!(!decoder_matches);
                    }
                    if damaged_codewords == max_errors_per_block {
                        checked_limit = true;
                    } else if damaged_codewords == max_errors_per_block + 1 {
                        checked_over_limit = true;
                        break;
                    }
                }

                assert!(checked_limit);
                assert!(checked_over_limit);
            }
        }
    }

    struct Scanner {
        wechat: crate::scan::Scanner,
    }
    impl Scanner {
        fn new() -> Self {
            Scanner {
                wechat: crate::scan::Scanner::load().unwrap(),
            }
        }

        fn wechat_scan(&self, qr_code: &QrCode, image_size_multiplier: u8) -> Option<String> {
            let (luma, width, height) = qr_code.to_luma(image_size_multiplier);
            let codes = self
                .wechat
                .scan_gray(&luma, width as usize, height as usize)
                .unwrap();
            codes.first().map(|code| code.text())
        }

        fn rxing_scan(&self, qr_code: &QrCode, image_size_multiplier: u8) -> Option<String> {
            let (luma, width, height) = qr_code.to_luma(image_size_multiplier);

            let result = rxing::helpers::detect_in_luma_with_hints(
                luma,
                width as u32,
                height as u32,
                Some(rxing::BarcodeFormat::QR_CODE),
                &mut rxing::DecodeHints::default().with(rxing::DecodeHintValue::TryHarder(true)),
            );

            if result.is_ok() {
                Some(result.unwrap().getText().to_string())
            } else {
                None
            }
        }

        fn scan_hard(&self, qr_code: &QrCode) -> Option<String> {
            for size_multiplier in 1..=20 {
                let read_result = self.rxing_scan(&qr_code, size_multiplier);

                if read_result.is_some() {
                    return read_result;
                }
            }
            for size_multiplier in 1..=20 {
                let read_result = self.wechat_scan(&qr_code, size_multiplier);

                if read_result.is_some() {
                    return read_result;
                }
            }

            None
        }
    }

    #[test]
    fn probe_matches_generate_at_pinned_version() {
        let styling_with_rotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, true);
        let styling = ShapeStylingInput::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0);
        let white_styling = ShapeStylingInput::new(Color::WHITE, 0.0, 0.0, 0.0, 0.0);

        let image_data = Some(ImageData::new_svg(
            include_str!("./fixtures/wifi-svg-url.svg"),
            &include_bytes!("./fixtures/wifi-svg-alpha.bin")[..],
            193,
            150,
        ));

        for version_number in [3u8, 6] {
            let version = Version::try_from(version_number).unwrap();
            let fraction = QrCode::probe_max_image_fraction(
                &GenerateQrCodeInput {
                    encoding: EncodingOptions {
                        error_correction_level: ErrorCorrectionLevel::Q,
                        auto_upgrade_error_correction_level: true,
                        mask_pattern: None,
                        segmentation: Segmentation::Optimal,
                        auto_capitalize_domain: false,
                        ..EncodingOptions::default()
                    },
                    style: Style {
                        finder_outer: styling_with_rotation.clone(),
                        round_bottom_right: false,
                        ..Style::default()
                    },
                    image: Some(ImageConfig {
                        max_image_size: 1.0,
                        image_margin: 0.05,
                        fixed_image_width: None,
                    }),
                    ..GenerateQrCodeInput::new(InputData::Text(
                        "https://calvin.sh/tools/qr".to_string(),
                    ))
                },
                version,
                image_data.as_ref(),
            )
            .unwrap();

            let generated = QrCode::new(
                &GenerateQrCodeInput {
                    data: InputData::Text("https://calvin.sh/tools/qr".to_string()),
                    fnc1: None,
                    structured_append: None,
                    encoding: EncodingOptions {
                        min_version: version,
                        error_correction_level: ErrorCorrectionLevel::Q,
                        auto_upgrade_error_correction_level: true,
                        mask_pattern: None,
                        segmentation: Segmentation::Optimal,
                        auto_capitalize_domain: false,
                        auto_eci: false,
                        kanji_mode: crate::generate::input::KanjiMode::Auto,
                    },
                    style: Style {
                        finder_outer: styling_with_rotation.clone(),
                        finder_inner: styling_with_rotation.clone(),
                        alignment_outer: styling_with_rotation.clone(),
                        alignment_inner: styling_with_rotation.clone(),
                        alignment_center_outer: styling.clone(),
                        alignment_center_inner: styling.clone(),
                        modules: styling.clone(),
                        modules_neighbor_style: ModuleRectNeighborStyle::Individual,
                        background: white_styling.clone(),
                        background_padding: 1.0,
                        round_bottom_right: false,
                    },
                    svg: SvgOptions {
                        with_overlay: false,
                        minify: false,
                        assume_default_colors: false,
                    },
                    image: Some(ImageConfig {
                        max_image_size: 1.0,
                        image_margin: 0.05,
                        fixed_image_width: None,
                    }),
                },
                image_data.as_ref(),
            )
            .unwrap();

            assert_eq!(generated.version, version);
            let generated_image = generated.rects.image.as_ref().unwrap();
            let probed_width = fraction * version.pixel_size() as f32;
            // the probe searches at a coarser precision (0.001 of the qr code
            // size) so it may stop up to one probe unit below the generate
            let difference = generated_image.width - probed_width;
            assert!(
                difference >= -1e-3 && difference <= 0.001 * version.pixel_size() as f32 + 1e-3,
                "version {version_number}: probe found width {probed_width} but generate \
                 found {}",
                generated_image.width,
            );
            assert!(fraction > 0.0);
        }

        // when the data cannot fit in the pinned version the probe must error
        assert!(
            QrCode::probe_max_image_fraction(
                &GenerateQrCodeInput {
                    encoding: EncodingOptions {
                        error_correction_level: ErrorCorrectionLevel::Q,
                        auto_upgrade_error_correction_level: true,
                        mask_pattern: None,
                        segmentation: Segmentation::Optimal,
                        auto_capitalize_domain: false,
                        ..EncodingOptions::default()
                    },
                    style: Style {
                        finder_outer: styling_with_rotation.clone(),
                        round_bottom_right: false,
                        ..Style::default()
                    },
                    image: Some(ImageConfig {
                        max_image_size: 1.0,
                        image_margin: 0.05,
                        fixed_image_width: None,
                    }),
                    ..GenerateQrCodeInput::new(InputData::Text(
                        "https://calvin.sh/tools/qr".to_string()
                    ))
                },
                Version::V1,
                image_data.as_ref()
            )
            .is_err()
        );
    }

    /// The same logo drawing must scale into the logo box identically whether
    /// the root svg declares its size as width and height, as a viewBox, or
    /// as both. Roots without a viewBox rely on the embedder deriving one:
    /// a nested svg never scales its content otherwise.
    #[test]
    fn svg_logo_scales_the_same_for_every_intrinsic_size_style() {
        let logo_body = r#"<circle cx="20" cy="20" r="12" fill="red"/>"#;
        let variants = [
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40">{logo_body}</svg>"#
            ),
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40">{logo_body}</svg>"#
            ),
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 40 40">{logo_body}</svg>"#
            ),
        ];
        let alpha_data = vec![255u8; 40 * 40];
        let styling_with_rotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, true);
        let styling = ShapeStylingInput::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0);

        let pixmaps = variants
            .iter()
            .map(|logo_svg| {
                let image_data = Some(ImageData::new_svg(logo_svg, &alpha_data, 40, 40));
                let qr_code = QrCode::new(
                    &GenerateQrCodeInput {
                        data: InputData::Text("https://calvin.sh/tools/qr".to_string()),
                        fnc1: None,
                        structured_append: None,
                        encoding: EncodingOptions {
                            min_version: Version::V1,
                            error_correction_level: ErrorCorrectionLevel::M,
                            auto_upgrade_error_correction_level: true,
                            mask_pattern: None,
                            segmentation: Segmentation::Optimal,
                            auto_capitalize_domain: false,
                            auto_eci: false,
                            kanji_mode: crate::generate::input::KanjiMode::Auto,
                        },
                        style: Style {
                            finder_outer: styling_with_rotation.clone(),
                            finder_inner: styling_with_rotation.clone(),
                            alignment_outer: styling_with_rotation.clone(),
                            alignment_inner: styling_with_rotation.clone(),
                            alignment_center_outer: styling.clone(),
                            alignment_center_inner: styling.clone(),
                            modules: styling.clone(),
                            modules_neighbor_style: ModuleRectNeighborStyle::Individual,
                            background: ShapeStylingInput::new(Color::WHITE, 0.0, 0.0, 0.0, 0.0),
                            background_padding: 1.0,
                            round_bottom_right: false,
                        },
                        svg: SvgOptions {
                            with_overlay: false,
                            minify: false,
                            assume_default_colors: false,
                        },
                        image: Some(ImageConfig {
                            max_image_size: 0.6,
                            image_margin: 0.05,
                            fixed_image_width: None,
                        }),
                    },
                    image_data.as_ref(),
                )
                .unwrap();
                (
                    serde_json::to_string(&qr_code.rects.image).unwrap(),
                    qr_code.to_pixmap(Some(400)),
                )
            })
            .collect::<Vec<_>>();

        let (image_rect, reference_pixmap) = &pixmaps[0];
        assert_ne!(
            image_rect, "null",
            "the logo must actually be embedded for this test to mean anything",
        );

        // the circle center sits at the middle of the logo box, which is the
        // middle of the code; a root without scaling draws the circle at
        // 40 units instead, leaving this pixel white
        let center_offset = (200 * 400 + 200) * 4;
        let center_pixel = &reference_pixmap.data()[center_offset..center_offset + 4];
        assert_eq!(center_pixel, [255, 0, 0, 255], "logo must fill its box");

        for (variant_index, (variant_image_rect, variant_pixmap)) in
            pixmaps.iter().enumerate().skip(1)
        {
            assert_eq!(
                variant_image_rect, image_rect,
                "variant {variant_index} placed the logo differently",
            );
            assert_eq!(
                variant_pixmap.data(),
                reference_pixmap.data(),
                "variant {variant_index} rendered differently",
            );
        }
    }

    #[test]
    fn test_basic_generate_qr_code() {
        let black_styling_with_rotation: ShapeStylingInputWithRotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, true);
        let black_styling: ShapeStylingInput =
            ShapeStylingInput::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0);
        let white_styling: ShapeStylingInput =
            ShapeStylingInput::new(Color::WHITE, 0.0, 0.0, 0.0, 0.0);

        let data = "🌀";
        let start_time = std::time::Instant::now();
        let result = QrCode::new(
            &GenerateQrCodeInput {
                data: InputData::Text(data.to_string()),
                fnc1: None,
                structured_append: None,
                encoding: EncodingOptions {
                    min_version: Version::V1,
                    error_correction_level: ErrorCorrectionLevel::L,
                    auto_upgrade_error_correction_level: true,
                    mask_pattern: None,
                    segmentation: Segmentation::Optimal,
                    auto_capitalize_domain: false,
                    auto_eci: false,
                    kanji_mode: crate::generate::input::KanjiMode::Auto,
                },
                style: Style {
                    finder_outer: black_styling_with_rotation.clone(),
                    finder_inner: black_styling_with_rotation.clone(),
                    alignment_outer: black_styling_with_rotation.clone(),
                    alignment_inner: black_styling_with_rotation.clone(),
                    alignment_center_outer: black_styling.clone(),
                    alignment_center_inner: black_styling.clone(),
                    modules: ShapeStylingInput::new(Color::BLACK, 0.2, 0.2, 0.2, 0.2),
                    modules_neighbor_style: ModuleRectNeighborStyle::CombinedCurved,
                    background: white_styling.clone(),
                    background_padding: 1.0,
                    round_bottom_right: false,
                },
                svg: SvgOptions {
                    with_overlay: false,
                    minify: false,
                    assume_default_colors: false,
                },
                image: Some(ImageConfig {
                    max_image_size: 1.0,
                    image_margin: 0.0,
                    fixed_image_width: None,
                }),
            },
            Some(&ImageData::new_svg(
                include_str!("./fixtures/wifi-svg-url.svg"),
                &include_bytes!("./fixtures/wifi-svg-alpha.bin")[..],
                193,
                150,
            )),
        );
        println!("Time taken: {:?} ms", start_time.elapsed().as_millis());
        let result = result.unwrap();
        assert_snapshot!(result.svg, @r##"
        <svg xmlns="http://www.w3.org/2000/svg" viewBox="-1 -1 23 23"><rect x="-1" y="-1" width="23" height="23" fill="#ffffff" stroke="none"/><g ><rect x="2" y="2" width="3" height="3" fill="#000000" stroke="none"/><rect x="16" y="2" width="3" height="3" fill="#000000" stroke="none"/><rect x="2" y="16" width="3" height="3" fill="#000000" stroke="none"/></g><g ><rect x="0.5" y="0.5" width="6" height="6" fill="none" stroke="#000000" stroke-width="1"/><rect x="14.5" y="0.5" width="6" height="6" fill="none" stroke="#000000" stroke-width="1"/><rect x="0.5" y="14.5" width="6" height="6" fill="none" stroke="#000000" stroke-width="1"/></g><g ><path d="M8.2,5A0.2,0.2,0,0,1,8,4.8L8,4.2A0.2,0.2,0,0,1,8.2,4L8.8,4A0.2,0.2,0,0,0,9,3.8L9,1.2A0.2,0.2,0,0,1,9.2,1L9.8,1A0.2,0.2,0,0,0,10,0.8L10,0.2A0.2,0.2,0,0,1,10.2,0L10.8,0A0.2,0.2,0,0,1,11,0.2L11,0.8A0.2,0.2,0,0,0,11.2,1L12.8,1A0.2,0.2,0,0,1,13,1.2L13,6.8A0.2,0.2,0,0,1,12.8,7L12.2,7A0.2,0.2,0,0,1,12,6.8L12,5.2A0.2,0.2,0,0,0,11.8,5L10.2,5A0.2,0.2,0,0,0,10,5.2L10,5.8A0.2,0.2,0,0,1,9.8,6L9.2,6A0.2,0.2,0,0,1,9,5.8L9,5.2A0.2,0.2,0,0,0,8.8,5zM10.2,2A0.2,0.2,0,0,0,10,2.2L10,2.8A0.2,0.2,0,0,0,10.2,3L11.8,3A0.2,0.2,0,0,0,12,2.8L12,2.2A0.2,0.2,0,0,0,11.8,2z" fill="#000000" stroke="none"/><path d="M8,6.2A0.2,0.2,0,0,1,8.2,6L8.8,6A0.2,0.2,0,0,1,9,6.2L9,7.8A0.2,0.2,0,0,1,8.8,8L8.2,8A0.2,0.2,0,0,1,8,7.8z" fill="#000000" stroke="none"/><path d="M10.2,7A0.2,0.2,0,0,1,10,6.8L10,6.2A0.2,0.2,0,0,1,10.2,6L10.8,6A0.2,0.2,0,0,1,11,6.2L11,6.8A0.2,0.2,0,0,1,10.8,7z" fill="#000000" stroke="none"/><path d="M1.2,10A0.2,0.2,0,0,1,1,9.8L1,9.2A0.2,0.2,0,0,1,1.2,9L1.8,9A0.2,0.2,0,0,0,2,8.8L2,8.2A0.2,0.2,0,0,1,2.2,8L3.8,8A0.2,0.2,0,0,1,4,8.2L4,8.8A0.2,0.2,0,0,1,3.8,9L3.2,9A0.2,0.2,0,0,0,3,9.2L3,9.8A0.2,0.2,0,0,1,2.8,10z" fill="#000000" stroke="none"/><path d="M6.2,9A0.2,0.2,0,0,1,6,8.8L6,8.2A0.2,0.2,0,0,1,6.2,8L6.8,8A0.2,0.2,0,0,1,7,8.2L7,8.8A0.2,0.2,0,0,1,6.8,9z" fill="#000000" stroke="none"/><path d="M14.2,9A0.2,0.2,0,0,1,14,8.8L14,8.2A0.2,0.2,0,0,1,14.2,8L14.8,8A0.2,0.2,0,0,1,15,8.2L15,8.8A0.2,0.2,0,0,1,14.8,9z" fill="#000000" stroke="none"/><path d="M16.2,9A0.2,0.2,0,0,1,16,8.8L16,8.2A0.2,0.2,0,0,1,16.2,8L16.8,8A0.2,0.2,0,0,1,17,8.2L17,8.8A0.2,0.2,0,0,1,16.8,9z" fill="#000000" stroke="none"/><path d="M15,9.2A0.2,0.2,0,0,1,15.2,9L15.8,9A0.2,0.2,0,0,1,16,9.2L16,9.8A0.2,0.2,0,0,0,16.2,10L16.8,10A0.2,0.2,0,0,1,17,10.2L17,10.8A0.2,0.2,0,0,1,16.8,11L15.2,11A0.2,0.2,0,0,1,15,10.8z" fill="#000000" stroke="none"/><path d="M17.2,10A0.2,0.2,0,0,1,17,9.8L17,9.2A0.2,0.2,0,0,1,17.2,9L17.8,9A0.2,0.2,0,0,1,18,9.2L18,9.8A0.2,0.2,0,0,1,17.8,10z" fill="#000000" stroke="none"/><path d="M19.2,10A0.2,0.2,0,0,1,19,9.8L19,9.2A0.2,0.2,0,0,1,19.2,9L19.8,9A0.2,0.2,0,0,1,20,9.2L20,9.8A0.2,0.2,0,0,1,19.8,10z" fill="#000000" stroke="none"/><path d="M0.2,11A0.2,0.2,0,0,1,0,10.8L0,10.2A0.2,0.2,0,0,1,0.2,10L0.8,10A0.2,0.2,0,0,1,1,10.2L1,10.8A0.2,0.2,0,0,1,0.8,11z" fill="#000000" stroke="none"/><path d="M2.2,12A0.2,0.2,0,0,1,2,11.8L2,11.2A0.2,0.2,0,0,1,2.2,11L3.8,11A0.2,0.2,0,0,0,4,10.8L4,10.2A0.2,0.2,0,0,1,4.2,10L6.8,10A0.2,0.2,0,0,1,7,10.2L7,10.8A0.2,0.2,0,0,1,6.8,11L6.2,11A0.2,0.2,0,0,0,6,11.2L6,11.8A0.2,0.2,0,0,1,5.8,12L5.2,12A0.2,0.2,0,0,0,5,12.2L5,12.8A0.2,0.2,0,0,1,4.8,13L3.2,13A0.2,0.2,0,0,1,3,12.8L3,12.2A0.2,0.2,0,0,0,2.8,12z" fill="#000000" stroke="none"/><path d="M18,10.2A0.2,0.2,0,0,1,18.2,10L18.8,10A0.2,0.2,0,0,1,19,10.2L19,10.8A0.2,0.2,0,0,0,19.2,11L19.8,11A0.2,0.2,0,0,1,20,11.2L20,11.8A0.2,0.2,0,0,1,19.8,12L19.2,12A0.2,0.2,0,0,0,19,12.2L19,12.8A0.2,0.2,0,0,0,19.2,13L19.8,13A0.2,0.2,0,0,1,20,13.2L20,13.8A0.2,0.2,0,0,1,19.8,14L18.2,14A0.2,0.2,0,0,1,18,13.8z" fill="#000000" stroke="none"/><path d="M6.2,13A0.2,0.2,0,0,1,6,12.8L6,12.2A0.2,0.2,0,0,1,6.2,12L6.8,12A0.2,0.2,0,0,0,7,11.8L7,11.2A0.2,0.2,0,0,1,7.2,11L7.8,11A0.2,0.2,0,0,1,8,11.2L8,11.8A0.2,0.2,0,0,0,8.2,12L8.8,12A0.2,0.2,0,0,1,9,12.2L9,13.8A0.2,0.2,0,0,0,9.2,14L9.8,14A0.2,0.2,0,0,1,10,14.2L10,14.8A0.2,0.2,0,0,1,9.8,15L8.2,15A0.2,0.2,0,0,1,8,14.8L8,13.2A0.2,0.2,0,0,0,7.8,13z" fill="#000000" stroke="none"/><path d="M14,11.2A0.2,0.2,0,0,1,14.2,11L14.8,11A0.2,0.2,0,0,1,15,11.2L15,12.8A0.2,0.2,0,0,1,14.8,13L14.2,13A0.2,0.2,0,0,1,14,12.8z" fill="#000000" stroke="none"/><path d="M0.2,13A0.2,0.2,0,0,1,0,12.8L0,12.2A0.2,0.2,0,0,1,0.2,12L1.8,12A0.2,0.2,0,0,1,2,12.2L2,12.8A0.2,0.2,0,0,1,1.8,13z" fill="#000000" stroke="none"/><path d="M12.2,13A0.2,0.2,0,0,1,12,12.8L12,12.2A0.2,0.2,0,0,1,12.2,12L12.8,12A0.2,0.2,0,0,1,13,12.2L13,12.8A0.2,0.2,0,0,1,12.8,13z" fill="#000000" stroke="none"/><path d="M16.2,13A0.2,0.2,0,0,1,16,12.8L16,12.2A0.2,0.2,0,0,1,16.2,12L16.8,12A0.2,0.2,0,0,1,17,12.2L17,12.8A0.2,0.2,0,0,1,16.8,13z" fill="#000000" stroke="none"/><path d="M9.2,17A0.2,0.2,0,0,1,9,16.8L9,16.2A0.2,0.2,0,0,1,9.2,16L9.8,16A0.2,0.2,0,0,0,10,15.8L10,15.2A0.2,0.2,0,0,1,10.2,15L10.8,15A0.2,0.2,0,0,0,11,14.8L11,13.2A0.2,0.2,0,0,1,11.2,13L11.8,13A0.2,0.2,0,0,1,12,13.2L12,13.8A0.2,0.2,0,0,0,12.2,14L14.8,14A0.2,0.2,0,0,1,15,14.2L15,14.8A0.2,0.2,0,0,1,14.8,15L14.2,15A0.2,0.2,0,0,0,14,15.2L14,16.8A0.2,0.2,0,0,1,13.8,17L13.2,17A0.2,0.2,0,0,1,13,16.8L13,15.2A0.2,0.2,0,0,0,12.8,15L12.2,15A0.2,0.2,0,0,0,12,15.2L12,15.8A0.2,0.2,0,0,1,11.8,16L11.2,16A0.2,0.2,0,0,0,11,16.2L11,16.8A0.2,0.2,0,0,0,11.2,17L12.8,17A0.2,0.2,0,0,1,13,17.2L13,18.8A0.2,0.2,0,0,1,12.8,19L12.2,19A0.2,0.2,0,0,1,12,18.8L12,18.2A0.2,0.2,0,0,0,11.8,18L11.2,18A0.2,0.2,0,0,0,11,18.2L11,18.8A0.2,0.2,0,0,0,11.2,19L11.8,19A0.2,0.2,0,0,1,12,19.2L12,19.8A0.2,0.2,0,0,0,12.2,20L13.8,20A0.2,0.2,0,0,0,14,19.8L14,17.2A0.2,0.2,0,0,1,14.2,17L14.8,17A0.2,0.2,0,0,1,15,17.2L15,19.8A0.2,0.2,0,0,0,15.2,20L15.8,20A0.2,0.2,0,0,1,16,20.2L16,20.8A0.2,0.2,0,0,1,15.8,21L11.2,21A0.2,0.2,0,0,1,11,20.8L11,20.2A0.2,0.2,0,0,0,10.8,20L10.2,20A0.2,0.2,0,0,0,10,20.2L10,20.8A0.2,0.2,0,0,1,9.8,21L9.2,21A0.2,0.2,0,0,1,9,20.8L9,19.2A0.2,0.2,0,0,1,9.2,19L9.8,19A0.2,0.2,0,0,0,10,18.8L10,17.2A0.2,0.2,0,0,0,9.8,17z" fill="#000000" stroke="none"/><path d="M15.2,14A0.2,0.2,0,0,1,15,13.8L15,13.2A0.2,0.2,0,0,1,15.2,13L15.8,13A0.2,0.2,0,0,1,16,13.2L16,13.8A0.2,0.2,0,0,1,15.8,14z" fill="#000000" stroke="none"/><path d="M16.2,15A0.2,0.2,0,0,1,16,14.8L16,14.2A0.2,0.2,0,0,1,16.2,14L16.8,14A0.2,0.2,0,0,1,17,14.2L17,14.8A0.2,0.2,0,0,1,16.8,15z" fill="#000000" stroke="none"/><path d="M20.2,15A0.2,0.2,0,0,1,20,14.8L20,14.2A0.2,0.2,0,0,1,20.2,14L20.8,14A0.2,0.2,0,0,1,21,14.2L21,14.8A0.2,0.2,0,0,1,20.8,15z" fill="#000000" stroke="none"/><path d="M17.2,17A0.2,0.2,0,0,1,17,16.8L17,16.2A0.2,0.2,0,0,1,17.2,16L17.8,16A0.2,0.2,0,0,1,18,16.2L18,16.8A0.2,0.2,0,0,1,17.8,17z" fill="#000000" stroke="none"/><path d="M19,16.2A0.2,0.2,0,0,1,19.2,16L20.8,16A0.2,0.2,0,0,1,21,16.2L21,16.8A0.2,0.2,0,0,1,20.8,17L20.2,17A0.2,0.2,0,0,0,20,17.2L20,17.8A0.2,0.2,0,0,1,19.8,18L19.2,18A0.2,0.2,0,0,1,19,17.8z" fill="#000000" stroke="none"/><path d="M8,17.2A0.2,0.2,0,0,1,8.2,17L8.8,17A0.2,0.2,0,0,1,9,17.2L9,18.8A0.2,0.2,0,0,1,8.8,19L8.2,19A0.2,0.2,0,0,1,8,18.8z" fill="#000000" stroke="none"/><path d="M16,17.2A0.2,0.2,0,0,1,16.2,17L16.8,17A0.2,0.2,0,0,1,17,17.2L17,18.8A0.2,0.2,0,0,0,17.2,19L17.8,19A0.2,0.2,0,0,1,18,19.2L18,19.8A0.2,0.2,0,0,1,17.8,20L16.2,20A0.2,0.2,0,0,1,16,19.8z" fill="#000000" stroke="none"/><path d="M18.2,19A0.2,0.2,0,0,1,18,18.8L18,18.2A0.2,0.2,0,0,1,18.2,18L18.8,18A0.2,0.2,0,0,1,19,18.2L19,18.8A0.2,0.2,0,0,1,18.8,19z" fill="#000000" stroke="none"/><path d="M20.2,20A0.2,0.2,0,0,1,20,19.8L20,19.2A0.2,0.2,0,0,1,20.2,19L20.8,19A0.2,0.2,0,0,1,21,19.2L21,19.8A0.2,0.2,0,0,1,20.8,20z" fill="#000000" stroke="none"/></g><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 446 347" fill="none" x="7" y="7.779793" width="7" height="5.4404144"><path
            d="M133.297 206.249c63.16-41.611 115.947-41.611 179.107 0m-271.977-92.87c111.831-96.698 253.123-96.606 364.847 0"
            stroke="black" stroke-width="80" stroke-linecap="round" /><path
            d="M222.85 346.278c22.091 0 40-17.908 40-40 0-22.091-17.909-40-40-40s-40 17.909-40 40c0 22.092 17.909 40 40 40Z"
            fill="black" /></svg></svg>
        "##);
        println!("{}", result.svg);

        let scanner = Scanner::new();
        assert_eq!(scanner.scan_hard(&result).unwrap(), data);
    }

    #[test]
    fn test_segments_generate_qr_code() {
        let black_styling_with_rotation: ShapeStylingInputWithRotation =
            ShapeStylingInputWithRotation::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0, true);
        let black_styling: ShapeStylingInput =
            ShapeStylingInput::new(Color::BLACK, 0.0, 0.0, 0.0, 0.0);
        let white_styling: ShapeStylingInput =
            ShapeStylingInput::new(Color::WHITE, 0.0, 0.0, 0.0, 0.0);

        let start_time = std::time::Instant::now();
        let result = QrCode::new(
            &GenerateQrCodeInput {
                data: InputData::Segments(vec![
                    InputSegment::Byte(
                        b"https://www.instagram.com/instagram?utm_source=qr".to_vec(),
                    ),
                    InputSegment::Alphanumeric("TEST".to_string()),
                    InputSegment::Numeric("1234567890".to_string()),
                ]),
                fnc1: None,
                structured_append: None,
                encoding: EncodingOptions {
                    min_version: Version::V1,
                    error_correction_level: ErrorCorrectionLevel::L,
                    auto_upgrade_error_correction_level: true,
                    mask_pattern: None,
                    segmentation: Segmentation::Optimal,
                    auto_capitalize_domain: false,
                    auto_eci: false,
                    kanji_mode: crate::generate::input::KanjiMode::Auto,
                },
                style: Style {
                    finder_outer: black_styling_with_rotation.clone(),
                    finder_inner: black_styling_with_rotation.clone(),
                    alignment_outer: black_styling_with_rotation.clone(),
                    alignment_inner: black_styling_with_rotation.clone(),
                    alignment_center_outer: black_styling.clone(),
                    alignment_center_inner: black_styling.clone(),
                    modules: ShapeStylingInput::new(Color::BLACK, 0.2, 0.2, 0.2, 0.2),
                    modules_neighbor_style: ModuleRectNeighborStyle::CombinedCurved,
                    background: white_styling.clone(),
                    background_padding: 1.0,
                    round_bottom_right: false,
                },
                svg: SvgOptions {
                    with_overlay: false,
                    minify: false,
                    assume_default_colors: false,
                },
                image: Some(ImageConfig {
                    max_image_size: 1.0,
                    image_margin: 0.0,
                    fixed_image_width: None,
                }),
            },
            Some(&ImageData::new_svg(
                include_str!("./fixtures/wifi-svg-url.svg"),
                &include_bytes!("./fixtures/wifi-svg-alpha.bin")[..],
                193,
                150,
            )),
        );
        println!("Time taken: {:?} ms", start_time.elapsed().as_millis());
        let result = result.unwrap();
        let scanner = Scanner::new();
        assert_eq!(
            scanner.scan_hard(&result).unwrap(),
            "https://www.instagram.com/instagram?utm_source=qrTEST1234567890"
        );
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig {
            timeout: 60000,
            .. ProptestConfig::default()
        })]
        #[test]
        #[ignore]
        fn fuzz_generate_qr_code(
            finder_outer_top_left_radius in 0.0f32..=3.5,
            finder_outer_top_right_radius in 0.0f32..=3.5,
            finder_outer_bottom_right_radius in 0.0f32..=3.5,
            finder_outer_bottom_left_radius in 0.0f32..=3.5,
            finder_outer_rotate: bool,
            finder_inner_top_left_radius in 0.0f32..=1.5,
            finder_inner_top_right_radius in 0.0f32..=1.5,
            finder_inner_bottom_right_radius in 0.0f32..=1.5,
            finder_inner_bottom_left_radius in 0.0f32..=1.5,
            finder_inner_rotate: bool,
            alignment_outer_top_left_radius in 0.0f32..=2.5,
            alignment_outer_top_right_radius in 0.0f32..=2.5,
            alignment_outer_bottom_right_radius in 0.0f32..=2.5,
            alignment_outer_bottom_left_radius in 0.0f32..=2.5,
            alignment_outer_rotate: bool,
            alignment_inner_top_left_radius in 0.0f32..=1.0,
            alignment_inner_top_right_radius in 0.0f32..=1.0,
            alignment_inner_bottom_right_radius in 0.0f32..=1.0,
            alignment_inner_bottom_left_radius in 0.0f32..=1.0,
            alignment_inner_rotate: bool,
            alignment_center_outer_top_left_radius in 0.0f32..=2.5,
            alignment_center_outer_top_right_radius in 0.0f32..=2.5,
            alignment_center_outer_bottom_right_radius in 0.0f32..=2.5,
            alignment_center_outer_bottom_left_radius in 0.0f32..=2.5,
            alignment_center_inner_top_left_radius in 0.0f32..=1.0,
            alignment_center_inner_top_right_radius in 0.0f32..=1.0,
            alignment_center_inner_bottom_right_radius in 0.0f32..=1.0,
            alignment_center_inner_bottom_left_radius in 0.0f32..=1.0,
            modules_styling_top_left_radius in 0.0f32..=1.0,
            modules_styling_top_right_radius in 0.0f32..=1.0,
            modules_styling_bottom_right_radius in 0.0f32..=1.0,
            modules_styling_bottom_left_radius in 0.0f32..=1.0,
            background_styling_top_left_radius in 0.0f32..=10.0,
            background_styling_top_right_radius in 0.0f32..=10.0,
            background_styling_bottom_right_radius in 0.0f32..=10.0,
            background_styling_bottom_left_radius in 0.0f32..=10.0,
            version_number in 1u8..=40,
            error_correction_level_number in 0usize..4,
            auto_upgrade_error_correction_level: bool,
            mask_pattern_number in 0usize..8,
            mix_encoding: bool,
            modules_neighbor_style_number in 0usize..3,
            background_padding in 1.0f32..=10.0,
            svg_with_overlay: bool,
            svg_minify: bool,
            svg_assume_default_colors: bool,
            round_bottom_right: bool,
            image_size in 0.0f32..=1.0,
            image_margin in 0.0f32..=10.0,
            data in "\\PC*",
        ) {
            let result = QrCode::new(&GenerateQrCodeInput {
        data: InputData::Text(data.to_string()),
        fnc1: None,
        structured_append: None,
        encoding: EncodingOptions {
            auto_capitalize_domain: false,
            auto_eci: false,
            kanji_mode: crate::generate::input::KanjiMode::Auto,
            min_version: Version::try_from(version_number).unwrap(),
            error_correction_level: ErrorCorrectionLevel::VARIANTS[error_correction_level_number],
            auto_upgrade_error_correction_level: auto_upgrade_error_correction_level,
            mask_pattern: if mask_pattern_number == 8 {
                    None
                } else {
                    Some(MaskPattern::VARIANTS[mask_pattern_number])
                },
            segmentation: if mix_encoding { Segmentation::Optimal } else { Segmentation::Uniform },
        },
        style: Style {
            finder_outer: ShapeStylingInputWithRotation::new(
                    Color::BLACK,
                    finder_outer_top_left_radius,
                    finder_outer_top_right_radius,
                    finder_outer_bottom_right_radius,
                    finder_outer_bottom_left_radius,
                    finder_outer_rotate,
                ),
            finder_inner: ShapeStylingInputWithRotation::new(
                    Color::BLACK,
                    finder_inner_top_left_radius,
                    finder_inner_top_right_radius,
                    finder_inner_bottom_right_radius,
                    finder_inner_bottom_left_radius,
                    finder_inner_rotate,
                ),
            alignment_outer: ShapeStylingInputWithRotation::new(
                    Color::BLACK,
                    alignment_outer_top_left_radius,
                    alignment_outer_top_right_radius,
                    alignment_outer_bottom_right_radius,
                    alignment_outer_bottom_left_radius,
                    alignment_outer_rotate,
                ),
            alignment_inner: ShapeStylingInputWithRotation::new(
                    Color::BLACK,
                    alignment_inner_top_left_radius,
                    alignment_inner_top_right_radius,
                    alignment_inner_bottom_right_radius,
                    alignment_inner_bottom_left_radius,
                    alignment_inner_rotate,
                ),
            alignment_center_outer: ShapeStylingInput::new(
                    Color::BLACK,
                    alignment_center_outer_top_left_radius,
                    alignment_center_outer_top_right_radius,
                    alignment_center_outer_bottom_right_radius,
                    alignment_center_outer_bottom_left_radius,
                ),
            alignment_center_inner: ShapeStylingInput::new(
                    Color::BLACK,
                    alignment_center_inner_top_left_radius,
                    alignment_center_inner_top_right_radius,
                    alignment_center_inner_bottom_right_radius,
                    alignment_center_inner_bottom_left_radius,
                ),
            modules: ShapeStylingInput::new(
                    Color::BLACK,
                    modules_styling_top_left_radius,
                    modules_styling_top_right_radius,
                    modules_styling_bottom_right_radius,
                    modules_styling_bottom_left_radius,
                ),
            modules_neighbor_style: ModuleRectNeighborStyle::VARIANTS[modules_neighbor_style_number],
            background: ShapeStylingInput::new(
                    Color::WHITE,
                    background_styling_top_left_radius,
                    background_styling_top_right_radius,
                    background_styling_bottom_right_radius,
                    background_styling_bottom_left_radius,
                ),
            background_padding: background_padding,
            round_bottom_right: round_bottom_right,
        },
        svg: SvgOptions {
            with_overlay: svg_with_overlay,
            minify: svg_minify,
            assume_default_colors: svg_assume_default_colors,
        },
        image: Some(ImageConfig {
                    max_image_size: image_size,
                    image_margin: image_margin,
                    fixed_image_width: None,
                }),
    }, Some(&ImageData::new_svg(
                    include_str!("./fixtures/wifi-svg-url.svg"),
                    &include_bytes!("./fixtures/wifi-svg-alpha.bin")[..],
                    193,
                    150,
                )));

            if data.is_empty() {
                prop_assert!(result.is_err());
                return Ok(());
            }

            let result = result.unwrap();

            let scanner = Scanner::new();

            let Some(read_result) = scanner.scan_hard(&result) else {
                let error_message = format!("Failed to read qr code\nSVG:\n{}",  result.svg);
                return Err(TestCaseError::Fail(error_message.into()))
            };

            prop_assert_eq!(data, read_result);
        }
    }
}
