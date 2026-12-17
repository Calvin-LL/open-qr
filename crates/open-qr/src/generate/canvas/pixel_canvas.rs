use crate::{
    generate::{canvas::Vertex, source::SourceInternal, utils::RowCol},
    symbol::BitMatrix,
};
#[cfg(test)]
use rqrr::SimpleGrid;
use std::fmt::Display;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pixel {
    pub value: bool,
    reserved: bool,
    source: SourceInternal,
}

impl Pixel {
    pub fn new(value: bool, reserved: bool, source: SourceInternal) -> Self {
        Self {
            value,
            reserved,
            source,
        }
    }

    pub fn reserved(&self) -> bool {
        self.reserved
    }

    pub fn source(&self) -> &SourceInternal {
        &self.source
    }
}

/// A square matrix of qr code pixels
#[derive(Debug, Clone)]
pub struct PixelCanvas {
    pixels: Vec<Option<Pixel>>,
    /// The size of the pixel matrix in pixels
    /// in both width and height
    size: u8, // max size (version 40) is 177
}

impl PixelCanvas {
    /// The modules without their sources.
    pub(crate) fn to_bit_matrix(&self) -> BitMatrix {
        let size = self.size();
        let mut packed_bits = vec![0; (usize::from(size) * usize::from(size)).div_ceil(8)];
        for (index, (_, module)) in self.iter().enumerate() {
            if module.as_ref().is_some_and(|module| module.value) {
                packed_bits[index / 8] |= 1 << (index % 8);
            }
        }
        BitMatrix::from_packed_bits(size, packed_bits)
    }

    pub fn new(size: u8) -> Self {
        Self {
            pixels: vec![None; size as usize * size as usize],
            size,
        }
    }

    // returns an iterator over the pixels with their coordinates (y, x)
    pub fn iter(&self) -> impl Iterator<Item = (RowCol<u8>, &Option<Pixel>)> {
        self.pixels.iter().enumerate().map(|(index, pixel)| {
            let row = index / self.size as usize;
            let col = index % self.size as usize;
            (RowCol(row as u8, col as u8), pixel)
        })
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (RowCol<u8>, &mut Option<Pixel>)> {
        self.pixels.iter_mut().enumerate().map(|(index, pixel)| {
            let row = index / self.size as usize;
            let col = index % self.size as usize;
            (RowCol(row as u8, col as u8), pixel)
        })
    }

    /// returns an iterator over the rows of pixels
    pub fn rows(&self) -> impl Iterator<Item = &[Option<Pixel>]> {
        self.pixels.chunks(self.size as usize)
    }

    /// returns an iterator over the rows of pixels
    pub fn rows_mut(&mut self) -> impl Iterator<Item = &mut [Option<Pixel>]> {
        self.pixels.chunks_mut(self.size as usize)
    }

    pub fn center_vertex(&self) -> Vertex {
        Vertex::new(self.size as f32 / 2.0, self.size as f32 / 2.0)
    }

    /// Get the pixel at (row, col)
    pub fn get_pixel(&self, coords: RowCol<u8>) -> &Option<Pixel> {
        if coords.row() >= self.size || coords.col() >= self.size {
            return &None;
        }
        let index = coords.row() as usize * self.size as usize + coords.col() as usize;
        &self.pixels[index]
    }

    pub fn has_pixel(&self, coords: RowCol<u8>) -> bool {
        if coords.row() >= self.size || coords.col() >= self.size {
            return false;
        }
        let index = coords.row() as usize * self.size as usize + coords.col() as usize;
        self.pixels[index].is_some()
    }

    // /// Get a mutable reference to the pixel at (row, col)
    // pub fn get_pixel_mut(&mut self, row: u8, col: u8) -> &mut Option<Pixel> {
    //     let index = row as usize * self.size as usize + col as usize;
    //     &mut self.pixels[index]
    // }

    /// Set the pixel at (row, col)
    /// each pixel can only be set once
    pub fn set_pixel(&mut self, coords: RowCol<u8>, pixel: Pixel) {
        assert!(
            self.get_pixel(coords).is_none(),
            "Pixel at (row, col) already set"
        );

        let index = coords.row() as usize * self.size as usize + coords.col() as usize;
        self.pixels[index] = Some(pixel);
    }

    /// Set pixel value at (row, col)
    /// the pixel must be set first
    pub fn set_pixel_value(&mut self, coords: RowCol<u8>, value: bool) {
        assert!(
            self.get_pixel(coords).is_some(),
            "Pixel at {coords:?} not set",
        );

        let index = coords.row() as usize * self.size as usize + coords.col() as usize;
        self.pixels[index].as_mut().unwrap().value = value;
    }

    /// Flat row-major slice of all pixels in the matrix.
    #[inline]
    pub(crate) fn pixels(&self) -> &[Option<Pixel>] {
        &self.pixels
    }

    /// Mutable flat row-major slice of all pixels in the matrix.
    #[inline]
    pub(crate) fn pixels_mut(&mut self) -> &mut [Option<Pixel>] {
        &mut self.pixels
    }

    /// Get the size of the pixel matrix
    pub fn size(&self) -> u8 {
        self.size
    }

    /// Get the total number of pixels
    pub fn pixels_count(&self) -> u16 {
        self.size as u16 * self.size as u16
    }

    // /// XOR the pixel value at (row, col) with the given value
    // pub fn xor(&mut self, coords: RowCol<u8>, value: bool) {
    //     let index = coords.row() as usize * self.size as usize + coords.col() as usize;
    //     self.pixels[index].as_mut().unwrap().value ^= value;
    // }

    #[cfg(test)]
    pub fn to_simple_grid(&self) -> SimpleGrid {
        SimpleGrid::from_func(self.size as usize, |x, y| {
            if let Some(pixel) = self.get_pixel(RowCol(y as u8, x as u8)) {
                pixel.value
            } else {
                false
            }
        })
    }
}

impl Display for PixelCanvas {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for row in 0..self.size {
            for col in 0..self.size {
                let pixel = self.get_pixel(RowCol(row, col));
                let char = if let Some(pixel) = pixel {
                    if pixel.value {
                        "██"
                    } else {
                        if pixel.reserved { "░░" } else { ".." }
                    }
                } else {
                    "  "
                };
                write!(f, "{}", char)?;
            }
            if row < self.size - 1 {
                writeln!(f)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
impl PixelCanvas {
    /// Create a PixelCanvas from a flat array of pixel values
    pub fn from_values(size: u8, values: &[u8]) -> Self {
        assert_eq!(values.len(), size as usize * size as usize);
        let pixels = values
            .iter()
            .map(|&v| {
                Some(Pixel {
                    value: v != 0,
                    reserved: false,
                    source: SourceInternal::AlignmentInner,
                })
            })
            .collect();
        PixelCanvas { pixels, size }
    }

    /// Get all pixel values as a flat array (for testing)
    pub fn to_bytes(&self) -> Vec<u8> {
        self.pixels
            .iter()
            .map(|p| if p.unwrap().value { 1 } else { 0 })
            .collect()
    }
}
