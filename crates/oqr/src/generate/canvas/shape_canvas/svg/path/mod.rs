mod data;

use super::Element;
use crate::generate::canvas::{
    shape_canvas::{color::Color, svg::SvgColor},
    svg::SvgNum,
};
pub use data::*;
use std::fmt::Write;

pub struct Path {
    data: Data,
    x: f32,
    y: f32,
    fill_color: SvgColor,
    stroke_color: SvgColor,
    stroke_width: f32,
    style: String,
}

impl Path {
    pub fn new(data: Data, x: f32, y: f32) -> Self {
        Self {
            data,
            x,
            y,
            fill_color: SvgColor::None,
            stroke_color: SvgColor::None,
            stroke_width: 0.0,
            style: String::new(),
        }
    }

    pub fn set_data(&mut self, data: Data) {
        self.data = data;
    }

    pub fn set_x(&mut self, x: f32) {
        self.x = x;
    }

    pub fn set_y(&mut self, y: f32) {
        self.y = y;
    }

    pub fn set_fill_color(&mut self, fill_color: SvgColor) {
        self.fill_color = fill_color;
    }

    pub fn set_stroke_color(&mut self, stroke_color: SvgColor) {
        self.stroke_color = stroke_color;
    }

    pub fn set_style<T: ToString>(&mut self, style: T) {
        self.style = style.to_string();
    }

    pub fn set_stroke_width(&mut self, width: f32) {
        self.stroke_width = width;
    }

    pub fn data(&self) -> &Data {
        &self.data
    }

    pub fn x(&self) -> f32 {
        self.x
    }

    pub fn y(&self) -> f32 {
        self.y
    }

    pub fn fill_color(&self) -> SvgColor {
        self.fill_color
    }

    pub fn stroke_color(&self) -> SvgColor {
        self.stroke_color
    }

    pub fn stroke_width(&self) -> f32 {
        self.stroke_width
    }

    pub fn style(&self) -> &str {
        &self.style
    }
}

impl Element for Path {
    fn write_svg(&self, output: &mut String, assume_default_colors: bool) {
        output.push_str("<path");
        if !self.data.is_empty() {
            output.push_str(" d=\"");
            self.data.write_svg(output);
            output.push('"');
        }

        if self.x != 0.0 {
            write!(output, " x=\"{}\"", SvgNum(self.x)).unwrap();
        }

        if self.y != 0.0 {
            write!(output, " y=\"{}\"", SvgNum(self.y)).unwrap();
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
