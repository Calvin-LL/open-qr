//! Port of `zxing/common/reedsolomon/*`: Reed-Solomon error correction decoding
//! over GF(2^8).
//!
//! The structure follows the original (polynomial division, the extended
//! Euclidean algorithm for sigma and omega, Chien search, and the Forney
//! formula). The only change is that `Ref<GenericGFPoly>` becomes the
//! value-semantics [`GfPoly`], with the field object passed by reference.

use crate::scan::wxing::error::{ZXResult, illegal_argument, reed_solomon};

/// The field used by QR: x^8 + x^4 + x^3 + x^2 + 1, with generatorBase = 0.
pub const QR_CODE_FIELD_256: (i32, usize, i32) = (0x011D, 256, 0);

pub struct GenericGF {
    exp_table: Vec<i32>,
    log_table: Vec<i32>,
    size: usize,
    generator_base: i32,
}

impl GenericGF {
    pub fn new(primitive: i32, size: usize, b: i32) -> Self {
        let mut exp_table = vec![0i32; size];
        let mut log_table = vec![0i32; size];
        let mut x = 1i32;
        for i in 0..size {
            exp_table[i] = x;
            x <<= 1; // The generator is fixed at 2.
            if x >= size as i32 {
                x ^= primitive;
                x &= size as i32 - 1;
            }
        }
        for i in 0..size - 1 {
            log_table[exp_table[i] as usize] = i as i32;
        }
        Self {
            exp_table,
            log_table,
            size,
            generator_base: b,
        }
    }

    pub fn qr_code_field_256() -> Self {
        Self::new(
            QR_CODE_FIELD_256.0,
            QR_CODE_FIELD_256.1,
            QR_CODE_FIELD_256.2,
        )
    }

    #[inline]
    pub fn size(&self) -> usize {
        self.size
    }

    #[inline]
    pub fn generator_base(&self) -> i32 {
        self.generator_base
    }

    pub fn zero(&self) -> GfPoly {
        GfPoly {
            coefficients: vec![0],
        }
    }

    pub fn one(&self) -> GfPoly {
        GfPoly {
            coefficients: vec![1],
        }
    }

    pub fn build_monomial(&self, degree: i32, coefficient: i32) -> ZXResult<GfPoly> {
        if degree < 0 {
            return Err(illegal_argument("Degree must be non-negative"));
        }
        if coefficient == 0 {
            return Ok(self.zero());
        }
        let mut coefficients = vec![0i32; degree as usize + 1];
        coefficients[0] = coefficient;
        Ok(GfPoly::new(coefficients))
    }

    #[inline]
    pub fn add_or_subtract(a: i32, b: i32) -> i32 {
        a ^ b
    }

    #[inline]
    pub fn exp(&self, a: i32) -> i32 {
        self.exp_table[a as usize]
    }

    pub fn log(&self, a: i32) -> ZXResult<i32> {
        if a == 0 {
            return Err(illegal_argument("cannot give log(0)"));
        }
        Ok(self.log_table[a as usize])
    }

    pub fn inverse(&self, a: i32) -> ZXResult<i32> {
        if a == 0 {
            return Err(illegal_argument("Cannot calculate the inverse of 0"));
        }
        Ok(self.exp_table[self.size - self.log_table[a as usize] as usize - 1])
    }

    #[inline]
    pub fn multiply(&self, a: i32, b: i32) -> i32 {
        if a == 0 || b == 0 {
            return 0;
        }
        self.exp_table
            [((self.log_table[a as usize] + self.log_table[b as usize]) as usize) % (self.size - 1)]
    }
}

#[derive(Clone, Debug)]
pub struct GfPoly {
    coefficients: Vec<i32>,
}

impl GfPoly {
    /// Strips leading zeros on construction, matching the trimming done in the
    /// original constructor.
    pub fn new(coefficients: Vec<i32>) -> Self {
        debug_assert!(!coefficients.is_empty());
        if coefficients.len() > 1 && coefficients[0] == 0 {
            let first_non_zero = coefficients.iter().position(|&c| c != 0);
            match first_non_zero {
                None => Self {
                    coefficients: vec![0],
                },
                Some(i) => Self {
                    coefficients: coefficients[i..].to_vec(),
                },
            }
        } else {
            Self { coefficients }
        }
    }

