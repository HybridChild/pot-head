//! Q15 fixed point: the normalized value inside the pipeline.
//!
//! A `u16` where `ONE` (`0x8000`) is 1.0. 1.0 is exact and a power of two, so a product of two normalized values fits a `u32` and denormalizing is a multiply and a shift.

/// 1.0 in Q15.
pub(crate) const ONE: u16 = 0x8000;

/// Convert a fraction in 0.0..=1.0 to Q15, rounding to nearest. Callers validate the range first.
pub(crate) const fn from_fraction(x: f32) -> u16 {
    debug_assert!(x >= 0.0 && x <= 1.0);
    (x * ONE as f32 + 0.5) as u16
}

/// Whether `x` is a fraction in 0.0..=1.0. False for NaN.
pub(crate) const fn is_fraction(x: f32) -> bool {
    x >= 0.0 && x <= 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_the_ends_exactly() {
        assert_eq!(from_fraction(0.0), 0);
        assert_eq!(from_fraction(1.0), ONE);
        assert_eq!(from_fraction(0.5), ONE / 2);
    }

    #[test]
    fn rounds_to_nearest() {
        // 0.3 · 32768 = 9830.4
        assert_eq!(from_fraction(0.3), 9830);
        // 0.01 · 32768 = 327.68
        assert_eq!(from_fraction(0.01), 328);
    }

    #[test]
    fn rejects_nan_and_out_of_range() {
        assert!(!is_fraction(f32::NAN));
        assert!(!is_fraction(-0.01));
        assert!(!is_fraction(1.01));
        assert!(is_fraction(0.0));
        assert!(is_fraction(1.0));
    }
}
