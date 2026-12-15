use crate::generate::canvas::PixelCanvas;

/// The modules of a symbol, dark or light, without any styling: what to
/// draw a code from when neither the SVG nor the PNG fits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BitMatrix {
    size: u8,
    /// One bit a module, row by row, the first module in the lowest bit.
    packed_bits: Vec<u8>,
}

impl BitMatrix {
    pub(crate) fn new(modules: &PixelCanvas) -> Self {
        let size = modules.size();
        let mut packed_bits = vec![0; (usize::from(size) * usize::from(size)).div_ceil(8)];
        for (index, (_, module)) in modules.iter().enumerate() {
            if module.as_ref().is_some_and(|module| module.value) {
                packed_bits[index / 8] |= 1 << (index % 8);
            }
        }
        Self { size, packed_bits }
    }

    /// Number of modules along one side.
    pub fn size(&self) -> u8 {
        self.size
    }

    /// Whether the module in column `x` of row `y` is dark. Modules outside
    /// the symbol are light.
    pub fn get(&self, x: u8, y: u8) -> bool {
        if x >= self.size || y >= self.size {
            return false;
        }
        let index = usize::from(y) * usize::from(self.size) + usize::from(x);
        self.packed_bits[index / 8] >> (index % 8) & 1 == 1
    }

    /// The rows from top to bottom, each from left to right, `true` for a
    /// dark module.
    pub fn rows(&self) -> impl Iterator<Item = impl Iterator<Item = bool> + '_> + '_ {
        (0..self.size).map(move |y| (0..self.size).map(move |x| self.get(x, y)))
    }

    /// Every module as one bit, row by row: module `i` is bit `i % 8`,
    /// counted from the lowest, of byte `i / 8`.
    pub fn packed_bits(&self) -> &[u8] {
        &self.packed_bits
    }
}
