use super::Element;
use crate::generate::canvas::{
    shape_canvas::{color::Color, svg::SvgColor},
    svg::{SvgNum, write_svg_num},
};
use std::fmt::Write;

pub struct Rect {
    x: f32,
    y: f32,
    attributes: RectAttributes,
}

#[derive(PartialEq)]
pub(crate) struct RectAttributes {
    width: f32,
    height: f32,
    rx: f32,
    ry: f32,
    fill_color: SvgColor,
    stroke_color: SvgColor,
    stroke_width: f32,
    style: String,
}

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32, rx: f32, ry: f32) -> Self {
        Self {
            x,
            y,
            attributes: RectAttributes {
                width,
                height,
                rx,
                ry,
                fill_color: SvgColor::None,
                stroke_color: SvgColor::None,
                stroke_width: 0.0,
                style: String::new(),
            },
        }
    }

    pub fn set_x(&mut self, x: f32) {
        self.x = x;
    }

    pub fn set_y(&mut self, y: f32) {
        self.y = y;
    }

    pub fn set_width(&mut self, width: f32) {
        self.attributes.width = width;
    }

    pub fn set_height(&mut self, height: f32) {
        self.attributes.height = height;
    }

    pub fn set_rx(&mut self, rx: f32) {
        self.attributes.rx = rx;
    }

    pub fn set_ry(&mut self, ry: f32) {
        self.attributes.ry = ry;
    }

    pub fn set_fill_color(&mut self, fill_color: SvgColor) {
        self.attributes.fill_color = fill_color;
    }

    pub fn set_stroke_color(&mut self, stroke_color: SvgColor) {
        self.attributes.stroke_color = stroke_color;
    }

    pub fn set_style<T: ToString>(&mut self, style: T) {
        self.attributes.style = style.to_string();
    }

    pub fn set_stroke_width(&mut self, width: f32) {
        self.attributes.stroke_width = width;
    }

    pub fn x(&self) -> f32 {
        self.x
    }

    pub fn y(&self) -> f32 {
        self.y
    }

    pub fn width(&self) -> f32 {
        self.attributes.width
    }

    pub fn height(&self) -> f32 {
        self.attributes.height
    }

    pub fn rx(&self) -> f32 {
        self.attributes.rx
    }

    pub fn ry(&self) -> f32 {
        self.attributes.ry
    }

    pub fn fill_color(&self) -> SvgColor {
        self.attributes.fill_color
    }

    pub fn stroke_color(&self) -> SvgColor {
        self.attributes.stroke_color
    }

    pub fn stroke_width(&self) -> f32 {
        self.attributes.stroke_width
    }

    pub fn style(&self) -> &str {
        &self.attributes.style
    }

    pub(crate) fn into_attributes(self) -> RectAttributes {
        self.attributes
    }

    pub(crate) fn write_position(&self, output: &mut String) {
        output.push_str("<rect x=\"");
        write_svg_num(output, self.x);
        output.push_str("\" y=\"");
        write_svg_num(output, self.y);
        output.push('"');
    }
}

impl RectAttributes {
    pub(crate) fn write_svg(&self, output: &mut String, assume_default_colors: bool) {
        if self.width != 0.0 {
            write!(output, " width=\"{}\"", SvgNum(self.width)).unwrap();
        }

        if self.height != 0.0 {
            write!(output, " height=\"{}\"", SvgNum(self.height)).unwrap();
        }

        if self.rx > 0.0 {
            write!(output, " rx=\"{}\"", SvgNum(self.rx)).unwrap();
        }

        // per the SVG auto rules a missing ry takes the rx value, so an equal
        // ry never needs serializing
        if self.ry > 0.0 && self.ry != self.rx {
            write!(output, " ry=\"{}\"", SvgNum(self.ry)).unwrap();
        }

        if !(assume_default_colors && self.fill_color == SvgColor::Color(Color::BLACK)) {
            write!(output, " fill=\"{}\"", self.fill_color).unwrap();
        }

        if !(assume_default_colors && self.stroke_color == SvgColor::None) {
            write!(output, " stroke=\"{}\"", self.stroke_color).unwrap();
        }

        if self.stroke_width != 0.0 {
            write!(output, " stroke-width=\"{}\"", SvgNum(self.stroke_width)).unwrap();
        }

        if !self.style.is_empty() {
            write!(output, " style=\"{}\"", self.style).unwrap();
        }
        output.push_str("/>");
    }
}

impl Element for Rect {
    fn write_svg(&self, output: &mut String, assume_default_colors: bool) {
        self.write_position(output);
        self.attributes.write_svg(output, assume_default_colors);
    }
}
