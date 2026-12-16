use crate::generate::canvas::shape_canvas::color::Color;
use std::fmt::{Display, Formatter, Write};

mod group;
mod image;
pub mod path;
mod raw_svg;
mod rect;
pub use group::*;
pub use image::*;
pub use path::*;
pub use raw_svg::*;
pub use rect::*;

pub trait Element {
    fn write_svg(&self, output: &mut String, assume_default_colors: bool);

    fn to_svg_string(&self, assume_default_colors: bool) -> String {
        let mut output = String::new();
        self.write_svg(&mut output, assume_default_colors);
        output
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SvgColor {
    None,
    Color(Color),
}

impl Display for SvgColor {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            SvgColor::None => formatter.write_str("none"),
            SvgColor::Color(color) => Display::fmt(color, formatter),
        }
    }
}

pub struct Svg {
    bounds: ((f32, f32), (f32, f32)),
    elements: Vec<Box<dyn Element>>,
}

impl Svg {
    pub fn new(bounds: ((f32, f32), (f32, f32))) -> Self {
        Self {
            bounds,
            elements: Vec::new(),
        }
    }

    pub fn add_element(&mut self, element: Box<dyn Element>) {
        self.elements.push(element);
    }

    pub fn elements(&self) -> &[Box<dyn Element>] {
        &self.elements
    }

    pub fn to_svg_string(&self, assume_default_colors: bool) -> String {
        let (min_x, min_y) = self.bounds.0;
        let (max_x, max_y) = self.bounds.1;
        let width = max_x - min_x;
        let height = max_y - min_y;
        // a rect element with rounded corners serializes to about 50 bytes;
        // reserving up front skips the growth copies of a large output
        let mut output = String::with_capacity(self.elements.len() * 56 + 128);
        write!(
            output,
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{} {} {} {}\">",
            SvgNum(min_x),
            SvgNum(min_y),
            SvgNum(width),
            SvgNum(height)
        )
        .unwrap();
        for element in &self.elements {
            element.write_svg(&mut output, assume_default_colors);
        }
        output.push_str("</svg>");
        output
    }
}

/// An f32 formatted for SVG output.
///
/// Values that are exactly integers take the integer formatting path, which
/// avoids the shortest float representation machinery; that machinery
/// dominates serialization time when most coordinates are whole module
/// positions. It also normalizes -0 to 0.
pub struct SvgNum(pub f32);

impl Display for SvgNum {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        let value = if self.0 == 0.0 { 0.0 } else { self.0 };
        // f32 values with a fractional part of zero below 2^24 are exact
        // integers, so the cast loses nothing
        if value == value.trunc() && value.abs() < 16_777_216.0 {
            Display::fmt(&(value as i32), formatter)
        } else {
            Display::fmt(&value, formatter)
        }
    }
}

/// Two-digit lookup table for fast base-10 formatting without division.
const DIGITS2: &[u8; 200] = b"\
00010203040506070809\
10111213141516171819\
20212223242526272829\
30313233343536373839\
40414243444546474849\
50515253545556575859\
60616263646566676869\
70717273747576777879\
80818283848586878889\
90919293949596979899";

/// Writes a non-negative integer `< 1000` into `buf` and returns the number of
/// bytes written (1..=3).
#[inline(always)]
pub(crate) fn write_small_uint_buf(buf: &mut [u8], v: u32) -> usize {
    if v < 10 {
        buf[0] = b'0' + v as u8;
        1
    } else if v < 100 {
        let i = (v as usize) * 2;
        buf[0] = DIGITS2[i];
        buf[1] = DIGITS2[i + 1];
        2
    } else {
        let hundreds = v / 100;
        let rem = (v - hundreds * 100) as usize * 2;
        buf[0] = b'0' + hundreds as u8;
        buf[1] = DIGITS2[rem];
        buf[2] = DIGITS2[rem + 1];
        3
    }
}

