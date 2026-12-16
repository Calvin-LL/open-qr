use crate::generate::{canvas::svg::FlipIfNegZero, utils::to_precision::ToPrecision};
use bitmask_enum::bitmask;
use serde::{Deserialize, Serialize};
/// in this module, the origin is the top left corner of the screen
/// just like in SVG
use std::{
    hash::{Hash, Hasher},
    ops::{Add, Sub},
};
#[cfg(feature = "wasm")]
use tsify::Tsify;

mod rectangle;
pub use rectangle::*;
mod polygon;
pub use polygon::*;

#[bitmask(u8)]
pub enum DirectionMask {
    Up,
    Down,
    Left,
    Right,
}

pub trait Shape {
    /// returns the bounds of the shape as a tuple of (min_x, min_y, max_x, max_y)
    fn bounds(&self) -> ((f32, f32), (f32, f32));

    /// returns the area of the shape
    fn area(&self) -> f32 {
        let bounds = self.bounds();
        let width = bounds.1.0 - bounds.0.0;
        let height = bounds.1.1 - bounds.0.1;
        width * height
    }

    fn to_svg_element(&self) -> Box<dyn super::super::svg::Element>;
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(tag = "type", content = "strokeWidth", rename_all = "camelCase")]
pub enum ColoringStyle {
    Fill,
    StrokeCenter(f32),
    StrokeOutside(f32),
    StrokeInside(f32),
}

impl Hash for ColoringStyle {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match self {
            ColoringStyle::Fill => state.write_u8(0),
            ColoringStyle::StrokeCenter(width) => {
                state.write_u8(1);
                width.flip_if_neg_zero().to_bits().hash(state);
            }
            ColoringStyle::StrokeOutside(width) => {
                state.write_u8(2);
                width.flip_if_neg_zero().to_bits().hash(state);
            }
            ColoringStyle::StrokeInside(width) => {
                state.write_u8(3);
                width.flip_if_neg_zero().to_bits().hash(state);
            }
        }
    }
}

impl Eq for ColoringStyle {}

impl ColoringStyle {
    pub fn stroke_width(&self) -> f32 {
        match self {
            ColoringStyle::StrokeCenter(width) => *width,
            ColoringStyle::StrokeOutside(width) => *width,
            ColoringStyle::StrokeInside(width) => *width,
            ColoringStyle::Fill => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Right,
    Left,
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction2 {
    Center,
    TopLeft,
    TopMiddle,
    TopRight,
    RightMiddle,
    BottomRight,
    BottomMiddle,
    BottomLeft,
    LeftMiddle,
}

pub trait VertexLike {
    fn set_x(&mut self, x: f32);
    fn set_y(&mut self, y: f32);

    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn vertex(&self) -> Vertex;

    fn distance_to_origin(&self) -> f32 {
        (self.x() * self.x() + self.y() * self.y()).sqrt()
    }

    fn distance_to(&self, v: &impl VertexLike) -> f32 {
        ((self.x() - v.x()) * (self.x() - v.x()) + (self.y() - v.y()) * (self.y() - v.y())).sqrt()
    }

    fn offset_by(&mut self, x: f32, y: f32) {
        self.set_x(self.x() + x);
        self.set_y(self.y() + y);
    }
    fn offset(&self, x: f32, y: f32) -> Self;

    /// returns the direction of self relative to v
    /// if the two vertices share no axis, returns None
    /// if the two vertices are the same, returns None
    fn relative_to<T: VertexLike>(&self, v: &T) -> Option<Direction> {
        if self.x() == v.x() {
            if self.y() > v.y() {
                Some(Direction::Below)
            } else if self.y() < v.y() {
                Some(Direction::Above)
            } else {
                None
            }
        } else if self.y() == v.y() {
            if self.x() > v.x() {
                Some(Direction::Right)
            } else if self.x() < v.x() {
                Some(Direction::Left)
            } else {
                None
            }
        } else {
            None
        }
    }

    /// returns the direction of self relative to v
    fn relative_to_2<T: VertexLike>(&self, v: &T) -> Direction2 {
        let x_diff = self.x() - v.x();
        let y_diff = self.y() - v.y();

        let x_diff_sign: i8 = if x_diff < 0.0 {
            -1
        } else if x_diff > 0.0 {
            1
        } else {
            0
        };
        let y_diff_sign: i8 = if y_diff < 0.0 {
            -1
        } else if y_diff > 0.0 {
            1
        } else {
            0
        };

        match (x_diff_sign, y_diff_sign) {
            (-1, -1) => Direction2::TopLeft,
            (0, -1) => Direction2::TopMiddle,
            (1, -1) => Direction2::TopRight,
            (1, 0) => Direction2::RightMiddle,
            (1, 1) => Direction2::BottomRight,
            (0, 1) => Direction2::BottomMiddle,
            (-1, 1) => Direction2::BottomLeft,
            (-1, 0) => Direction2::LeftMiddle,
            (0, 0) => Direction2::Center,
            _ => unreachable!(),
        }
    }

    fn move_towards(&mut self, distance: f32, direction: Direction) {
        match direction {
            Direction::Right => self.set_x(self.x() + distance),
            Direction::Left => self.set_x(self.x() - distance),
            Direction::Above => self.set_y(self.y() - distance),
            Direction::Below => self.set_y(self.y() + distance),
        }
    }

    fn move_away_from(&mut self, distance: f32, direction: Direction) {
        match direction {
            Direction::Right => self.set_x(self.x() - distance),
            Direction::Left => self.set_x(self.x() + distance),
            Direction::Above => self.set_y(self.y() + distance),
            Direction::Below => self.set_y(self.y() - distance),
        }
    }

    fn moved_towards(&self, distance: f32, direction: Direction) -> Self;
    fn moved_away_from(&self, distance: f32, direction: Direction) -> Self;

    fn to_precision(&self, precision: u8) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    x: f32,
    y: f32,
}

impl Eq for Vertex {}

impl Hash for Vertex {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.x.to_bits().hash(state);
        self.y.to_bits().hash(state);
    }
}

impl Add for Vertex {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            y: self.y + other.y,
        }
    }
}

