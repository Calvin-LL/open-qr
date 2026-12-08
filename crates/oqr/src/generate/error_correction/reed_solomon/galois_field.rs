// Precomputed log and anti-log tables for faster computation
// For each possible value in the galois field 2^8, we pre-compute
// the logarithm and anti-logarithm (exponential) of this value
//
// Reference: https://en.wikiversity.org/wiki/Reed%E2%80%93Solomon_codes_for_coders#Introduction_to_mathematical_fields

const fn init_exp_table() -> [u8; 512] {
    let mut table = [0u8; 512];

    let mut x = 1u16;
    let mut i = 0usize;

    while i < 255 {
        table[i] = x as u8;
        table[i + 255] = x as u8;

        x = x.wrapping_shl(1);

        // The QR code specification says to use byte-wise modulo 100011101 arithmetic.
        // This means that when a number is 256 or larger, it should be XORed with 0x11D.
        if x & 0x100 != 0 {
            x ^= 0x11d;
        }

        i += 1;
    }

    table
}

const fn init_log_table() -> [u8; 256] {
    let mut table = [0u8; 256];

    let mut x = 1u16;
    let mut i = 0usize;

    while i < 255 {
        table[x as usize] = i as u8;

        x = x.wrapping_shl(1);
        if x & 0x100 != 0 {
            x ^= 0x11d;
        }

        i += 1;
    }

    table
}

static EXP_TABLE: [u8; 512] = init_exp_table();
static LOG_TABLE: [u8; 256] = init_log_table();

/// Returns log value of n inside Galois Field
#[inline]
pub(super) fn log(n: u8) -> u8 {
    if n == 0 {
        panic!("log(0) is undefined");
    }
    LOG_TABLE[n as usize]
}

/// Returns anti-log value of n inside Galois Field
#[inline]
pub fn exp(n: u8) -> u8 {
    EXP_TABLE[n as usize]
}

/// A 255-byte slice of `EXP_TABLE` starting at `factor_log` (<= 254).
/// Indexing by any non-zero coefficient log (`0..=254`) computes
/// `exp((factor_log + coeff_log) % 255)` with zero branches.
#[inline]
pub(super) fn exp_slice_from(factor_log: usize) -> &'static [u8] {
    &EXP_TABLE[factor_log..factor_log + 255]
}

/// Multiplies two numbers inside Galois Field
#[inline]
pub fn mul(x: u8, y: u8) -> u8 {
    if x == 0 || y == 0 {
        return 0;
    }

    EXP_TABLE[LOG_TABLE[x as usize] as usize + LOG_TABLE[y as usize] as usize]
}

#[cfg(test)]
mod tests {
    use super::{exp, log, mul};

    #[test]
    #[should_panic(expected = "log(0) is undefined")]
    fn should_throw_error_for_invalid_log_input() {
        log(0);
    }

    #[test]
    fn should_return_correct_values() {
        for i in 1..255 {
            assert_eq!(log(exp(i)), i as u8);
            assert_eq!(exp(log(i)), i);
        }

        assert_eq!(mul(0, 1), 0);
        assert_eq!(mul(1, 0), 0);
        assert_eq!(mul(0, 0), 0);

        for j in 1..255 {
            assert_eq!(mul(j, 255 - j), mul(255 - j, j));
        }
    }
}
