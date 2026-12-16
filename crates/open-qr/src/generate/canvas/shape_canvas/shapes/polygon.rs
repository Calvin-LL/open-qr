use super::{
    super::{
        color::Color,
        svg::{SvgColor, SvgNumCache, write_small_uint_buf, write_svg_num},
    },
    ColoringStyle, CornerRadius, RoundedVertex, Vertex, VertexLike,
    rectangle::Rectangle,
};
use i_overlay::{core::fill_rule::FillRule, float::simplify::SimplifyShape};
use itertools::Itertools;
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

/// Lookup from a vertex position to the hole rectangle vertices at that
/// position, each tagged with its insertion order across all hole rectangles.
pub type HoleVertexLookup = HashMap<Vertex, Vec<(u32, RoundedVertex)>>;

#[derive(Debug, Clone, PartialEq)]
pub struct Polygon {
    contours: Vec<Vec<RoundedVertex>>,
    color: Option<Color>,
    coloring_style: ColoringStyle,
    rotation_octant: i8,
}

impl Polygon {
    pub fn new(
        contours: Vec<Vec<RoundedVertex>>,
        color: Option<Color>,
        coloring_style: ColoringStyle,
        rotation_octant: i8,
    ) -> Self {
        Self {
            contours,
            color,
            coloring_style,
            rotation_octant,
        }
    }
}

impl Polygon {
    pub fn merge_polygons(polygons: &[&Polygon]) -> Vec<Polygon> {
        // group by style while keeping the first appearance order of each
        // group, so the output order is deterministic
        let mut grouped_polygons: Vec<((Option<Color>, ColoringStyle, i8), Vec<&Polygon>)> =
            Vec::new();
        for polygon in polygons {
            let key = (
                polygon.color,
                polygon.coloring_style,
                polygon.rotation_octant,
            );
            match grouped_polygons
                .iter_mut()
                .find(|(group_key, _)| *group_key == key)
            {
                Some((_, group)) => group.push(polygon),
                None => grouped_polygons.push((key, vec![polygon])),
            }
        }

        let mut merged_polygons = Vec::new();

        for ((color, coloring_style, rotation_octant), polygons) in grouped_polygons {
            let contours = polygons
                .iter()
                .flat_map(|polygon| polygon.contours.clone())
                .collect::<Vec<_>>();

            merged_polygons.push(Polygon::new(
                contours,
                color,
                coloring_style,
                rotation_octant,
            ));
        }

        merged_polygons
    }
}