impl Sub for Vertex {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            y: self.y - other.y,
        }
    }
}

impl VertexLike for Vertex {
    fn set_x(&mut self, x: f32) {
        self.x = x.flip_if_neg_zero();
    }
    fn set_y(&mut self, y: f32) {
        self.y = y.flip_if_neg_zero();
    }

    fn x(&self) -> f32 {
        self.x
    }
    fn y(&self) -> f32 {
        self.y
    }
    fn vertex(&self) -> Vertex {
        *self
    }

    fn offset(&self, x: f32, y: f32) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.offset_by(x, y);
        new_vertex
    }

    fn moved_towards(&self, distance: f32, direction: Direction) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.move_towards(distance, direction);
        new_vertex
    }
    fn moved_away_from(&self, distance: f32, direction: Direction) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.move_away_from(distance, direction);
        new_vertex
    }

    fn to_precision(&self, precision: u8) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.set_x(new_vertex.x().to_precision(precision));
        new_vertex.set_y(new_vertex.y().to_precision(precision));
        new_vertex
    }
}

impl Vertex {
    pub fn new(x: f32, y: f32) -> Self {
        assert!(x.is_finite(), "X must be finite");
        assert!(y.is_finite(), "Y must be finite");

        Self {
            x: x.flip_if_neg_zero(),
            y: y.flip_if_neg_zero(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundedVertex {
    vertex: Vertex,
    radius: f32,
}

impl Eq for RoundedVertex {}

impl Hash for RoundedVertex {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.vertex.hash(state);
        self.radius.flip_if_neg_zero().to_bits().hash(state);
    }
}

impl VertexLike for RoundedVertex {
    fn set_x(&mut self, x: f32) {
        self.vertex.set_x(x);
    }
    fn set_y(&mut self, y: f32) {
        self.vertex.set_y(y);
    }

    fn x(&self) -> f32 {
        self.vertex.x()
    }
    fn y(&self) -> f32 {
        self.vertex.y()
    }
    fn vertex(&self) -> Vertex {
        self.vertex
    }

    fn offset_by(&mut self, x: f32, y: f32) {
        self.vertex.offset_by(x, y);
        self.radius += x.abs().min(y.abs());
    }

    fn offset(&self, x: f32, y: f32) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.offset_by(x, y);
        new_vertex
    }

    fn moved_towards(&self, distance: f32, direction: Direction) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.move_towards(distance, direction);
        new_vertex
    }
    fn moved_away_from(&self, distance: f32, direction: Direction) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.move_away_from(distance, direction);
        new_vertex
    }

    fn to_precision(&self, precision: u8) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.set_x(new_vertex.x().to_precision(precision));
        new_vertex.set_y(new_vertex.y().to_precision(precision));
        new_vertex
    }
}

impl RoundedVertex {
    pub fn new(x: f32, y: f32, radius: f32) -> Self {
        assert!(radius.is_finite(), "Radius must be finite");

        Self {
            vertex: Vertex::new(x, y),
            radius,
        }
    }

    pub fn radius(&self) -> f32 {
        self.radius
    }

    pub fn set_radius(&mut self, radius: f32) {
        assert!(radius.is_finite(), "Radius must be finite");
        self.radius = radius;
    }

