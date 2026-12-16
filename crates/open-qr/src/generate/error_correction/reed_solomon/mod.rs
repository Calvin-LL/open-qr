mod galois_field;
mod polynomial;

use std::sync::LazyLock;

const ZERO_COEFFICIENT: u8 = 255;
/// Largest Reed-Solomon generator degree used by any QR code (Version 7..40).
const MAX_CACHED_DEGREE: usize = 68;

/// Precomputed generator polynomial log tables for degrees 1..=68 so encoding
/// never recomputes or reallocates the generator polynomial per QR code.
static CACHED_GEN_POLY_LOGS: LazyLock<[(Vec<u8>, bool); MAX_CACHED_DEGREE + 1]> =
    LazyLock::new(|| {
        std::array::from_fn(|degree| {
            if degree == 0 {
                (Vec::new(), false)
            } else {
                let gen_poly = polynomial::generate_ec_polynomial(degree as u8);
                let mut has_zero = false;
                let logs = gen_poly[1..]
                    .iter()
                    .map(|&coefficient| {
                        if coefficient == 0 {
                            has_zero = true;
                            ZERO_COEFFICIENT
                        } else {
                            galois_field::log(coefficient)
                        }
                    })
                    .collect();
                (logs, has_zero)
            }
        })
    });

/// A Reed-Solomon encoder for one generator polynomial degree, reusable
/// across the blocks of a symbol.
pub struct Encoder {
    /// log of each non-leading generator coefficient, or `ZERO_COEFFICIENT`
    /// where the coefficient is zero
    gen_poly_logs: &'static [u8],
    has_zero: bool,
}

impl Encoder {
    pub fn new(degree: u8) -> Self {
        assert!(degree >= 1, "Degree must be at least 1");
        assert!(
            degree as usize <= MAX_CACHED_DEGREE,
            "Degree exceeds maximum cached QR degree"
        );
        let (logs, has_zero) = &CACHED_GEN_POLY_LOGS[degree as usize];
        Self {
            gen_poly_logs: logs,
            has_zero: *has_zero,
        }
    }

    /// The error correction codewords for one data block: the remainder of
    /// the data polynomial times x^degree divided by the generator, computed
    /// in a fixed remainder buffer with fused shift-and-XOR per input byte.
    pub fn encode(&self, data: &[u8]) -> Vec<u8> {
        let degree = self.gen_poly_logs.len();
        let mut remainder = vec![0u8; degree];
        let last = degree - 1;

        if !self.has_zero {
            for &byte in data {
                let factor = byte ^ remainder[0];
                if factor == 0 {
                    remainder.copy_within(1.., 0);
                    remainder[last] = 0;
                    continue;
                }
                let exp_slice = galois_field::exp_slice_from(galois_field::log(factor) as usize);
                for i in 0..last {
                    remainder[i] = remainder[i + 1] ^ exp_slice[self.gen_poly_logs[i] as usize];
                }
                remainder[last] = exp_slice[self.gen_poly_logs[last] as usize];
            }
        } else {
            for &byte in data {
                let factor = byte ^ remainder[0];
                if factor == 0 {
                    remainder.copy_within(1.., 0);
                    remainder[last] = 0;
                    continue;
                }
                let exp_slice = galois_field::exp_slice_from(galois_field::log(factor) as usize);
                for i in 0..last {
                    let coeff_log = self.gen_poly_logs[i];
                    remainder[i] = if coeff_log == ZERO_COEFFICIENT {
                        remainder[i + 1]
                    } else {
                        remainder[i + 1] ^ exp_slice[coeff_log as usize]
                    };
                }
                let last_log = self.gen_poly_logs[last];
                remainder[last] = if last_log == ZERO_COEFFICIENT {
                    0
                } else {
                    exp_slice[last_log as usize]
                };
            }
        }

        remainder
    }
}

/// Encodes data using Reed-Solomon error correction
///
/// # Arguments
/// * `degree` - Degree of the generator polynomial (must be at least 1)
/// * `data` - Input data buffer
///
/// # Returns
/// Error correction codewords
#[cfg(test)]
fn encode(degree: u8, data: &[u8]) -> Vec<u8> {
    Encoder::new(degree).encode(data)
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn reed_solomon_should_return_number_of_codewords_equal_to_gen_poly_degree() {
        let result = encode(2, &[48, 49, 50, 51, 52]);
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn reed_solomon_should_return_correct_buffer() {
        let result = encode(1, &[0]);
        assert_eq!(result, vec![0]);
    }

    #[test]
    fn reed_solomon_should_encode_data_correctly() {
        let result = encode(2, &[48, 49, 50, 51, 52]);
        assert_eq!(result, vec![135, 179]);
    }
}
