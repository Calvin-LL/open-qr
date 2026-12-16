use crate::generate::canvas::svg::{Element, SvgNum};
use std::fmt::Write;

pub struct Image {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    href: String,
}

impl Image {
    pub fn new(x: f32, y: f32, width: f32, height: f32, href: &str) -> Self {
        Self {
            x,
            y,
            width,
            height,
            href: href.to_string(),
        }
    }

    pub fn set_x(&mut self, x: f32) {
        self.x = x;
    }

    pub fn set_y(&mut self, y: f32) {
        self.y = y;
    }

    pub fn set_width(&mut self, width: f32) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: f32) {
        self.height = height;
    }

    pub fn set_href(&mut self, href: String) {
        self.href = href;
    }

    pub fn x(&self) -> f32 {
        self.x
    }

    pub fn y(&self) -> f32 {
        self.y
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn href(&self) -> &str {
        &self.href
    }
}

impl Element for Image {
    fn write_svg(&self, output: &mut String, _: bool) {
        write!(
            output,
            "<image x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" href=\"{}\"/>",
            SvgNum(self.x),
            SvgNum(self.y),
            SvgNum(self.width),
            SvgNum(self.height),
            self.href
        )
        .unwrap();
    }
}
