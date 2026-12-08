use super::galois_field::{exp, mul as gf_mul};

/// Multiplies two polynomials inside Galois Field
///
/// # Arguments
/// * `p1` - First polynomial (coefficients)
/// * `p2` - Second polynomial (coefficients)
///
/// # Returns
/// Product of p1 and p2
pub fn mul(p1: &[u8], p2: &[u8]) -> Vec<u8> {
    let mut coeff = vec![0u8; p1.len() + p2.len() - 1];

    for i in 0..p1.len() {
        for j in 0..p2.len() {
            coeff[i + j] ^= gf_mul(p1[i], p2[j]);
        }
    }

    coeff
}

/// Calculate the remainder of polynomial division
///
/// # Arguments
/// * `divident` - Polynomial dividend (coefficients)
/// * `divisor` - Polynomial divisor (coefficients)
///
/// # Returns
/// Remainder of the division
#[cfg(test)]
pub fn mod_poly(divident: &[u8], divisor: &[u8]) -> Vec<u8> {
    let mut result = divident.to_vec();

    while result.len() >= divisor.len() {
        let coeff = result[0];

        if coeff == 0 {
            // Remove leading zeros
            let mut offset = 0;
            while offset < result.len() && result[offset] == 0 {
                offset += 1;
            }
            if offset >= result.len() {
                break;
            }
            result = result[offset..].to_vec();
            continue;
        }

        for i in 0..divisor.len() {
            if i < result.len() {
                result[i] ^= gf_mul(divisor[i], coeff);
            }
        }

        // Remove leading zeros
        let mut offset = 0;
        while offset < result.len() && result[offset] == 0 {
            offset += 1;
        }
        result = result[offset..].to_vec();
    }

    result
}

/// Generate an irreducible generator polynomial of specified degree
/// (used by Reed-Solomon encoder)
///
/// # Arguments
/// * `degree` - Degree of the generator polynomial
///
/// # Returns
/// Buffer containing polynomial coefficients
pub fn generate_ec_polynomial(degree: u8) -> Vec<u8> {
    let mut poly = vec![1u8];

    for i in 0..degree {
        let factor = vec![1, exp(i)];
        poly = mul(&poly, &factor);
    }

    poly
}

#[cfg(test)]
mod tests {
    use super::{generate_ec_polynomial, mod_poly, mul};

    #[test]
    fn should_generate_generator_polynomial_correctly() {
        let result = generate_ec_polynomial(0);
        assert_eq!(result, vec![1]);

        for e in 2..=68 {
            assert_eq!(generate_ec_polynomial(e).len(), (e + 1) as usize);
        }
    }

    #[test]
    fn should_multiply_polynomials_correctly() {
        let p1 = vec![0, 1, 2, 3, 4];
        let p2 = vec![5, 6];

        let result = mul(&p1, &p2);
        assert_eq!(result.len(), 6);
    }

    #[test]
    fn should_mod_polynomials_correctly() {
        let p1 = vec![0, 1, 2, 3, 4];

        let result = mod_poly(&p1, &generate_ec_polynomial(2));
        assert_eq!(result.len(), 2);
    }
}
