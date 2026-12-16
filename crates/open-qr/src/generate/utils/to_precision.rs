pub trait ToPrecision {
    fn to_precision(self, precision: u8) -> Self;
}
impl ToPrecision for f32 {
    /// (32.14).to_precision(3) -> 32.1
    fn to_precision(self, precision: u8) -> Self {
        // Treat 0 as "no rounding"
        if precision == 0 {
            return self;
        }

        // Preserve NaN/inf as-is
        if !self.is_finite() {
            return self;
        }

        // Zero is already at any precision
        if self == 0.0 {
            return 0.0;
        }

        // Integers up to 32767 have at most 5 significant digits, and for
        // precision 6 or 7 the scaling below is exact for them regardless of
        // which side of a power of ten the log10 approximation lands on (the
        // scaled product stays under 2^24), so rounding returns them unchanged
        if (precision == 6 || precision == 7) && self.fract() == 0.0 && self.abs() < 32_768.0 {
            return self;
        }

        let x = self;
        let abs_x = x.abs();

        // Determine base‑10 exponent of the absolute value
        let exponent = abs_x.log10().floor();

        // Scale so that the desired significant figure is in the units place,
        // perform rounding, then scale back.
        let scale = 10_f32.powf(precision as f32 - 1.0 - exponent);
        let rounded = (abs_x * scale).round() / scale;

        // Restore original sign
        rounded.copysign(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_to_precision() {
        assert_eq!(32.14.to_precision(0), 32.14);
        assert_eq!(32.14.to_precision(1), 30.0);
        assert_eq!(32.14.to_precision(2), 32.0);
        assert_eq!(32.14.to_precision(3), 32.1);
        assert_eq!(32.14.to_precision(4), 32.14);
        assert_eq!(32.14.to_precision(5), 32.14);

        assert_eq!(39.14.to_precision(1), 40.0);

        assert_eq!(-39.14.to_precision(1), -40.0);

        assert_eq!(7.326217.to_precision(6), 7.32622);
    }
}
