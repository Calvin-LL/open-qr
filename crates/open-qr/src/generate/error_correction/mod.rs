mod counts;
mod reed_solomon;

use crate::{generate::version::Version, symbol::ErrorCorrectionLevel};

impl ErrorCorrectionLevel {
    /// Get the indicator value for the error correction level
    /// 2 bits for the error correction level
    pub(crate) fn indicator(&self) -> u8 {
        match self {
            ErrorCorrectionLevel::Low => 0b01,
            ErrorCorrectionLevel::Medium => 0b00,
            ErrorCorrectionLevel::Quartile => 0b11,
            ErrorCorrectionLevel::High => 0b10,
        }
    }
}

impl ErrorCorrectionLevel {
    pub(crate) fn get_error_correction_bytes(
        &self,
        blocks: &[&[u8]],
        version: &Version,
    ) -> Vec<Vec<u8>> {
        let ec_codewords_per_block =
            (self.ec_codewords_count(version) / self.ec_blocks_count(version) as u16) as u8;

        // every block shares the generator polynomial, so build the encoder
        // once
        let encoder = reed_solomon::Encoder::new(ec_codewords_per_block);

        blocks.iter().map(|block| encoder.encode(block)).collect()
    }
}