    #[inline]
    pub fn coefficients(&self) -> &[i32] {
        &self.coefficients
    }

    #[inline]
    pub fn degree(&self) -> i32 {
        self.coefficients.len() as i32 - 1
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.coefficients[0] == 0
    }

    #[inline]
    pub fn coefficient(&self, degree: i32) -> i32 {
        self.coefficients[self.coefficients.len() - 1 - degree as usize]
    }

    pub fn evaluate_at(&self, field: &GenericGF, a: i32) -> i32 {
        if a == 0 {
            return self.coefficient(0);
        }
        if a == 1 {
            return self
                .coefficients
                .iter()
                .fold(0, |acc, &c| GenericGF::add_or_subtract(acc, c));
        }
        let mut result = self.coefficients[0];
        for &c in self.coefficients.iter().skip(1) {
            result = GenericGF::add_or_subtract(field.multiply(a, result), c);
        }
        result
    }

    pub fn add_or_subtract(&self, other: &GfPoly) -> GfPoly {
        if self.is_zero() {
            return other.clone();
        }
        if other.is_zero() {
            return self.clone();
        }
        let (smaller, larger) = if self.coefficients.len() > other.coefficients.len() {
            (&other.coefficients, &self.coefficients)
        } else {
            (&self.coefficients, &other.coefficients)
        };
        let length_diff = larger.len() - smaller.len();
        let mut sum_diff = larger.clone();
        for i in length_diff..larger.len() {
            sum_diff[i] = GenericGF::add_or_subtract(smaller[i - length_diff], larger[i]);
        }
        GfPoly::new(sum_diff)
    }

    pub fn multiply(&self, field: &GenericGF, other: &GfPoly) -> GfPoly {
        if self.is_zero() || other.is_zero() {
            return field.zero();
        }
        let a = &self.coefficients;
        let b = &other.coefficients;
        let mut product = vec![0i32; a.len() + b.len() - 1];
        for (i, &ac) in a.iter().enumerate() {
            for (j, &bc) in b.iter().enumerate() {
                product[i + j] = GenericGF::add_or_subtract(product[i + j], field.multiply(ac, bc));
            }
        }
        GfPoly::new(product)
    }

    pub fn multiply_scalar(&self, field: &GenericGF, scalar: i32) -> GfPoly {
        if scalar == 0 {
            return field.zero();
        }
        if scalar == 1 {
            return self.clone();
        }
        GfPoly::new(
            self.coefficients
                .iter()
                .map(|&c| field.multiply(c, scalar))
                .collect(),
        )
    }

    pub fn multiply_by_monomial(
        &self,
        field: &GenericGF,
        degree: i32,
        coefficient: i32,
    ) -> ZXResult<GfPoly> {
        if degree < 0 {
            return Err(illegal_argument("degree must not be less then 0"));
        }
        if coefficient == 0 {
            return Ok(field.zero());
        }
        let mut product = vec![0i32; self.coefficients.len() + degree as usize];
        for (i, &c) in self.coefficients.iter().enumerate() {
            product[i] = field.multiply(c, coefficient);
        }
        Ok(GfPoly::new(product))
    }
}

pub struct ReedSolomonDecoder {
    field: GenericGF,
}

impl ReedSolomonDecoder {
    pub fn new(field: GenericGF) -> Self {
        Self { field }
    }

    /// Corrects errors in place. `two_s` is the number of error correction
    /// codewords.
    pub fn decode(&self, received: &mut [i32], two_s: i32) -> ZXResult<()> {
        self.decode_count(received, two_s).map(|_| ())
    }