impl Polygon {
    /// Creates a new polygon from the given polygons.
    /// The polygons must have the same color
    /// The polygons must have ColoringStyle::Fill
    /// The polygons must have 0 corner radius
    pub fn from_polygons(polygons: &[Polygon]) -> Self {
        debug_assert!(
            polygons.iter().all(|p| p.color == polygons[0].color),
            "All polygons must have the same color"
        );
        debug_assert!(
            polygons
                .iter()
                .all(|r| r.coloring_style == ColoringStyle::Fill),
            "All polygons must have the same coloring style"
        );
        debug_assert!(
            polygons.iter().all(|p| p
                .contours
                .iter()
                .all(|c| c.iter().all(|v| v.radius() == 0.0))),
            "All polygons must have 0 corner radius"
        );

        // iOverlay only takes vecs of vecs of vecs of [x, y]
        let i_overlay_polygons = polygons
            .iter()
            .map(|p| {
                p.contours
                    .iter()
                    .map(|c| c.iter().map(|v| [v.x(), v.y()]).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let simplified_polygons = i_overlay_polygons
            .simplify_shape(FillRule::NonZero)
            .into_iter();
        let contours = simplified_polygons
            .into_iter()
            .flatten()
            .map(|contour| {
                contour
                    .into_iter()
                    .map(|v| RoundedVertex::new(v[0], v[1], 0.0))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        Polygon {
            contours,
            color: polygons[0].color,
            coloring_style: ColoringStyle::Fill,
            rotation_octant: 0,
        }
    }

    /// Creates a new polygon from the given stroked rectangle.
    /// - `filled`: if true, the resulting polygon is meant to be filled
    ///             if false, the resulting polygon is meant to be stroked
    pub fn from_stroked_rectangle(rectangle: &Rectangle, filled: bool) -> Self {
        assert!(
            rectangle.coloring_style() != ColoringStyle::Fill,
            "The rectangle must have ColoringStyle::StrokeCenter, ColoringStyle::StrokeOutside, or ColoringStyle::StrokeInside"
        );

        if filled {
            let (inside_vertices, outside_vertices) = rectangle.stroke_vertices();
            let contours = vec![
                outside_vertices.to_vec(),
                inside_vertices
                    .into_iter()
                    .rev()
                    .map(|v| v.negated_radius())
                    .collect(),
            ];

            Polygon {
                contours,
                color: rectangle.color(),
                coloring_style: ColoringStyle::Fill,
                rotation_octant: 0,
            }
        } else {
            let center_rectangle = rectangle.with_stroke_style(ColoringStyle::StrokeCenter(
                rectangle.coloring_style().stroke_width(),
            ));

            Polygon {
                contours: vec![center_rectangle.vertices().to_vec()],
                color: center_rectangle.color(),
                coloring_style: center_rectangle.coloring_style(),
                rotation_octant: center_rectangle.rotation_octant(),
            }
        }
    }

    /// Builds the lookup used by `from_rectangles` to resolve hole rectangle
    /// vertices by position without scanning every hole rectangle per call.
    pub fn hole_vertex_lookup(
        hole_rectangles: impl IntoIterator<Item = Rectangle>,
    ) -> HoleVertexLookup {
        let mut lookup = HoleVertexLookup::new();
        let mut order = 0u32;
        for rectangle in hole_rectangles {
            for vertex in rectangle.vertices() {
                lookup
                    .entry(vertex.vertex())
                    .or_default()
                    .push((order, vertex));
                order += 1;
            }
        }
        lookup
    }

    /// Creates a new polygon from the given rectangles.
    /// The rectangles must have the same color
    /// The rectangles must have ColoringStyle::Fill
    /// The rectangles must have shared edges.
    /// The shared edges with rounded corners are removed
    ///
    /// - `keep_concave_rounded`: if true, the concave rounded vertices are kept
    pub fn from_rectangles(
        rectangles: &[Rectangle],
        keep_concave_rounded: bool,
        hole_vertices: Option<&HoleVertexLookup>,
    ) -> Self {
        debug_assert!(
            rectangles
                .iter()
                .all(|r| r.color() == rectangles[0].color()),
            "All rectangles must have the same color"
        );
        debug_assert!(
            rectangles
                .iter()
                .all(|r| r.coloring_style() == ColoringStyle::Fill),
            "All rectangles must have the same coloring style"
        );
        debug_assert!(
            rectangles.len() == 1 || rectangles.iter().all(|r| r.rotation_octant() == 0),
            "All rectangles must not be rotated"
        );

        if let [rectangle] = rectangles {
            return Polygon {
                contours: vec![vec![
                    rectangle.bottom_left(),
                    rectangle.top_left(),
                    rectangle.top_right(),
                    rectangle.bottom_right(),
                ]],
                color: rectangle.color(),
                coloring_style: rectangle.coloring_style(),
                rotation_octant: rectangle.rotation_octant(),
            };
        }

        // all the vertices that has appeared in 3 or more rectangles are fully inside
        let mut seen_vertices = HashMap::<Vertex, u8>::new();
        let mut inside_vertices = HashSet::<Vertex>::new();
        let mut vertices = HashMap::new();
        for rectangle in rectangles {
            for vertex in rectangle.vertices() {
                let count = seen_vertices.entry(vertex.vertex()).or_insert(0);
                *count += 1;

                if *count >= 3 {
                    inside_vertices.insert(vertex.vertex());
                }

                vertices.insert(vertex.vertex().to_precision(6), vertex);
            }
        }
        if let Some(hole_vertices) = hole_vertices {
            // only hole vertices sitting on a fully inside vertex matter, so look
            // them up by position instead of scanning every hole rectangle, and
            // replay the matches in their original insertion order
            let mut matching_hole_vertices = Vec::new();
            for (position, count) in &seen_vertices {
                if *count >= 3
                    && let Some(entries) = hole_vertices.get(position)
                {
                    matching_hole_vertices.extend_from_slice(entries);
                }
            }
            matching_hole_vertices.sort_unstable_by_key(|(order, _)| *order);
            for (_, vertex) in matching_hole_vertices {
                vertices.insert(vertex.vertex().to_precision(6), vertex);
            }
        }

        // iOverlay only takes vecs of vecs of [x, y]
        let i_overlay_rects = rectangles
            .iter()
            .map(|r| {
                r.vertices()
                    .iter()
                    .map(|v| [v.x(), v.y()])
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let simplified_polygon = i_overlay_rects
            .simplify_shape(FillRule::NonZero)
            .into_iter()
            .exactly_one()
            .unwrap();
        let contours = simplified_polygon
            .into_iter()
            .map(|contour| {
                contour
                    .into_iter()
                    .map(|v| {
                        let rounded_vertex = vertices
                            .get(&Vertex::new(v[0], v[1]).to_precision(6))
                            .expect("simplified vertex must match a source rectangle vertex");
                        if inside_vertices.contains(&rounded_vertex.vertex()) {
                            if keep_concave_rounded {
                                rounded_vertex.negated_radius()
                            } else {
                                rounded_vertex.with_radius(0.0)
                            }
                        } else {
                            *rounded_vertex
                        }
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        Polygon {
            contours,
            color: rectangles[0].color(),
            coloring_style: rectangles[0].coloring_style(),
            rotation_octant: rectangles[0].rotation_octant(),
        }
    }

    /// Shifts the rectangle by the given offset.
    pub fn shift(&mut self, offset: Vertex) {
        self.contours.iter_mut().for_each(|contour| {
            contour.iter_mut().for_each(|corner| {
                corner.shift(offset);
            });
        });
    }

    pub(crate) fn estimated_svg_len(&self) -> usize {
        let vertex_count: usize = self.contours.iter().map(Vec::len).sum();
        vertex_count * 28 + 48
    }

    pub(crate) fn has_non_empty_contour(&self) -> bool {
        self.contours.iter().any(|contour| !contour.is_empty())
    }

    fn write_contours_svg(&self, output: &mut String, writer: &mut PolygonSvgWriter) {
        for contour in &self.contours {
            let len = contour.len();
            if len == 0 {
                continue;
            }
            for index in 0..len {
                let current = &contour[index];
                let radius = current.radius();
                let cmd = if index == 0 { b'M' } else { b'L' };

                if radius == 0.0 {
                    let x = current.vertex.x();
                    let y = current.vertex.y();
                    if x >= 0.0
                        && x < 1000.0
                        && x == x.trunc()
                        && y >= 0.0
                        && y < 1000.0
                        && y == y.trunc()
                    {
                        let mut buf = [0u8; 10];
                        buf[0] = cmd;
                        let mut pos = 1 + write_small_uint_buf(&mut buf[1..], x as u32);
                        buf[pos] = b',';
                        pos += 1;
                        pos += write_small_uint_buf(&mut buf[pos..], y as u32);
                        // SAFETY: buf[..pos] is valid ASCII.
                        output.push_str(unsafe { std::str::from_utf8_unchecked(&buf[..pos]) });
                    } else {
                        output.push(cmd as char);
                        writer.num_cache.write_num(output, x);
                        output.push(',');
                        writer.num_cache.write_num(output, y);
                    }
                    continue;
                }

                let last = &contour[if index == 0 { len - 1 } else { index - 1 }];
                let next = &contour[if index + 1 == len { 0 } else { index + 1 }];
                let abs_radius = radius.abs();
                let relative_to_last = current.vertex.relative_to(&last.vertex).unwrap();
                let moved_current = current
                    .vertex()
                    .moved_away_from(abs_radius, relative_to_last);

                output.push(cmd as char);
                writer.num_cache.write_num(output, moved_current.x());
                output.push(',');
                writer.num_cache.write_num(output, moved_current.y());

                let relative_to_next = current.relative_to(next).unwrap();
                let moved_next = current
                    .vertex()
                    .moved_away_from(abs_radius, relative_to_next);
                writer.write_arc_prefix(output, abs_radius, !radius.is_sign_negative());
                writer.num_cache.write_num(output, moved_next.x());
                output.push(',');
                writer.num_cache.write_num(output, moved_next.y());
            }
            output.push('z');
        }
    }

    pub(crate) fn write_svg_direct(
        &self,
        output: &mut String,
        assume_default_colors: bool,
        writer: &mut PolygonSvgWriter,
    ) {
        output.push_str("<path");
        if self.has_non_empty_contour() {
            output.push_str(" d=\"");
            self.write_contours_svg(output, writer);
            output.push('"');
        }

        writer.write_style_suffix(
            output,
            self.color,
            self.coloring_style,
            self.rotation_octant,
            assume_default_colors,
        );
    }

    pub(crate) fn write_merged_polygons_svg(
        polygons: &[&Polygon],
        output: &mut String,
        assume_default_colors: bool,
        writer: &mut PolygonSvgWriter,
    ) {
        let mut grouped_polygons: Vec<((Option<Color>, ColoringStyle, i8), Vec<&Polygon>)> =
            Vec::new();
        for &polygon in polygons {
            let key = (
                polygon.color,
                polygon.coloring_style,
                polygon.rotation_octant,
            );
            match grouped_polygons
                .iter_mut()
                .find(|(group_key, _)| *group_key == key)
            {
                Some((_, group)) => group.push(polygon),
                None => grouped_polygons.push((key, vec![polygon])),
            }
        }

        for ((color, coloring_style, rotation_octant), group) in grouped_polygons {
            output.push_str("<path");
            if group.iter().any(|polygon| polygon.has_non_empty_contour()) {
                output.push_str(" d=\"");
                for polygon in &group {
                    polygon.write_contours_svg(output, writer);
                }
                output.push('"');
            }
            writer.write_style_suffix(
                output,
                color,
                coloring_style,
                rotation_octant,
                assume_default_colors,
            );
        }
    }

    fn to_svg_data(&self) -> super::super::svg::path::Data {
        let mut data = super::super::svg::path::Data::new();

        for contour in &self.contours {
            if contour.is_empty() {
                continue;
            }

            let mut is_first_vertex = true;

            // iterate over the vertices in a window of 3
            // copy and insert the last item to the front
            // copy and insert the first item to the end
            for (last, current, next) in [contour.last().unwrap()]
                .into_iter()
                .chain(contour)
                .chain([contour.first().unwrap()].into_iter())
                .tuple_windows()
            {
                let relative_to_last = current.vertex.relative_to(&last.vertex).unwrap();
                let moved_current = current
                    .vertex()
                    .moved_away_from(current.radius().abs(), relative_to_last);

                if is_first_vertex {
                    data = data.move_to(moved_current.x(), moved_current.y());
                } else {
                    data = data.line_to(moved_current.x(), moved_current.y());
                }

                if current.radius() != 0.0 {
                    let relative_to_next = current.relative_to(next).unwrap();
                    let moved_current = current
                        .vertex()
                        .moved_away_from(current.radius().abs(), relative_to_next);
                    data = data.elliptical_arc_to(
                        current.radius().abs(),
                        current.radius().abs(),
                        0.0,
                        false,
                        !current.radius().is_sign_negative(),
                        moved_current.x(),
                        moved_current.y(),
                    );
                }

                is_first_vertex = false;
            }

            data = data.close();
        }

        data
    }
}
impl super::Shape for Polygon {
    fn bounds(&self) -> ((f32, f32), (f32, f32)) {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for contour in &self.contours {
            for vertex in contour {
                min_x = min_x.min(vertex.x());
                min_y = min_y.min(vertex.y());
                max_x = max_x.max(vertex.x());
                max_y = max_y.max(vertex.y());
            }
        }
        ((min_x, min_y), (max_x, max_y))
    }

    fn to_svg_element(&self) -> Box<dyn super::super::svg::Element> {
        let mut path = super::super::svg::Path::new(self.to_svg_data(), 0.0, 0.0);
        match self.coloring_style {
            ColoringStyle::Fill => {
                if let Some(color) = self.color {
                    path.set_fill_color(super::super::svg::SvgColor::Color(color));
                }
                path.set_stroke_width(0.0);
            }
            ColoringStyle::StrokeCenter(width) => {
                path.set_fill_color(super::super::svg::SvgColor::None);
                if let Some(color) = self.color {
                    path.set_stroke_color(super::super::svg::SvgColor::Color(color));
                }
                path.set_stroke_width(width);
            }
            ColoringStyle::StrokeOutside(_) => {
                unimplemented!();
            }
            ColoringStyle::StrokeInside(_) => {
                unimplemented!();
            }
        }

        if self.rotation_octant != 0 {
            path.set_style(format!(
                "transform-box: fill-box;transform-origin: center;transform: rotate({}deg);",
                self.rotation_octant * 45
            ));
        }

        Box::new(path)
    }
}

/// Reusable scratch buffers for extracting exact `i_overlay`-equivalent
/// simplified contours from a 4-connected component of unit grid squares
/// without allocating hash maps or running a general polygon clipper.
pub(crate) struct GridPolygonBuilder {
    occ: Vec<bool>,
    cell_order: Vec<u32>,
    /// Column-major bitset of vertical grid edges (`sx * v_words_per_col + (sy >> 6)`).
    /// Always all-zero at entry and exit because contour tracing clears every edge.
    v_edges: Vec<u64>,
    /// Row-major bitset of horizontal grid edges (`sy * h_words_per_row + (sx >> 6)`).
    /// Always all-zero at entry and exit because contour tracing clears every edge.
    h_edges: Vec<u64>,
    contour_points: Vec<(usize, usize)>,
}

impl GridPolygonBuilder {
    pub(crate) fn new() -> Self {
        Self {
            occ: Vec::new(),
            cell_order: Vec::new(),
            v_edges: Vec::new(),
            h_edges: Vec::new(),
            contour_points: Vec::new(),
        }
    }

    pub(crate) fn build_unit_squares<F>(
        &mut self,
        cells: &[(u8, u8)],
        module_corner_radius: CornerRadius,
        bottom_right_override: Option<((u8, u8), f32)>,
        color: Option<Color>,
        keep_concave_rounded: bool,
        is_white_cell: F,
    ) -> Polygon
    where
        F: Fn(u8, u8) -> bool,
    {
        if let &[(cx, cy)] = cells {
            let mut corner_radius = module_corner_radius;
            if let Some(((ov_x, ov_y), ov_r)) = bottom_right_override
                && cx == ov_x
                && cy == ov_y
            {
                corner_radius = corner_radius.with_bottom_right(ov_r);
            }
            let x0 = cx as f32;
            let y0 = cy as f32;
            let x1 = (cx + 1) as f32;
            let y1 = (cy + 1) as f32;
            return Polygon {
                contours: vec![vec![
                    RoundedVertex::new(x0, y1, corner_radius.bottom_left()),
                    RoundedVertex::new(x0, y0, corner_radius.top_left()),
                    RoundedVertex::new(x1, y0, corner_radius.top_right()),
                    RoundedVertex::new(x1, y1, corner_radius.bottom_right()),
                ]],
                color,
                coloring_style: ColoringStyle::Fill,
                rotation_octant: 0,
            };
        }

        let mut min_x = u8::MAX;
        let mut max_x = 0u8;
        let mut min_y = u8::MAX;
        let mut max_y = 0u8;
        for &(cx, cy) in cells {
            min_x = min_x.min(cx);
            max_x = max_x.max(cx);
            min_y = min_y.min(cy);
            max_y = max_y.max(cy);
        }

        let w = (max_x - min_x) as usize + 1;
        let h = (max_y - min_y) as usize + 1;
        let occ_w = w + 2;
        let occ_len = occ_w * (h + 2);
        if self.occ.len() < occ_len {
            self.occ.resize(occ_len, false);
        }

        let v_words_per_col = h.div_ceil(64);
        let v_len = (w + 1) * v_words_per_col;
        if self.v_edges.len() < v_len {
            self.v_edges.resize(v_len, 0);
        }

        let h_words_per_row = w.div_ceil(64);
        let h_len = (h + 1) * h_words_per_row;
        if self.h_edges.len() < h_len {
            self.h_edges.resize(h_len, 0);
        }

        let uniform_radius = module_corner_radius.is_all_same();
        if !uniform_radius {
            if self.cell_order.len() < occ_len {
                self.cell_order.resize(occ_len, 0);
            }
            for (order, &(cx, cy)) in cells.iter().enumerate() {
                let gx = (cx - min_x) as usize;
                let gy = (cy - min_y) as usize;
                let idx = (gy + 1) * occ_w + (gx + 1);
                if !self.occ[idx] {
                    self.occ[idx] = true;
                    let v_word = gy >> 6;
                    let v_bit = 1u64 << (gy & 63);
                    self.v_edges[gx * v_words_per_col + v_word] ^= v_bit;
                    self.v_edges[(gx + 1) * v_words_per_col + v_word] ^= v_bit;
                    let h_word = gx >> 6;
                    let h_bit = 1u64 << (gx & 63);
                    self.h_edges[gy * h_words_per_row + h_word] ^= h_bit;
                    self.h_edges[(gy + 1) * h_words_per_row + h_word] ^= h_bit;
                }
                self.cell_order[idx] = order as u32 + 1;
            }
        } else {
            for &(cx, cy) in cells {
                let gx = (cx - min_x) as usize;
                let gy = (cy - min_y) as usize;
                let idx = (gy + 1) * occ_w + (gx + 1);
                if !self.occ[idx] {
                    self.occ[idx] = true;
                    let v_word = gy >> 6;
                    let v_bit = 1u64 << (gy & 63);
                    self.v_edges[gx * v_words_per_col + v_word] ^= v_bit;
                    self.v_edges[(gx + 1) * v_words_per_col + v_word] ^= v_bit;
                    let h_word = gx >> 6;
                    let h_bit = 1u64 << (gx & 63);
                    self.h_edges[gy * h_words_per_row + h_word] ^= h_bit;
                    self.h_edges[(gy + 1) * h_words_per_row + h_word] ^= h_bit;
                }
            }
        }

        // Directions in SVG y-down coordinates: 0=Up, 1=Right, 2=Down, 3=Left.
        const DIR_UP: u8 = 0;
        const DIR_RIGHT: u8 = 1;
        const DIR_DOWN: u8 = 2;
        const DIR_LEFT: u8 = 3;

        let zero_radius_fast = uniform_radius
            && module_corner_radius.top_left() == 0.0
            && !keep_concave_rounded
            && bottom_right_override.is_none();

        let mut contours = Vec::new();

        // Scan vertical edges in ascending (x, y) order to match i_overlay's
        // link sorting and contour extraction order.
        for sx in 0..=w {
            let col_base = sx * v_words_per_col;
            for word_idx in 0..v_words_per_col {
                loop {
                    let word = self.v_edges[col_base + word_idx];
                    if word == 0 {
                        break;
                    }
                    let sy = (word_idx << 6) + word.trailing_zeros() as usize;
                    self.v_edges[col_base + word_idx] = word & (word - 1);
                    let is_hole = self.occ[(sy + 1) * occ_w + sx];

                    self.contour_points.clear();
                    let (start_x, start_y, mut cur_x, mut cur_y, init_dir) = if is_hole {
                        (sx, sy, sx, sy + 1, DIR_DOWN)
                    } else {
                        (sx, sy + 1, sx, sy, DIR_UP)
                    };
                    self.contour_points.push((start_x, start_y));
                    let mut dir = init_dir;

                    while cur_x != start_x || cur_y != start_y {
                        let candidates = if is_hole {
                            [(dir + 3) & 3, dir, (dir + 1) & 3]
                        } else {
                            [(dir + 1) & 3, dir, (dir + 3) & 3]
                        };
                        let mut chosen = 0u8;
                        let mut found = false;
                        for &next_dir in &candidates {
                            let took_edge = match next_dir {
                                DIR_UP if cur_y > 0 => {
                                    let ey = cur_y - 1;
                                    let slot =
                                        &mut self.v_edges[cur_x * v_words_per_col + (ey >> 6)];
                                    let mask = 1u64 << (ey & 63);
                                    if (*slot & mask) != 0 {
                                        *slot ^= mask;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                DIR_DOWN if cur_y < h => {
                                    let slot =
                                        &mut self.v_edges[cur_x * v_words_per_col + (cur_y >> 6)];
                                    let mask = 1u64 << (cur_y & 63);
                                    if (*slot & mask) != 0 {
                                        *slot ^= mask;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                DIR_LEFT if cur_x > 0 => {
                                    let ex = cur_x - 1;
                                    let slot =
                                        &mut self.h_edges[cur_y * h_words_per_row + (ex >> 6)];
                                    let mask = 1u64 << (ex & 63);
                                    if (*slot & mask) != 0 {
                                        *slot ^= mask;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                DIR_RIGHT if cur_x < w => {
                                    let slot =
                                        &mut self.h_edges[cur_y * h_words_per_row + (cur_x >> 6)];
                                    let mask = 1u64 << (cur_x & 63);
                                    if (*slot & mask) != 0 {
                                        *slot ^= mask;
                                        true
                                    } else {
                                        false
                                    }
                                }
                                _ => false,
                            };
                            if took_edge {
                                chosen = next_dir;
                                found = true;
                                break;
                            }
                        }
                        debug_assert!(found, "unit grid boundary contour must be closed");

                        if chosen != dir {
                            self.contour_points.push((cur_x, cur_y));
                        }
                        match chosen {
                            DIR_UP => cur_y -= 1,
                            DIR_RIGHT => cur_x += 1,
                            DIR_DOWN => cur_y += 1,
                            DIR_LEFT => cur_x -= 1,
                            _ => unreachable!(),
                        }
                        dir = chosen;
                    }

                    let start_index = if dir == init_dir { 1 } else { 0 };
                    let pts = &self.contour_points[start_index..];
                    let mut contour = Vec::with_capacity(pts.len());
                    if zero_radius_fast {
                        for &(vx, vy) in pts {
                            let world_x = min_x as usize + vx;
                            let world_y = min_y as usize + vy;
                            contour.push(RoundedVertex::new(world_x as f32, world_y as f32, 0.0));
                        }
                    } else {
                        for &(vx, vy) in pts {
                            let world_x = min_x as usize + vx;
                            let world_y = min_y as usize + vy;
                            let radius = self.vertex_radius(
                                vx,
                                vy,
                                world_x,
                                world_y,
                                occ_w,
                                module_corner_radius,
                                uniform_radius,
                                bottom_right_override,
                                keep_concave_rounded,
                                &is_white_cell,
                            );
                            contour.push(RoundedVertex::new(
                                world_x as f32,
                                world_y as f32,
                                radius,
                            ));
                        }
                    }
                    contours.push(contour);
                }
            }
        }

        // Clear only the cells touched in `self.occ`; `v_edges` and `h_edges`
        // are already cleared to zero by tracing every closed boundary cycle.
        for &(cx, cy) in cells {
            let gx = (cx - min_x) as usize;
            let gy = (cy - min_y) as usize;
            self.occ[(gy + 1) * occ_w + (gx + 1)] = false;
        }
        debug_assert!(self.v_edges[..v_len].iter().all(|&word| word == 0));
        debug_assert!(self.h_edges[..h_len].iter().all(|&word| word == 0));

        Polygon {
            contours,
            color,
            coloring_style: ColoringStyle::Fill,
            rotation_octant: 0,
        }
    }

    #[inline]
    #[allow(clippy::too_many_arguments)]
    fn vertex_radius<F>(
        &self,
        vx: usize,
        vy: usize,
        world_x: usize,
        world_y: usize,
        occ_w: usize,
        module_corner_radius: CornerRadius,
        uniform_radius: bool,
        bottom_right_override: Option<((u8, u8), f32)>,
        keep_concave_rounded: bool,
        is_white_cell: &F,
    ) -> f32
    where
        F: Fn(u8, u8) -> bool,
    {
        let idx_tl = vy * occ_w + vx;
        let idx_tr = idx_tl + 1;
        let idx_bl = (vy + 1) * occ_w + vx;
        let idx_br = idx_bl + 1;

        let tl = self.occ[idx_tl];
        let tr = self.occ[idx_tr];
        let bl = self.occ[idx_bl];
        let br = self.occ[idx_br];
        let count = tl as u8 + tr as u8 + bl as u8 + br as u8;

        if uniform_radius {
            let base = module_corner_radius.top_left();
            if count >= 3 {
                return if keep_concave_rounded { -base } else { 0.0 };
            }
            if let Some(((ov_x, ov_y), ov_r)) = bottom_right_override
                && world_x == ov_x as usize + 1
                && world_y == ov_y as usize + 1
            {
                return ov_r;
            }
            return base;
        }

        if count >= 3 {
            if !keep_concave_rounded {
                return 0.0;
            }
            // The single missing quadrant around this concave corner.
            let missing_white_radius = if !tl && world_x > 0 && world_y > 0 {
                is_white_cell((world_x - 1) as u8, (world_y - 1) as u8)
                    .then(|| module_corner_radius.bottom_right())
            } else if !tr && world_y > 0 {
                is_white_cell(world_x as u8, (world_y - 1) as u8)
                    .then(|| module_corner_radius.bottom_left())
            } else if !bl && world_x > 0 {
                is_white_cell((world_x - 1) as u8, world_y as u8)
                    .then(|| module_corner_radius.top_right())
            } else if !br {
                is_white_cell(world_x as u8, world_y as u8).then(|| module_corner_radius.top_left())
            } else {
                None
            };
            if let Some(r) = missing_white_radius {
                return -r;
            }
        }

        // Resolve from the occupied cell that appeared last in `cells` (matching
        // `Polygon::from_rectangles` overwriting `vertices` in slice order).
        let mut best_order = 0u32;
        let mut best_radius = 0.0f32;
        if tl && self.cell_order[idx_tl] > best_order {
            best_order = self.cell_order[idx_tl];
            best_radius = if let Some(((ov_x, ov_y), ov_r)) = bottom_right_override
                && world_x == ov_x as usize + 1
                && world_y == ov_y as usize + 1
            {
                ov_r
            } else {
                module_corner_radius.bottom_right()
            };
        }
        if tr && self.cell_order[idx_tr] > best_order {
            best_order = self.cell_order[idx_tr];
            best_radius = module_corner_radius.bottom_left();
        }
        if bl && self.cell_order[idx_bl] > best_order {
            best_order = self.cell_order[idx_bl];
            best_radius = module_corner_radius.top_right();
        }
        if br && self.cell_order[idx_br] > best_order {
            best_radius = module_corner_radius.top_left();
        }

        if count >= 3 {
            -best_radius
        } else {
            best_radius
        }
    }
}

/// Reusable formatter state for streaming polygons directly to an SVG string
/// without allocating intermediate path commands or reformatting repeated radii
/// and style attributes.
pub(crate) struct PolygonSvgWriter {
    pub(crate) num_cache: SvgNumCache,
    last_arc_radius_bits: u32,
    arc_prefix_pos: String,
    arc_prefix_neg: String,
    last_style_key: Option<(Option<Color>, ColoringStyle, i8, bool)>,
    style_suffix: String,
}

impl PolygonSvgWriter {
    pub(crate) fn new() -> Self {
        Self {
            num_cache: SvgNumCache::new(),
            last_arc_radius_bits: u32::MAX,
            arc_prefix_pos: String::new(),
            arc_prefix_neg: String::new(),
            last_style_key: None,
            style_suffix: String::new(),
        }
    }

    #[inline]
    fn write_arc_prefix(&mut self, output: &mut String, abs_radius: f32, sweep: bool) {
        let bits = abs_radius.to_bits();
        if self.last_arc_radius_bits != bits {
            self.last_arc_radius_bits = bits;
            self.arc_prefix_pos.clear();
            self.arc_prefix_pos.push('A');
            write_svg_num(&mut self.arc_prefix_pos, abs_radius);
            self.arc_prefix_pos.push(',');
            write_svg_num(&mut self.arc_prefix_pos, abs_radius);
            self.arc_prefix_pos.push_str(",0,0,1,");

            self.arc_prefix_neg.clear();
            self.arc_prefix_neg
                .push_str(&self.arc_prefix_pos[..self.arc_prefix_pos.len() - 2]);
            self.arc_prefix_neg.push_str("0,");
        }
        if sweep {
            output.push_str(&self.arc_prefix_pos);
        } else {
            output.push_str(&self.arc_prefix_neg);
        }
    }

    #[inline]
    fn write_style_suffix(
        &mut self,
        output: &mut String,
        color: Option<Color>,
        coloring_style: ColoringStyle,
        rotation_octant: i8,
        assume_default_colors: bool,
    ) {
        let key = (
            color,
            coloring_style,
            rotation_octant,
            assume_default_colors,
        );
        if self.last_style_key != Some(key) {
            self.last_style_key = Some(key);
            self.style_suffix.clear();
            let (fill_color, stroke_color, stroke_width) = match coloring_style {
                ColoringStyle::Fill => (
                    color.map(SvgColor::Color).unwrap_or(SvgColor::None),
                    SvgColor::None,
                    0.0,
                ),
                ColoringStyle::StrokeCenter(width) => (
                    SvgColor::None,
                    color.map(SvgColor::Color).unwrap_or(SvgColor::None),
                    width,
                ),
                ColoringStyle::StrokeOutside(_) => unimplemented!(),
                ColoringStyle::StrokeInside(_) => unimplemented!(),
            };

            if !(assume_default_colors && fill_color == SvgColor::Color(Color::BLACK)) {
                write!(self.style_suffix, " fill=\"{fill_color}\"").unwrap();
            }
            if !(assume_default_colors && stroke_color == SvgColor::None) {
                write!(self.style_suffix, " stroke=\"{stroke_color}\"").unwrap();
            }
            if stroke_width != 0.0 {
                self.style_suffix.push_str(" stroke-width=\"");
                write_svg_num(&mut self.style_suffix, stroke_width);
                self.style_suffix.push('"');
            }
            if rotation_octant != 0 {
                write!(
                    self.style_suffix,
                    " style=\"transform-box: fill-box;transform-origin: center;transform: rotate({}deg);\"",
                    rotation_octant * 45
                )
                .unwrap();
            }
            self.style_suffix.push_str("/>");
        }
        output.push_str(&self.style_suffix);
    }
}

#[cfg(test)]
mod tests {
    use insta::assert_snapshot;

    use super::super::*;
    use super::*;

    #[test]
    fn test_from_polygons() {
        // two squares side by side
        let polygon1 = Polygon::from_rectangles(
            &[Rectangle::new(
                Vertex::new(0.0, 0.0),
                10.0,
                10.0,
                CornerRadius::new_all(0.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )],
            true,
            None,
        );
        let polygon2 = Polygon::from_rectangles(
            &[Rectangle::new(
                Vertex::new(10.0, 0.0),
                10.0,
                10.0,
                CornerRadius::new_all(0.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )],
            true,
            None,
        );

        // two disjoint squares
        let polygon3 = Polygon::from_rectangles(
            &[Rectangle::new(
                Vertex::new(30.0, 0.0),
                10.0,
                10.0,
                CornerRadius::new_all(0.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )],
            true,
            None,
        );
        let polygon4 = Polygon::from_rectangles(
            &[Rectangle::new(
                Vertex::new(0.0, 20.0),
                10.0,
                10.0,
                CornerRadius::new_all(0.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )],
            true,
            None,
        );

        let polygon = Polygon::from_polygons(&[polygon1, polygon2, polygon3, polygon4]);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M0,10L0,0L20,0L20,10zM0,30L0,20L10,20L10,30zM30,10L30,0L40,0L40,10z" fill="#00ff00"/>"##);
    }

    #[test]
    fn test_to_svg_path() {
        let create_square = |x: f32, y: f32, size: f32| {
            Rectangle::new(
                Vertex::new(x, y),
                size,
                size,
                CornerRadius::new(0.0, 0.0, 0.0, 0.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )
        };

        // two squares side by side
        let rect1 = create_square(0.0, 0.0, 10.0);
        let rect2 = create_square(10.0, 0.0, 10.0);
        let polygon = Polygon::from_rectangles(&[rect1, rect2], true, None);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M0,10L0,0L20,0L20,10z" fill="#00ff00"/>"##);

        // 8 squares around a hole like 回
        let rect1 = create_square(0.0, 0.0, 10.0);
        let rect2 = create_square(10.0, 0.0, 10.0);
        let rect3 = create_square(20.0, 0.0, 10.0);
        let rect4 = create_square(20.0, 10.0, 10.0);
        let rect5 = create_square(20.0, 20.0, 10.0);
        let rect6 = create_square(10.0, 20.0, 10.0);
        let rect7 = create_square(0.0, 20.0, 10.0);
        let rect8 = create_square(0.0, 10.0, 10.0);
        let polygon = Polygon::from_rectangles(
            &[rect1, rect2, rect3, rect4, rect5, rect6, rect7, rect8],
            true,
            None,
        );
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M0,0L30,0L30,30L0,30zM10,10L10,20L20,20L20,10z" fill="#00ff00"/>"##);

        // with corner radius
        let rect1 = Rectangle::new(
            Vertex::new(0.0, 0.0),
            10.0,
            10.0,
            CornerRadius::new_all(2.0),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::Fill,
        );
        let polygon = Polygon::from_rectangles(&[rect1], true, None);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M2,10A2,2,0,0,1,0,8L0,2A2,2,0,0,1,2,0L8,0A2,2,0,0,1,10,2L10,8A2,2,0,0,1,8,10z" fill="#00ff00"/>"##);

        let create_square = |x: f32, y: f32, size: f32| {
            Rectangle::new(
                Vertex::new(x, y),
                size,
                size,
                CornerRadius::new_all(2.0),
                Some(Color::from_hex("#00ff00").unwrap()),
                ColoringStyle::Fill,
            )
        };

        // L shape with corner radius
        let rect1 = create_square(0.0, 0.0, 10.0);
        let rect2 = create_square(10.0, 0.0, 10.0);
        let rect3 = create_square(10.0, 10.0, 10.0);
        let polygon = Polygon::from_rectangles(&[rect1, rect2, rect3], true, None);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M2,10A2,2,0,0,1,0,8L0,2A2,2,0,0,1,2,0L18,0A2,2,0,0,1,20,2L20,18A2,2,0,0,1,18,20L12,20A2,2,0,0,1,10,18L10,12A2,2,0,0,0,8,10z" fill="#00ff00"/>"##);

        // L shape without inside rounded corners
        let rect1 = create_square(0.0, 0.0, 10.0);
        let rect2 = create_square(10.0, 0.0, 10.0);
        let rect3 = create_square(10.0, 10.0, 10.0);
        let polygon = Polygon::from_rectangles(&[rect1, rect2, rect3], false, None);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M2,10A2,2,0,0,1,0,8L0,2A2,2,0,0,1,2,0L18,0A2,2,0,0,1,20,2L20,18A2,2,0,0,1,18,20L12,20A2,2,0,0,1,10,18L10,10z" fill="#00ff00"/>"##);
    }

    #[test]
    fn test_single_fractional_rectangle_preserves_vertices() {
        let rectangle = Rectangle::new(
            Vertex::new(-0.55, -0.55),
            54.1,
            54.1,
            CornerRadius::new(1.0, 2.0, 3.0, 4.0),
            Some(Color::WHITE),
            ColoringStyle::Fill,
        );

        let polygon = Polygon::from_rectangles(&[rectangle], true, None);

        assert_eq!(
            polygon.contours,
            vec![vec![
                rectangle.bottom_left(),
                rectangle.top_left(),
                rectangle.top_right(),
                rectangle.bottom_right(),
            ]],
        );
    }

    #[test]
    fn test_shift() {
        let rect = Rectangle::new(
            Vertex::new(0.0, 0.0),
            10.0,
            10.0,
            CornerRadius::new(0.0, 0.0, 0.0, 0.0),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::Fill,
        );
        let mut polygon = Polygon::from_rectangles(&[rect], true, None);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M0,10L0,0L10,0L10,10z" fill="#00ff00"/>"##);

        polygon.shift(Vertex::new(5.0, 5.0));
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);
        assert_snapshot!(svg, @r##"<path d="M5,15L5,5L15,5L15,15z" fill="#00ff00"/>"##);
    }

    #[test]
    fn test_from_stroked_rectangle() {
        let rect_outside = Rectangle::new(
            Vertex::new(0.0, 0.0),
            10.0,
            10.0,
            CornerRadius::new_all(1.0),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::StrokeInside(1.0),
        );

        // filled
        let polygon = Polygon::from_stroked_rectangle(&rect_outside, true);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);

        assert_snapshot!(svg, @r##"<path d="M0,1A1,1,0,0,1,1,0L9,0A1,1,0,0,1,10,1L10,9A1,1,0,0,1,9,10L1,10A1,1,0,0,1,0,9zM1,9L9,9L9,1L1,1z" fill="#00ff00"/>"##);

        // stroked
        let polygon = Polygon::from_stroked_rectangle(&rect_outside, false);
        let svg_path = polygon.to_svg_element();
        let svg = svg_path.to_svg_string(true);

        assert_snapshot!(svg, @r##"<path d="M0.5,1A0.5,0.5,0,0,1,1,0.5L9,0.5A0.5,0.5,0,0,1,9.5,1L9.5,9A0.5,0.5,0,0,1,9,9.5L1,9.5A0.5,0.5,0,0,1,0.5,9z" fill="none" stroke="#00ff00" stroke-width="1"/>"##);
    }

    #[test]
    fn grid_polygon_builder_matches_from_rectangles_on_random_polyominoes() {
        let mut state = 0x1234_5678_9abc_def0u64;
        let mut next_u64 = || {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            state
        };

        let mut builder = GridPolygonBuilder::new();
        let radii_cases = [
            CornerRadius::new_all(0.0),
            CornerRadius::new_all(0.4),
            CornerRadius::new(0.1, 0.2, 0.3, 0.4),
        ];

        for trial in 0..1000usize {
            let grid_size = (3 + (next_u64() % 10)) as usize;
            let density = 35 + (next_u64() % 45);
            let mut grid = vec![false; grid_size * grid_size];
            for cell in &mut grid {
                *cell = (next_u64() % 100) < density;
            }
            // Extract 4-connected components via DFS
            let mut visited = vec![false; grid_size * grid_size];
            for start_y in 0..grid_size {
                for start_x in 0..grid_size {
                    let start_idx = start_y * grid_size + start_x;
                    if !grid[start_idx] || visited[start_idx] {
                        continue;
                    }
                    let mut stack = vec![(start_x as u8, start_y as u8)];
                    let mut cells = Vec::new();
                    while let Some((x, y)) = stack.pop() {
                        let idx = y as usize * grid_size + x as usize;
                        if visited[idx] || !grid[idx] {
                            continue;
                        }
                        visited[idx] = true;
                        cells.push((x, y));
                        if (x as usize) + 1 < grid_size {
                            stack.push((x + 1, y));
                        }
                        if x > 0 {
                            stack.push((x - 1, y));
                        }
                        if (y as usize) + 1 < grid_size {
                            stack.push((x, y + 1));
                        }
                        if y > 0 {
                            stack.push((x, y - 1));
                        }
                    }

                    let corner_radius = radii_cases[trial % radii_cases.len()];
                    let keep_concave = (trial / radii_cases.len()) % 2 == 0;
                    let bottom_right_override = if trial % 5 == 0 {
                        Some((((grid_size - 1) as u8, (grid_size - 1) as u8), 0.25))
                    } else {
                        None
                    };

                    let hole_lookup = if keep_concave && !corner_radius.is_all_same() {
                        let mut white_rects = Vec::new();
                        for wy in 0..grid_size {
                            for wx in 0..grid_size {
                                if !grid[wy * grid_size + wx] {
                                    white_rects.push(Rectangle::new_square(
                                        Vertex::new(wx as f32, wy as f32),
                                        1.0,
                                        corner_radius,
                                        Some(Color::BLACK),
                                        ColoringStyle::Fill,
                                    ));
                                }
                            }
                        }
                        Some(Polygon::hole_vertex_lookup(white_rects))
                    } else {
                        None
                    };

                    let rects: Vec<Rectangle> = cells
                        .iter()
                        .map(|&(cx, cy)| {
                            let mut cr = corner_radius;
                            if let Some(((ov_x, ov_y), ov_r)) = bottom_right_override
                                && cx == ov_x
                                && cy == ov_y
                            {
                                cr = cr.with_bottom_right(ov_r);
                            }
                            Rectangle::new_square(
                                Vertex::new(cx as f32, cy as f32),
                                1.0,
                                cr,
                                Some(Color::BLACK),
                                ColoringStyle::Fill,
                            )
                        })
                        .collect();

                    let expected =
                        Polygon::from_rectangles(&rects, keep_concave, hole_lookup.as_ref());
                    let actual = builder.build_unit_squares(
                        &cells,
                        corner_radius,
                        bottom_right_override,
                        Some(Color::BLACK),
                        keep_concave,
                        |wx, wy| !grid[wy as usize * grid_size + wx as usize],
                    );

                    assert_eq!(
                        actual, expected,
                        "mismatch on trial={trial}, cells={cells:?}, keep_concave={keep_concave}, radius={corner_radius:?}",
                    );
                }
            }
        }
    }
}
