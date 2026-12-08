use crate::generate::utils::count_bits::{count_bits, count_bits_u16};
use crate::generate::version::Version;

const G18: u16 =
    (1 << 12) | (1 << 11) | (1 << 10) | (1 << 9) | (1 << 8) | (1 << 5) | (1 << 2) | (1 << 0);
const G18_BCH: u8 = count_bits_u16(G18);

impl Version {
    /// Returns version information with relative error correction bits
    ///
    /// The version information is included in QR Code symbols of version 7 or larger.
    /// It consists of an 18-bit sequence containing 6 data bits,
    /// with 12 error correction bits calculated using the (18, 6) Golay code.
    ///
    /// # Panics
    /// Panics if the version is less than 7.
    pub fn encoded_bits(&self) -> u32 {
        let version = *self as u8;
        assert!(
            version >= 7,
            "Invalid QR Code version: version must be >= 7"
        );

        let mut d = (version as u32) << 12;

        while count_bits(d) >= G18_BCH {
            let shift = count_bits(d) - G18_BCH;
            d ^= (G18 as u32) << shift;
        }

        ((version as u32) << 12) | d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_VERSION_BITS: &[u32] = &[
        0x07c94, 0x085bc, 0x09a99, 0x0a4d3, 0x0bbf6, 0x0c762, 0x0d847, 0x0e60d, 0x0f928, 0x10b78,
        0x1145d, 0x12a17, 0x13532, 0x149a6, 0x15683, 0x168c9, 0x177ec, 0x18ec4, 0x191e1, 0x1afab,
        0x1b08e, 0x1cc1a, 0x1d33f, 0x1ed75, 0x1f250, 0x209d5, 0x216f0, 0x228ba, 0x2379f, 0x24b0b,
        0x2542e, 0x26a64, 0x27541, 0x28c69,
    ];

    #[test]
    #[should_panic(expected = "Invalid QR Code version")]
    fn test_encoded_bits_panics_for_version_less_than_7() {
        // Test versions 0-6 should panic
        for v in 1..=6 {
            if let Ok(version) = Version::try_from(v) {
                version.encoded_bits();
            }
        }
    }

    #[test]
    fn test_encoded_bits() {
        // Test versions 7-40 should return correct bits
        for v in 7..=40 {
            let version = Version::try_from(v).unwrap();
            let result = version.encoded_bits();
            let expected = EXPECTED_VERSION_BITS[(v - 7) as usize];
            assert_eq!(
                result, expected,
                "Should return correct bits for version {}",
                v
            );
        }
    }
}