    /// Corrects errors in place and returns the number of corrected codewords.
    /// Rejects solutions exceeding the half-distance bound and verifies that
    /// all syndromes vanish after correction before modifying `received`.
    pub fn decode_count(&self, received: &mut [i32], two_s: i32) -> ZXResult<usize> {
        if two_s <= 0 {
            return Err(reed_solomon("Invalid EC length"));
        }
        let field = &self.field;
        let poly = GfPoly::new(received.to_vec());

        let mut syndrome_coefficients = vec![0i32; two_s as usize];
        let mut no_error = true;
        for i in 0..two_s {
            let eval = poly.evaluate_at(field, field.exp(i + field.generator_base()));
            let n = syndrome_coefficients.len();
            syndrome_coefficients[n - 1 - i as usize] = eval;
            if eval != 0 {
                no_error = false;
            }
        }
        if no_error {
            return Ok(0);
        }

        let syndrome = GfPoly::new(syndrome_coefficients);
        let monomial = field.build_monomial(two_s, 1)?;
        let (sigma, omega) = self.run_euclidean_algorithm(monomial, syndrome, two_s)?;
        let error_locations = self.find_error_locations(&sigma)?;
        if error_locations.len() * 2 > two_s as usize {
            return Err(reed_solomon("Exceeded error correction capacity"));
        }
        let error_magnitudes = self.find_error_magnitudes(&omega, &error_locations)?;

        let mut corrected = received.to_vec();
        for i in 0..error_locations.len() {
            let position = received.len() as i32 - 1 - field.log(error_locations[i])?;
            if position < 0 || position as usize >= corrected.len() {
                return Err(reed_solomon("Bad error location"));
            }
            corrected[position as usize] =
                GenericGF::add_or_subtract(corrected[position as usize], error_magnitudes[i]);
        }

        let check_poly = GfPoly::new(corrected.clone());
        for i in 0..two_s {
            if check_poly.evaluate_at(field, field.exp(i + field.generator_base())) != 0 {
                return Err(reed_solomon("Corrected block failed syndrome check"));
            }
        }
        received.copy_from_slice(&corrected);
        Ok(error_locations.len())
    }