    pub fn with_radius(&self, radius: f32) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.set_radius(radius);
        new_vertex
    }

    pub fn negate_radius(&mut self) {
        self.radius = -self.radius;
    }

    pub fn negated_radius(&self) -> Self {
        let mut new_vertex = self.clone();
        new_vertex.negate_radius();
        new_vertex
    }

    /// Shifts the vertex by the given offset.
    pub fn shift(&mut self, offset: Vertex) {
        self.vertex = self.vertex + offset;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
#[serde(rename_all = "camelCase")]
pub struct CornerRadius {
    top_left: f32,
    top_right: f32,
    bottom_left: f32,
    bottom_right: f32,
}

impl Hash for CornerRadius {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.top_left.flip_if_neg_zero().to_bits().hash(state);
        self.top_right.flip_if_neg_zero().to_bits().hash(state);
        self.bottom_right.flip_if_neg_zero().to_bits().hash(state);
        self.bottom_left.flip_if_neg_zero().to_bits().hash(state);
    }
}

impl CornerRadius {
    pub fn new_all(radius: f32) -> Self {
        assert!(radius >= 0.0, "Radius must be non-negative");
        assert!(radius.is_finite(), "Radius must be finite");

        Self {
            top_left: radius,
            top_right: radius,
            bottom_left: radius,
            bottom_right: radius,
        }
    }

    pub fn new(top_left: f32, top_right: f32, bottom_right: f32, bottom_left: f32) -> Self {
        assert!(
            top_left >= 0.0,
            "Top left corner radius must be non-negative"
        );
        assert!(
            top_right >= 0.0,
            "Top right corner radius must be non-negative"
        );
        assert!(
            bottom_left >= 0.0,
            "Bottom left corner radius must be non-negative"
        );
        assert!(
            bottom_right >= 0.0,
            "Bottom right corner radius must be non-negative"
        );
        assert!(
            top_left.is_finite(),
            "Top left corner radius must be finite"
        );
        assert!(
            top_right.is_finite(),
            "Top right corner radius must be finite"
        );
        assert!(
            bottom_left.is_finite(),
            "Bottom left corner radius must be finite"
        );
        assert!(
            bottom_right.is_finite(),
            "Bottom right corner radius must be finite"
        );

        Self {
            top_left,
            top_right,
            bottom_left,
            bottom_right,
        }
    }

    pub fn top_left(&self) -> f32 {
        self.top_left
    }
    pub fn top_right(&self) -> f32 {
        self.top_right
    }
    pub fn bottom_left(&self) -> f32 {
        self.bottom_left
    }
    pub fn bottom_right(&self) -> f32 {
        self.bottom_right
    }
    pub fn set_top_left(&mut self, top_left: f32) {
        self.top_left = top_left;
    }
    pub fn set_top_right(&mut self, top_right: f32) {
        self.top_right = top_right;
    }
    pub fn set_bottom_right(&mut self, bottom_right: f32) {
        self.bottom_right = bottom_right;
    }
    pub fn set_bottom_left(&mut self, bottom_left: f32) {
        self.bottom_left = bottom_left;
    }
    pub fn with_top_left(mut self, top_left: f32) -> Self {
        self.top_left = top_left;
        self
    }
    pub fn with_top_right(mut self, top_right: f32) -> Self {
        self.top_right = top_right;
        self
    }
    pub fn with_bottom_right(mut self, bottom_right: f32) -> Self {
        self.bottom_right = bottom_right;
        self
    }
    pub fn with_bottom_left(mut self, bottom_left: f32) -> Self {
        self.bottom_left = bottom_left;
        self
    }

    pub fn is_all_same(&self) -> bool {
        self.top_left == self.top_right
            && self.top_right == self.bottom_right
            && self.bottom_right == self.bottom_left
    }

    pub fn is_all_zero(&self) -> bool {
        self.top_left == 0.0
            && self.top_right == 0.0
            && self.bottom_left == 0.0
            && self.bottom_right == 0.0
    }

    /// Returns a new corner radius with the corners rotated to the given amount
    /// of quarter (90 degrees) clockwise.
    pub fn to_rotated(self, quarter: i8) -> Self {
        let mut new_corner_radius = [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ];
        let quarter = if quarter < 0 { quarter + 4 } else { quarter } as usize;
        // shift the values to the right by the given amount
        new_corner_radius.rotate_right(quarter);
        Self {
            top_left: new_corner_radius[0],
            top_right: new_corner_radius[1],
            bottom_right: new_corner_radius[2],
            bottom_left: new_corner_radius[3],
        }
    }

