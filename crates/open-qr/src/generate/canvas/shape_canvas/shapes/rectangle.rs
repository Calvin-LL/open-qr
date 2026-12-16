use crate::generate::canvas::svg::{Element, Rect, SvgColor, write_small_uint_buf, write_svg_num};
use std::f32::INFINITY;

use super::{
    super::color::Color, ColoringStyle, CornerRadius, Polygon, RoundedEdge, RoundedVertex, Shape,
    Vertex, VertexLike,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rectangle {
    position: Vertex,
    width: f32,
    height: f32,
    corner_radius: CornerRadius,
    color: Option<Color>,
    coloring_style: ColoringStyle,
    rotation_octant: i8,
}

impl Rectangle {
    pub fn new(
        position: Vertex,
        width: f32,
        height: f32,
        corner_radius: CornerRadius,
        color: Option<Color>,
        coloring_style: ColoringStyle,
    ) -> Self {
        assert!(width > 0.0, "Width must be positive");
        assert!(height > 0.0, "Height must be positive");
        assert!(width.is_finite(), "Width must be finite");
        assert!(height.is_finite(), "Height must be finite");

        Self {
            position,
            width,
            height,
            corner_radius,
            color,
            coloring_style,
            rotation_octant: 0,
        }
    }

    pub fn new_square(
        position: Vertex,
        size: f32,
        corner_radius: CornerRadius,
        color: Option<Color>,
        coloring_style: ColoringStyle,
    ) -> Self {
        Self {
            position: position,
            width: size,
            height: size,
            corner_radius,
            color,
            coloring_style,
            rotation_octant: 0,
        }
    }

    pub fn new_square_with_rotation(
        position: Vertex,
        size: f32,
        corner_radius: CornerRadius,
        color: Option<Color>,
        coloring_style: ColoringStyle,
        rotation_octant: i8,
    ) -> Self {
        Self {
            position: position,
            width: size,
            height: size,
            corner_radius,
            color,
            coloring_style,
            rotation_octant,
        }
    }

    pub fn position(&self) -> Vertex {
        self.position
    }
    pub fn width(&self) -> f32 {
        self.width
    }
    pub fn height(&self) -> f32 {
        self.height
    }
    pub fn corner_radius(&self) -> CornerRadius {
        self.corner_radius
    }
    pub fn mut_corner_radius(&mut self) -> &mut CornerRadius {
        &mut self.corner_radius
    }
    pub fn color(&self) -> Option<Color> {
        self.color
    }
    pub fn coloring_style(&self) -> ColoringStyle {
        self.coloring_style
    }
    pub fn rotation_octant(&self) -> i8 {
        self.rotation_octant
    }

    pub fn top_left(&self) -> RoundedVertex {
        RoundedVertex::new(
            self.position.x,
            self.position.y,
            self.corner_radius.top_left(),
        )
    }
    pub fn top_right(&self) -> RoundedVertex {
        RoundedVertex::new(
            self.position.x + self.width,
            self.position.y,
            self.corner_radius.top_right(),
        )
    }
    pub fn bottom_right(&self) -> RoundedVertex {
        RoundedVertex::new(
            self.position.x + self.width,
            self.position.y + self.height,
            self.corner_radius.bottom_right(),
        )
    }
    pub fn bottom_left(&self) -> RoundedVertex {
        RoundedVertex::new(
            self.position.x,
            self.position.y + self.height,
            self.corner_radius.bottom_left(),
        )
    }

    pub fn top(&self) -> RoundedEdge {
        RoundedEdge::new(self.top_left(), self.top_right())
    }
    pub fn right(&self) -> RoundedEdge {
        RoundedEdge::new(self.top_right(), self.bottom_right())
    }
    pub fn bottom(&self) -> RoundedEdge {
        RoundedEdge::new(self.bottom_right(), self.bottom_left())
    }
    pub fn left(&self) -> RoundedEdge {
        RoundedEdge::new(self.bottom_left(), self.top_left())
    }

    /// Returns the vertices of the rectangle starting at top-left, then clockwise.
    pub fn vertices(&self) -> [RoundedVertex; 4] {
        [
            self.top_left(),
            self.top_right(),
            self.bottom_right(),
            self.bottom_left(),
        ]
    }

    /// Returns the edges of the rectangle starting at top, then clockwise.
    pub fn edges(&self) -> [RoundedEdge; 4] {
        [self.top(), self.right(), self.bottom(), self.left()]
    }

    /// Shifts the rectangle by the given offset.
    pub fn shift(&mut self, offset: Vertex) {
        self.position = self.position + offset;
    }

    /// Make the rectangle smaller or larger by the given pixels on each side.
    /// Preserves the corner radii.
    pub fn stretched_by(&self, pixels: f32) -> Self {
        assert!(pixels.is_finite(), "Pixels must be finite");

        let mut new_rect = self.clone();
        new_rect.position = new_rect.position.offset(-pixels, -pixels);
        new_rect.width = new_rect.width + pixels * 2.0;
        new_rect.height = new_rect.height + pixels * 2.0;
        new_rect.corner_radius = (new_rect.corner_radius + pixels).clamped(0.0, INFINITY);
        new_rect
    }

    /// Returns the vertices of the stroked rectangle
    /// (inside, outside)
    pub fn stroke_vertices(&self) -> ([RoundedVertex; 4], [RoundedVertex; 4]) {
        assert!(
            self.coloring_style() != ColoringStyle::Fill,
            "The rectangle must have ColoringStyle::StrokeCenter, ColoringStyle::StrokeOutside, or ColoringStyle::StrokeInside"
        );

        let (inside_offset, outside_offset) = match self.coloring_style() {
            ColoringStyle::StrokeCenter(width) => (-width / 2.0, width / 2.0),
            ColoringStyle::StrokeOutside(width) => (0.0, width),
            ColoringStyle::StrokeInside(width) => (-width, 0.0),
            ColoringStyle::Fill => unreachable!(),
        };

        let inside = self.stretched_by(inside_offset);
        let outside = self.stretched_by(outside_offset);

        (inside.vertices(), outside.vertices())
    }

    /// Returns a new rectangle with the given stroke style that looks the same as the original rectangle.
    pub fn with_stroke_style(&self, stroke_style: ColoringStyle) -> Self {
        assert!(
            self.coloring_style() != ColoringStyle::Fill,
            "The rectangle must have ColoringStyle::StrokeCenter, ColoringStyle::StrokeOutside, or ColoringStyle::StrokeInside"
        );
        assert!(
            stroke_style != ColoringStyle::Fill,
            "The stroke style must not be ColoringStyle::Fill"
        );
        assert!(
            self.coloring_style.stroke_width() == stroke_style.stroke_width(),
            "The stroke styles must have the same width"
        );

        if self.coloring_style() == stroke_style {
            return self.clone();
        }

        let offset: f32 = match self.coloring_style() {
            ColoringStyle::StrokeCenter(width) => match stroke_style {
                ColoringStyle::StrokeCenter(_) => 0.0,
                ColoringStyle::StrokeOutside(_) => -width / 2.0,
                ColoringStyle::StrokeInside(_) => width / 2.0,
                ColoringStyle::Fill => unreachable!(),
            },
            ColoringStyle::StrokeOutside(width) => match stroke_style {
                ColoringStyle::StrokeCenter(_) => width / 2.0,
                ColoringStyle::StrokeOutside(_) => 0.0,
                ColoringStyle::StrokeInside(_) => width,
                ColoringStyle::Fill => unreachable!(),
            },
            ColoringStyle::StrokeInside(width) => match stroke_style {
                ColoringStyle::StrokeCenter(_) => -width / 2.0,
                ColoringStyle::StrokeOutside(_) => -width,
                ColoringStyle::StrokeInside(_) => 0.0,
                ColoringStyle::Fill => unreachable!(),
            },
            ColoringStyle::Fill => unreachable!(),
        };

        let mut new_rect = self.stretched_by(offset);
        new_rect.coloring_style = stroke_style;
        new_rect
    }

    pub fn with_rotation_octant(mut self, rotation_octant: i8) -> Self {
        self.rotation_octant = rotation_octant;
        self
    }

    pub fn to_polygon(&self) -> Polygon {
        match self.coloring_style {
            ColoringStyle::Fill => Polygon::from_rectangles(&[*self], true, None),
            ColoringStyle::StrokeCenter(_) => Polygon::from_stroked_rectangle(self, false),
            ColoringStyle::StrokeOutside(width) | ColoringStyle::StrokeInside(width) => {
                Polygon::from_stroked_rectangle(
                    &self.with_stroke_style(ColoringStyle::StrokeCenter(width)),
                    false,
                )
            }
        }
    }

    pub fn to_filled_polygon(&self) -> Polygon {
        match self.coloring_style {
            ColoringStyle::Fill => Polygon::from_rectangles(&[*self], true, None),
            ColoringStyle::StrokeOutside(_)
            | ColoringStyle::StrokeInside(_)
            | ColoringStyle::StrokeCenter(_) => Polygon::from_stroked_rectangle(self, true),
        }
    }
}

impl Shape for Rectangle {
    fn bounds(&self) -> ((f32, f32), (f32, f32)) {
        (
            (self.position.x, self.position.y),
            (self.position.x + self.width, self.position.y + self.height),
        )
    }

    fn to_svg_element(&self) -> Box<dyn Element> {
        match self.to_svg_rect() {
            Some(rect) => Box::new(rect),
            None => self.to_polygon().to_svg_element(),
        }
    }
}

impl Rectangle {
    fn to_svg_rect(&self) -> Option<Rect> {
        if !self.corner_radius.is_all_same() {
            return None;
        }
        match self.coloring_style {
            ColoringStyle::StrokeOutside(width) | ColoringStyle::StrokeInside(width) => {
                return self
                    .with_stroke_style(ColoringStyle::StrokeCenter(width))
                    .to_svg_rect();
            }
            _ => {}
        }

        let mut rect = Rect::new(
            self.position.x,
            self.position.y,
            self.width,
            self.height,
            self.corner_radius.top_left(),
            self.corner_radius.top_left(),
        );

        if self.rotation_octant != 0 {
            rect.set_style(format!(
                "transform-box: fill-box;transform-origin: center;transform: rotate({}deg);",
                self.rotation_octant * 45
            ));
        }

        match self.coloring_style {
            ColoringStyle::Fill => {
                if let Some(color) = self.color {
                    rect.set_fill_color(SvgColor::Color(color));
                }
                rect.set_stroke_width(0.0);
            }
            ColoringStyle::StrokeCenter(width) => {
                rect.set_fill_color(SvgColor::None);
                if let Some(color) = self.color {
                    rect.set_stroke_color(SvgColor::Color(color));
                }
                rect.set_stroke_width(width);
            }
            _ => unreachable!(),
        }

        Some(rect)
    }
}

/// Writes sibling rectangles in draw order, reusing attributes across positions.
pub(crate) fn write_rectangles_svg(
    rectangles: &[Rectangle],
    output: &mut String,
    assume_default_colors: bool,
) {
    let mut previous_fill_key: Option<(u32, u32, u32, Option<Color>, i8)> = None;
    let mut previous_attributes = None;
    let mut serialized = String::new();
    let mut reserved_for_list = false;
    for rectangle in rectangles {
        if rectangle.coloring_style == ColoringStyle::Fill && rectangle.corner_radius.is_all_same()
        {
            let key = (
                rectangle.width.to_bits(),
                rectangle.height.to_bits(),
                rectangle.corner_radius.top_left().to_bits(),
                rectangle.color,
                rectangle.rotation_octant,
            );
            if previous_fill_key != Some(key) {
                let rect = rectangle.to_svg_rect().unwrap();
                let attributes = rect.into_attributes();
                serialized.clear();
                attributes.write_svg(&mut serialized, assume_default_colors);
                previous_fill_key = Some(key);
                previous_attributes = Some(attributes);
                if !reserved_for_list && rectangles.len() > 1 {
                    output.reserve(rectangles.len() * (24 + serialized.len()));
                    reserved_for_list = true;
                }
            }
            let x = rectangle.position.x;
            let y = rectangle.position.y;
            if x >= 0.0 && x < 1000.0 && x == x.trunc() && y >= 0.0 && y < 1000.0 && y == y.trunc()
            {
                let mut prefix = [0u8; 32];
                prefix[..9].copy_from_slice(b"<rect x=\"");
                let mut pos = 9 + write_small_uint_buf(&mut prefix[9..], x as u32);
                prefix[pos..pos + 5].copy_from_slice(b"\" y=\"");
                pos += 5;
                pos += write_small_uint_buf(&mut prefix[pos..], y as u32);
                prefix[pos] = b'"';
                pos += 1;
                // SAFETY: prefix[..pos] is valid ASCII.
                output.push_str(unsafe { std::str::from_utf8_unchecked(&prefix[..pos]) });
            } else {
                output.push_str("<rect x=\"");
                write_svg_num(output, x);
                output.push_str("\" y=\"");
                write_svg_num(output, y);
                output.push('"');
            }
            output.push_str(&serialized);
        } else if let Some(rect) = rectangle.to_svg_rect() {
            rect.write_position(output);
            let attributes = rect.into_attributes();
            if previous_attributes.as_ref() != Some(&attributes) {
                serialized.clear();
                attributes.write_svg(&mut serialized, assume_default_colors);
                previous_attributes = Some(attributes);
                previous_fill_key = None;
            }
            output.push_str(&serialized);
        } else {
            rectangle
                .to_polygon()
                .to_svg_element()
                .write_svg(output, assume_default_colors);
        }
    }
}

/// Writes sibling rectangles in draw order, reusing attributes across positions.
pub(crate) struct RectangleList(pub Vec<Rectangle>);

impl Element for RectangleList {
    fn write_svg(&self, output: &mut String, assume_default_colors: bool) {
        write_rectangles_svg(&self.0, output, assume_default_colors);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_list_matches_individual_elements_when_styles_change() {
        let plain = Rectangle::new_square(
            Vertex::new(2.0, 3.0),
            1.0,
            CornerRadius::new_all(0.4),
            Some(Color::BLACK),
            ColoringStyle::Fill,
        );
        let moved = Rectangle {
            position: Vertex::new(6.0, 8.0),
            ..plain
        };
        let colored = Rectangle {
            color: Some(Color::from_hex("#287da080").unwrap()),
            ..moved
        };
        let path = Rectangle {
            corner_radius: CornerRadius::new(0.0, 0.1, 0.3, 0.4),
            ..colored
        };
        let list = RectangleList(vec![
            plain,
            moved,
            colored,
            path,
            colored,
            Rectangle {
                width: 3.0,
                ..colored
            },
            Rectangle {
                height: 2.0,
                ..colored
            },
            Rectangle {
                corner_radius: CornerRadius::new_all(0.2),
                ..colored
            },
            colored.with_rotation_octant(1),
            Rectangle {
                coloring_style: ColoringStyle::StrokeInside(0.25),
                ..colored
            },
            plain,
        ]);
        for assume_default_colors in [false, true] {
            let expected: String = list
                .0
                .iter()
                .map(|rectangle| {
                    rectangle
                        .to_svg_element()
                        .to_svg_string(assume_default_colors)
                })
                .collect();
            assert_eq!(list.to_svg_string(assume_default_colors), expected);
        }
    }

    #[test]
    fn test_with_stroke_style() {
        let rect_outside = Rectangle::new(
            Vertex::new(0.0, 0.0),
            10.0,
            10.0,
            CornerRadius::new_all(2.0),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::StrokeInside(1.0),
        );
        let rect_center = Rectangle::new(
            Vertex::new(0.5, 0.5),
            9.0,
            9.0,
            CornerRadius::new_all(1.5),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::StrokeCenter(1.0),
        );
        let rect_inside = Rectangle::new(
            Vertex::new(1.0, 1.0),
            8.0,
            8.0,
            CornerRadius::new_all(1.0),
            Some(Color::from_hex("#00ff00").unwrap()),
            ColoringStyle::StrokeOutside(1.0),
        );

        assert_eq!(
            rect_outside.with_stroke_style(ColoringStyle::StrokeInside(1.0)),
            rect_outside
        );
        assert_eq!(
            rect_center.with_stroke_style(ColoringStyle::StrokeCenter(1.0)),
            rect_center
        );
        assert_eq!(
            rect_inside.with_stroke_style(ColoringStyle::StrokeOutside(1.0)),
            rect_inside
        );

        assert_eq!(
            rect_center.with_stroke_style(ColoringStyle::StrokeOutside(1.0)),
            rect_inside
        );
        assert_eq!(
            rect_center.with_stroke_style(ColoringStyle::StrokeInside(1.0)),
            rect_outside
        );
    }
}