    /// Corrects both known erasures (indices in `0..received.len()`) and
    /// unknown errors in place. Requires at least `min_margin` spare syndrome
    /// bytes (`2 * num_errors + erasures.len() + min_margin <= two_s`) and
    /// verifies that all syndromes vanish after correction so erasure decoding
    /// cannot hallucinate codewords on unrecoverable blocks.
    pub fn decode_with_erasures(
        &self,
        received: &mut [i32],
        two_s: i32,
        erasures: &[usize],
        min_margin: usize,
    ) -> ZXResult<()> {
        if erasures.is_empty() {
            return self.decode(received, two_s);
        }
        if two_s <= 0 {
            return Err(reed_solomon("Invalid EC length"));
        }
        let two_s_u = two_s as usize;
        let s = erasures.len();
        if s + min_margin > two_s_u {
            return Err(reed_solomon("Too many erasures for required margin"));
        }
        let field = &self.field;
        let n = received.len();
        let poly = GfPoly::new(received.to_vec());

        // Ascending syndrome polynomial S(z) = sum_{i=0}^{two_s-1} S_i z^i.
        let mut syn = vec![0i32; two_s_u];
        let mut no_error = true;
        for (i, slot) in syn.iter_mut().enumerate() {
            let eval = poly.evaluate_at(field, field.exp(i as i32 + field.generator_base()));
            *slot = eval;
            if eval != 0 {
                no_error = false;
            }
        }
        if no_error {
            return Ok(());
        }

        // Build erasure locator Lambda(z) = prod (1 + X_k z) in ascending order.
        let mut lambda = vec![1i32];
        let mut era_locs = Vec::with_capacity(s);
        for &pos in erasures {
            if pos >= n {
                return Err(reed_solomon("Erasure position out of bounds"));
            }
            let power = (n - 1 - pos) as i32;
            if power >= (field.size() - 1) as i32 {
                return Err(reed_solomon("Erasure power out of field range"));
            }
            let xk = field.exp(power);
            if era_locs.contains(&xk) {
                return Err(reed_solomon("Duplicate erasure position"));
            }
            era_locs.push(xk);
            lambda = poly_mul_asc(field, &lambda, &[1, xk]);
        }

        // Forney modified syndrome Xi(z) = S(z) * Lambda(z) mod z^{two_s}.
        let mut xi = poly_mul_asc(field, &syn, &lambda);
        xi.truncate(two_s_u);
        poly_trim_asc(&mut xi);

        // Extended Euclidean algorithm on (z^{two_s}, Xi(z)), stopping when
        // deg(r) < floor((two_s + s) / 2).
        let mut r_last = vec![0i32; two_s_u + 1];
        r_last[two_s_u] = 1;
        let mut r = xi;
        let mut t_last = vec![0i32];
        let mut t = vec![1i32];
        let r_limit = (two_s_u + s) / 2;

        while !(r.len() == 1 && r[0] == 0) && (r.len() - 1) >= r_limit {
            let r_prev = r_last;
            let t_prev = t_last;
            r_last = r;
            t_last = t;
            if r_last.len() == 1 && r_last[0] == 0 {
                return Err(reed_solomon("r_{i-1} was zero"));
            }
            r = r_prev;
            let d_last = r_last.len() - 1;
            let inv_lead = field.inverse(r_last[d_last])?;
            let mut q = vec![0i32; r.len()];
            while !(r.len() == 1 && r[0] == 0) && (r.len() - 1) >= d_last {
                let diff = (r.len() - 1) - d_last;
                let scale = field.multiply(*r.last().unwrap(), inv_lead);
                q[diff] = GenericGF::add_or_subtract(q[diff], scale);
                for (i, &rl) in r_last.iter().enumerate() {
                    r[i + diff] = GenericGF::add_or_subtract(r[i + diff], field.multiply(rl, scale));
                }
                poly_trim_asc(&mut r);
            }
            poly_trim_asc(&mut q);
            let qt = poly_mul_asc(field, &q, &t_last);
            let max_len = qt.len().max(t_prev.len());
            t = vec![0i32; max_len];
            for (i, &v) in qt.iter().enumerate() {
                t[i] = GenericGF::add_or_subtract(t[i], v);
            }
            for (i, &v) in t_prev.iter().enumerate() {
                t[i] = GenericGF::add_or_subtract(t[i], v);
            }
            poly_trim_asc(&mut t);
        }

        if t[0] == 0 {
            return Err(reed_solomon("sigmaTilde(0) was zero"));
        }
        let inv0 = field.inverse(t[0])?;
        for c in &mut t {
            *c = field.multiply(*c, inv0);
        }
        for c in &mut r {
            *c = field.multiply(*c, inv0);
        }

        let num_errors = t.len() - 1;
        if 2 * num_errors + s + min_margin > two_s_u {
            return Err(reed_solomon("Exceeded error+erasure margin"));
        }

        // Chien search for roots of error locator t(z) within codeword bounds.
        let mut all_locs = era_locs;
        let mut found_errors = 0usize;
        if num_errors > 0 {
            for pos in 0..n {
                let x = field.exp((n - 1 - pos) as i32);
                let x_inv = field.inverse(x)?;
                if poly_eval_asc(field, &t, x_inv) == 0 {
                    if all_locs.contains(&x) {
                        return Err(reed_solomon("Error locator root collided with erasure"));
                    }
                    all_locs.push(x);
                    found_errors += 1;
                }
            }
            if found_errors != num_errors {
                return Err(reed_solomon("Error locator roots outside codeword"));
            }
        }

        // Combined locator Psi(z) = Lambda(z) * t(z) and its formal derivative
        // Psi'(z) over GF(2^m) (even powers vanish, odd powers shift down by 1).
        let psi = poly_mul_asc(field, &lambda, &t);
        let mut psi_prime = vec![0i32; psi.len().saturating_sub(1).max(1)];
        for i in (1..psi.len()).step_by(2) {
            psi_prime[i - 1] = psi[i];
        }

        let mut corrected = received.to_vec();
        for &xk in &all_locs {
            let xk_inv = field.inverse(xk)?;
            let num = poly_eval_asc(field, &r, xk_inv);
            let den = poly_eval_asc(field, &psi_prime, xk_inv);
            if den == 0 {
                return Err(reed_solomon("Forney denominator was zero"));
            }
            let mut mag = field.multiply(num, field.inverse(den)?);
            if field.generator_base() == 0 {
                mag = field.multiply(mag, xk);
            }
            let position = n as i32 - 1 - field.log(xk)?;
            if position < 0 || position as usize >= n {
                return Err(reed_solomon("Bad error/erasure location"));
            }
            corrected[position as usize] =
                GenericGF::add_or_subtract(corrected[position as usize], mag);
        }

        // Verify all syndromes vanish on the corrected block.
        let check_poly = GfPoly::new(corrected.clone());
        for i in 0..two_s {
            if check_poly.evaluate_at(field, field.exp(i + field.generator_base())) != 0 {
                return Err(reed_solomon("Corrected block failed syndrome check"));
            }
        }
        received.copy_from_slice(&corrected);
        Ok(())
    }

