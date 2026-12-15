mod counts;
mod reed_solomon;

use strum_macros::EnumIter;
use strum_macros::VariantArray;

use crate::generate::version::Version;

use serde::{Deserialize, Serialize};
#[cfg(feature = "wasm")]
use tsify::Tsify;

#[derive(
    Debug,
    Copy,
    Clone,
    EnumIter,
    VariantArray,
    PartialOrd,
    Ord,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
)]
#[cfg_attr(feature = "wasm", derive(Tsify))]
#[cfg_attr(feature = "wasm", tsify(into_wasm_abi, from_wasm_abi))]
pub enum ErrorCorrectionLevel {
    /// Low
    /// 7% of the codewords can be restored
    #[serde(rename = "low")]
    L,
    /// Medium
    /// 15% of the codewords can be restored
    #[serde(rename = "medium")]
    M,
    /// Quartile
    /// 25% of the codewords can be restored
    #[serde(rename = "quartile")]
    Q,
    /// High
    /// 30% of the codewords can be restored
    #[serde(rename = "high")]
    H,
}

impl ErrorCorrectionLevel {
    /// Get the indicator value for the error correction level
    /// 2 bits for the error correction level
    pub(crate) fn indicator(&self) -> u8 {
        match self {
            ErrorCorrectionLevel::L => 0b01,
            ErrorCorrectionLevel::M => 0b00,
            ErrorCorrectionLevel::Q => 0b11,
            ErrorCorrectionLevel::H => 0b10,
        }
    }
}

impl ErrorCorrectionLevel {
    pub(crate) fn get_error_correction_bytes(&self, blocks: &[&[u8]], version: &Version) -> Vec<Vec<u8>> {
        let ec_codewords_per_block =
            (self.ec_codewords_count(version) / self.ec_blocks_count(version) as u16) as u8;

        // every block shares the generator polynomial, so build the encoder
        // once
        let encoder = reed_solomon::Encoder::new(ec_codewords_per_block);

        blocks.iter().map(|block| encoder.encode(block)).collect()
    }
}