/// Appends an `i32` in base 10 directly to `output` without going through
/// `core::fmt::write`.
#[inline]
pub(crate) fn write_svg_int(output: &mut String, value: i32) {
    if (0..1000).contains(&value) {
        let v = value as u32;
        // SAFETY: all appended bytes are ASCII digits.
        let vec = unsafe { output.as_mut_vec() };
        if v < 10 {
            vec.push(b'0' + v as u8);
        } else if v < 100 {
            let i = (v as usize) * 2;
            vec.extend_from_slice(&DIGITS2[i..i + 2]);
        } else {
            let hundreds = v / 100;
            let rem = (v - hundreds * 100) as usize * 2;
            let bytes = [b'0' + hundreds as u8, DIGITS2[rem], DIGITS2[rem + 1]];
            vec.extend_from_slice(&bytes);
        }
        return;
    }

    let mut buf = [0u8; 12];
    let mut pos = buf.len();
    let negative = value < 0;
    let mut n = value.unsigned_abs();
    while n >= 100 {
        let rem = (n % 100) as usize * 2;
        n /= 100;
        pos -= 2;
        buf[pos] = DIGITS2[rem];
        buf[pos + 1] = DIGITS2[rem + 1];
    }
    if n >= 10 {
        let rem = (n as usize) * 2;
        pos -= 2;
        buf[pos] = DIGITS2[rem];
        buf[pos + 1] = DIGITS2[rem + 1];
    } else {
        pos -= 1;
        buf[pos] = b'0' + n as u8;
    }
    if negative {
        pos -= 1;
        buf[pos] = b'-';
    }
    // SAFETY: bytes are ASCII digits and optional '-'.
    output.push_str(unsafe { std::str::from_utf8_unchecked(&buf[pos..]) });
}

/// Appends an `f32` in the exact same format as `SvgNum`, bypassing
/// `core::fmt::write` for integer values.
#[inline]
pub(crate) fn write_svg_num(output: &mut String, value: f32) {
    let value = if value == 0.0 { 0.0 } else { value };
    if value == value.trunc() && value.abs() < 16_777_216.0 {
        write_svg_int(output, value as i32);
    } else {
        write!(output, "{value}").unwrap();
    }
}

struct SvgNumCacheTable {
    tags: [[u32; 2]; 256],
    lens: [[u8; 2]; 256],
    bufs: [[[u8; 16]; 2]; 256],
    replace_way: [u8; 256],
}

impl SvgNumCacheTable {
    #[cold]
    fn new_boxed() -> Box<Self> {
        Box::new(Self {
            // u32::MAX is a NaN bit pattern and never matches finite coordinates.
            tags: [[u32::MAX; 2]; 256],
            lens: [[0; 2]; 256],
            bufs: [[[0; 16]; 2]; 256],
            replace_way: [0; 256],
        })
    }
}

/// Lazily-allocated 2-way set-associative cache (256 sets x 2 ways = 512 entries)
/// for repeated non-integer `f32` SVG coordinates (such as `col +/- radius` across
/// thousands of rounded QR module corners). Flat/integer SVGs pay zero setup cost.
pub(crate) struct SvgNumCache {
    table: Option<Box<SvgNumCacheTable>>,
}

impl SvgNumCache {
    pub(crate) fn new() -> Self {
        Self { table: None }
    }

    #[inline]
    pub(crate) fn write_num(&mut self, output: &mut String, value: f32) {
        let value = if value == 0.0 { 0.0 } else { value };
        if value == value.trunc() && value.abs() < 16_777_216.0 {
            write_svg_int(output, value as i32);
            return;
        }
        let table = self.table.get_or_insert_with(SvgNumCacheTable::new_boxed);
        let bits = value.to_bits();
        let set = (bits.wrapping_mul(0x9e37_79b9) >> 24) as usize;
        if table.tags[set][0] == bits {
            let len = table.lens[set][0] as usize;
            // SAFETY: cached slices were copied directly from valid UTF-8 in `output`.
            output.push_str(unsafe { std::str::from_utf8_unchecked(&table.bufs[set][0][..len]) });
            return;
        }
        if table.tags[set][1] == bits {
            let len = table.lens[set][1] as usize;
            // SAFETY: cached slices were copied directly from valid UTF-8 in `output`.
            output.push_str(unsafe { std::str::from_utf8_unchecked(&table.bufs[set][1][..len]) });
            return;
        }
        let start = output.len();
        write!(output, "{value}").unwrap();
        let written = &output.as_bytes()[start..];
        if written.len() <= 16 {
            let way = if table.tags[set][0] == u32::MAX {
                0
            } else if table.tags[set][1] == u32::MAX {
                1
            } else {
                let w = table.replace_way[set] as usize;
                table.replace_way[set] = (w ^ 1) as u8;
                w
            };
            table.tags[set][way] = bits;
            table.lens[set][way] = written.len() as u8;
            table.bufs[set][way][..written.len()].copy_from_slice(written);
        }
    }
}

pub trait FlipIfNegZero {
    fn flip_if_neg_zero(&self) -> Self;
}

impl FlipIfNegZero for f32 {
    fn flip_if_neg_zero(&self) -> Self {
        if *self == -0.0 { 0.0 } else { *self }
    }
}