    fn run_euclidean_algorithm(
        &self,
        a: GfPoly,
        b: GfPoly,
        r_limit: i32,
    ) -> ZXResult<(GfPoly, GfPoly)> {
        let field = &self.field;
        let (a, b) = if a.degree() < b.degree() {
            (b, a)
        } else {
            (a, b)
        };

        let mut r_last = a;
        let mut r = b;
        let mut t_last = field.zero();
        let mut t = field.one();

        while r.degree() >= r_limit / 2 {
            let r_last_last = r_last.clone();
            let t_last_last = t_last.clone();
            r_last = r.clone();
            t_last = t.clone();

            if r_last.is_zero() {
                return Err(reed_solomon("r_{i-1} was zero"));
            }
            r = r_last_last;
            let mut q = field.zero();
            let denominator_leading_term = r_last.coefficient(r_last.degree());
            let dlt_inverse = field.inverse(denominator_leading_term)?;
            while r.degree() >= r_last.degree() && !r.is_zero() {
                let degree_diff = r.degree() - r_last.degree();
                let scale = field.multiply(r.coefficient(r.degree()), dlt_inverse);
                q = q.add_or_subtract(&field.build_monomial(degree_diff, scale)?);
                r = r.add_or_subtract(&r_last.multiply_by_monomial(field, degree_diff, scale)?);
            }

            t = q.multiply(field, &t_last).add_or_subtract(&t_last_last);

            if r.degree() >= r_last.degree() {
                return Err(reed_solomon(
                    "Division algorithm failed to reduce polynomial?",
                ));
            }
        }

        let sigma_tilde_at_zero = t.coefficient(0);
        if sigma_tilde_at_zero == 0 {
            return Err(reed_solomon("sigmaTilde(0) was zero"));
        }
        let inverse = field.inverse(sigma_tilde_at_zero)?;
        Ok((
            t.multiply_scalar(field, inverse),
            r.multiply_scalar(field, inverse),
        ))
    }

    /// Chien search: find the roots of the error locator polynomial.
    fn find_error_locations(&self, error_locator: &GfPoly) -> ZXResult<Vec<i32>> {
        let field = &self.field;
        let num_errors = error_locator.degree();
        if num_errors == 1 {
            return Ok(vec![error_locator.coefficient(1)]);
        }
        let mut result = vec![0i32; num_errors as usize];
        let mut e = 0usize;
        let mut i = 1i32;
        while i < field.size() as i32 && e < num_errors as usize {
            if error_locator.evaluate_at(field, i) == 0 {
                result[e] = field.inverse(i)?;
                e += 1;
            }
            i += 1;
        }
        if e != num_errors as usize {
            return Err(reed_solomon(
                "Error locator degree does not match number of root",
            ));
        }
        Ok(result)
    }

    /// Forney formula: compute the error value at each error location.
    fn find_error_magnitudes(
        &self,
        error_evaluator: &GfPoly,
        error_locations: &[i32],
    ) -> ZXResult<Vec<i32>> {
        let field = &self.field;
        let s = error_locations.len();
        let mut result = vec![0i32; s];
        for i in 0..s {
            let xi_inverse = field.inverse(error_locations[i])?;
            let mut denominator = 1;
            for j in 0..s {
                if i != j {
                    let term = field.multiply(error_locations[j], xi_inverse);
                    // The original implements "term + 1" with bit operations;
                    // adding 1 over GF(2) flips the lowest bit.
                    let term_plus1 = if (term & 0x1) == 0 {
                        term | 1
                    } else {
                        term & !1
                    };
                    denominator = field.multiply(denominator, term_plus1);
                }
            }
            result[i] = field.multiply(
                error_evaluator.evaluate_at(field, xi_inverse),
                field.inverse(denominator)?,
            );
            if field.generator_base() != 0 {
                result[i] = field.multiply(result[i], xi_inverse);
            }
        }
        Ok(result)
    }
}