    // Returns a new corner radius with the corners.max(max)
    pub fn clamped(self, min: f32, max: f32) -> Self {
        Self {
            top_left: self.top_left.clamp(min, max),
            top_right: self.top_right.clamp(min, max),
            bottom_right: self.bottom_right.clamp(min, max),
            bottom_left: self.bottom_left.clamp(min, max),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = f32> {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
        .into_iter()
    }

    pub fn zero_directions(&self, directions: DirectionMask) -> Self {
        let mut new_corner_radius = self.clone();
        if directions.contains(DirectionMask::Up) {
            new_corner_radius.top_left = 0.0;
            new_corner_radius.top_right = 0.0;
        }
        if directions.contains(DirectionMask::Down) {
            new_corner_radius.bottom_left = 0.0;
            new_corner_radius.bottom_right = 0.0;
        }
        if directions.contains(DirectionMask::Left) {
            new_corner_radius.top_left = 0.0;
            new_corner_radius.bottom_left = 0.0;
        }
        if directions.contains(DirectionMask::Right) {
            new_corner_radius.top_right = 0.0;
            new_corner_radius.bottom_right = 0.0;
        }
        new_corner_radius
    }
}

impl Add<f32> for CornerRadius {
    type Output = Self;
    fn add(self, other: f32) -> Self {
        Self {
            top_left: self.top_left + other,
            top_right: self.top_right + other,
            bottom_right: self.bottom_right + other,
            bottom_left: self.bottom_left + other,
        }
    }
}

impl Sub<f32> for CornerRadius {
    type Output = Self;
    fn sub(self, other: f32) -> Self {
        Self {
            top_left: self.top_left - other,
            top_right: self.top_right - other,
            bottom_right: self.bottom_right - other,
            bottom_left: self.bottom_left - other,
        }
    }
}

pub trait EdgeLike<V: VertexLike> {
    fn order(v1: V, v2: V) -> (V, V) {
        if v1.distance_to_origin() < v2.distance_to_origin() {
            (v1, v2)
        } else if v1.distance_to_origin() > v2.distance_to_origin() {
            (v2, v1)
        } else {
            if v1.x() < v2.x() {
                (v1, v2)
            } else if v1.x() > v2.x() {
                (v2, v1)
            } else {
                if v1.y() < v2.y() { (v1, v2) } else { (v2, v1) }
            }
        }
    }

    fn start(&self) -> V;
    fn end(&self) -> V;
    fn vertices(&self) -> [V; 2];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge {
    start: Vertex,
    end: Vertex,
}

impl Edge {
    /// Creates a new edge from the given start and end positions.
    /// The start position is guaranteed to be the one closest to the origin.
    /// if the distance is equal, the start position is the one with the lowest x then y coordinate.
    pub fn new(v1: Vertex, v2: Vertex) -> Self {
        let (start, end) = Edge::order(v1, v2);
        Self { start, end }
    }
}

impl EdgeLike<Vertex> for Edge {
    fn start(&self) -> Vertex {
        self.start
    }
    fn end(&self) -> Vertex {
        self.end
    }

    fn vertices(&self) -> [Vertex; 2] {
        [self.start, self.end]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RoundedEdge {
    start: RoundedVertex,
    end: RoundedVertex,
}

impl RoundedEdge {
    /// Creates a new edge from the given start and end positions.
    /// The start position is guaranteed to be the one closest to the origin.
    /// if the distance is equal, the start position is the one with the lowest x then y coordinate.
    pub fn new(v1: RoundedVertex, v2: RoundedVertex) -> Self {
        let (start, end) = RoundedEdge::order(v1, v2);
        Self { start, end }
    }
}

impl EdgeLike<RoundedVertex> for RoundedEdge {
    fn start(&self) -> RoundedVertex {
        self.start
    }
    fn end(&self) -> RoundedVertex {
        self.end
    }
    fn vertices(&self) -> [RoundedVertex; 2] {
        [self.start, self.end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_minus_direction() {
        let v1 = Vertex::new(1.0, 2.0);
        let v2 = Vertex::new(1.0, 1.0);

        assert_eq!(v1.relative_to(&v2), Some(Direction::Below));
        assert_eq!(v2.relative_to(&v1), Some(Direction::Above));

        let v3 = Vertex::new(2.0, 1.0);

        assert_eq!(v3.relative_to(&v2), Some(Direction::Right));
        assert_eq!(v2.relative_to(&v3), Some(Direction::Left));

        // no shared axis
        assert_eq!(v3.relative_to(&v1), None);
        assert_eq!(v1.relative_to(&v3), None);

        // same vertex
        assert_eq!(v1.relative_to(&v1), None);
    }
}