fn poly_trim_asc(p: &mut Vec<i32>) {
    while p.len() > 1 && *p.last().unwrap() == 0 {
        p.pop();
    }
}

fn poly_mul_asc(field: &GenericGF, a: &[i32], b: &[i32]) -> Vec<i32> {
    let mut out = vec![0i32; a.len() + b.len() - 1];
    for (i, &ac) in a.iter().enumerate() {
        if ac == 0 {
            continue;
        }
        for (j, &bc) in b.iter().enumerate() {
            out[i + j] = GenericGF::add_or_subtract(out[i + j], field.multiply(ac, bc));
        }
    }
    poly_trim_asc(&mut out);
    out
}

fn poly_eval_asc(field: &GenericGF, poly: &[i32], x: i32) -> i32 {
    let mut acc = 0i32;
    for &c in poly.iter().rev() {
        acc = GenericGF::add_or_subtract(field.multiply(acc, x), c);
    }
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_rs_block(field: &GenericGF, data: &[i32], ec_len: usize) -> Vec<i32> {
        let mut generator = vec![1i32];
        for i in 0..ec_len {
            // Multiply by (x + alpha^i) in descending order.
            let root = field.exp(i as i32 + field.generator_base());
            let mut next = vec![0i32; generator.len() + 1];
            for (k, &c) in generator.iter().enumerate() {
                next[k] ^= c;
                next[k + 1] ^= field.multiply(c, root);
            }
            generator = next;
        }
        let mut buf = vec![0i32; data.len() + ec_len];
        buf[..data.len()].copy_from_slice(data);
        for i in 0..data.len() {
            let coef = buf[i];
            if coef == 0 {
                continue;
            }
            for (j, &g) in generator.iter().enumerate() {
                buf[i + j] ^= field.multiply(coef, g);
            }
        }
        let mut out = Vec::with_capacity(data.len() + ec_len);
        out.extend_from_slice(data);
        out.extend_from_slice(&buf[data.len()..]);
        out
    }

    #[test]
    fn decode_with_erasures_recovers_beyond_half_distance() {
        let field = GenericGF::qr_code_field_256();
        let decoder = ReedSolomonDecoder::new(GenericGF::qr_code_field_256());
        let data: Vec<i32> = (0..11).map(|i| (i * 19 + 7) & 0xff).collect();
        let ec_len = 22;
        let codeword = encode_rs_block(&field, &data, ec_len);

        // 18 known erasures exceed standard RS (max 11 errors), but fit 18 + 4 <= 22.
        let mut corrupted = codeword.clone();
        let erasures: Vec<usize> = (0..18).map(|i| (i * 2) % codeword.len()).collect();
        for (k, &pos) in erasures.iter().enumerate() {
            corrupted[pos] ^= ((k * 37 + 13) & 0xff) as i32 | 1;
        }
        assert!(decoder.decode(&mut corrupted.clone(), ec_len as i32).is_err());
        decoder
            .decode_with_erasures(&mut corrupted, ec_len as i32, &erasures, 4)
            .unwrap();
        assert_eq!(corrupted, codeword);

        // 10 known erasures + 4 unknown errors: 2*4 + 10 + 4 == 22.
        let mut mixed = codeword.clone();
        let era_10: Vec<usize> = (0..10).collect();
        for &pos in &era_10 {
            mixed[pos] ^= 0x5a;
        }
        for pos in [15, 20, 25, 30] {
            mixed[pos] ^= 0xa5;
        }
        assert!(decoder.decode(&mut mixed.clone(), ec_len as i32).is_err());
        decoder
            .decode_with_erasures(&mut mixed, ec_len as i32, &era_10, 4)
            .unwrap();
        assert_eq!(mixed, codeword);

        // 10 erasures + 5 unknown errors violate min_margin=4 (2*5 + 10 + 4 = 24 > 22).
        let mut over = mixed.clone();
        for &pos in &era_10 {
            over[pos] ^= 0x33;
        }
        for pos in [15, 20, 25, 30, 32] {
            over[pos] ^= 0x77;
        }
        assert!(
            decoder
                .decode_with_erasures(&mut over, ec_len as i32, &era_10, 4)
                .is_err()
        );
    }
}
