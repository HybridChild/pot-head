//! Response curves, applied to the Q15 position after the slack.
//!
//! The logarithmic curve maps a fraction to a fraction. The exponential one gives a factor to multiply the bottom of the output range by, and so takes the place of the linear conversion to `TOut`.

use crate::fixed::ONE;

/// The configured response curve.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Curve {
    /// The output rises in proportion to the position.
    Linear,
    /// Audio taper: `(x + 5x³) / 6`.
    Logarithmic,
    /// The output rises by the same factor over every equal part of the travel.
    Exponential(Octaves),
}

/// 1/6 in Q15.
const ONE_SIXTH: u32 = 5461;
/// 5/6 in Q15, as what 1/6 leaves of 1.0, so that the top of the range is exact.
const FIVE_SIXTHS: u32 = ONE as u32 - ONE_SIXTH;

/// `(x + 5x³) / 6`, computed as `x · (1/6 + 5/6 · x²)`.
///
/// Never divide by 6: thumbv6m has no divide instruction, so the division links a 390-byte routine. Never multiply the sum by a rounded 1/6 either, which gives 32769 at the top.
#[inline]
pub(crate) fn audio_taper(x: u16) -> u16 {
    debug_assert!(x <= ONE);
    let x = x as u32;
    let square = (x * x) >> 15;
    let slope = ONE_SIXTH + ((FIVE_SIXTHS * square) >> 15);
    ((x * slope + (1 << 14)) >> 15) as u16
}

/// How many times an output range doubles from its bottom to its top, `log2(max / min)`, in Q12.
///
/// Up to 32 octaves, so that every range of every integer type fits, and the product with a position below 1.0 fits a `u32`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Octaves(u32);

impl Octaves {
    const FRACTION_BITS: u32 = 12;

    /// Panics unless `min` is above 0 and `max` is at most 2^32 times `min`. The caller has checked that `min < max`.
    pub(crate) const fn between(min: f32, max: f32) -> Self {
        assert!(min > 0.0, "an exponential curve needs a min above 0");
        let mut ratio = max / min;
        assert!(
            ratio <= 4_294_967_296.0,
            "an exponential curve needs a max at most 2^32 times min"
        );

        let mut log2 = 0;
        while ratio >= 2.0 {
            ratio /= 2.0;
            log2 += 1;
        }
        // Squaring the ratio doubles its logarithm, which brings the next bit in front of the binary point. One bit more than the result holds is for rounding.
        let mut bit = 0;
        while bit <= Self::FRACTION_BITS {
            ratio *= ratio;
            log2 <<= 1;
            if ratio >= 2.0 {
                ratio /= 2.0;
                log2 += 1;
            }
            bit += 1;
        }
        Self((log2 + 1) >> 1)
    }

    /// The output at `position` divided by the one at the bottom of the range: `2^(position · octaves)`.
    ///
    /// `position` must be below 1.0.
    #[inline]
    pub(crate) fn factor(self, position: u16) -> Factor {
        debug_assert!(position < ONE);
        const POINT: u32 = 15 + Octaves::FRACTION_BITS;
        let log2 = position as u32 * self.0;
        Factor {
            exponent: log2 >> POINT,
            fraction: exp2_fraction((log2 >> (POINT - 16)) & 0xffff),
        }
    }
}

/// A factor of 1.0 or more, `(1 + fraction) · 2^exponent`, with the fraction in Q16.
#[derive(Clone, Copy, Debug)]
pub struct Factor {
    pub(crate) exponent: u32,
    pub(crate) fraction: u32,
}

/// The coefficients of `x²` and `x³` in Q16, fitted for the smallest relative error.
const EXP2_SQUARE: u32 = 14833;
const EXP2_CUBE: u32 = 5125;
/// The coefficient of `x`, as what the other two leave of 1.0, so that one octave runs into the next without a step.
const EXP2_LINEAR: u32 = (1 << 16) - EXP2_SQUARE - EXP2_CUBE;

/// `2^x − 1` for an `x` below 1.0, both in Q16, as a cubic. The `2^x` it gives is off by at most 0.011%.
///
/// Every product rounds down, so the result never falls and stays below 1.0.
#[inline]
fn exp2_fraction(x: u32) -> u32 {
    debug_assert!(x < 1 << 16);
    let slope = EXP2_SQUARE + ((EXP2_CUBE * x) >> 16);
    let slope = EXP2_LINEAR + ((slope * x) >> 16);
    (slope * x) >> 16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(x: u16) -> f64 {
        let x = x as f64 / ONE as f64;
        (x + 5.0 * x * x * x) / 6.0 * ONE as f64
    }

    #[test]
    fn logarithmic_is_within_3_lsb_everywhere() {
        for x in 0..=ONE {
            let error = (audio_taper(x) as f64 - exact(x)).abs();
            assert!(error < 3.0, "{x}: off by {error}");
        }
    }

    #[test]
    fn logarithmic_is_monotonic_and_maps_the_ends_exactly() {
        assert_eq!(audio_taper(0), 0);
        assert_eq!(audio_taper(ONE), ONE);
        let mut last = 0;
        for x in 0..=ONE {
            let y = audio_taper(x);
            assert!(y >= last);
            last = y;
        }
    }

    #[test]
    fn logarithmic_spreads_the_bottom() {
        assert!(audio_taper(ONE / 4) < ONE / 8);
        assert!(audio_taper(ONE / 2) < ONE / 4);
    }

    #[test]
    fn exp2_is_within_0_011_percent_everywhere() {
        for x in 0..1 << 16 {
            let actual = 1.0 + exp2_fraction(x) as f64 / 65536.0;
            let error = actual / (x as f64 / 65536.0).exp2() - 1.0;
            assert!(error.abs() < 0.00011, "{x}: off by {error}");
        }
    }

    #[test]
    fn exp2_never_falls_and_stays_within_its_octave() {
        assert_eq!(exp2_fraction(0), 0);
        let mut last = 0;
        for x in 0..1 << 16 {
            let y = exp2_fraction(x);
            assert!(y >= last && y < 1 << 16, "{x}: {y} after {last}");
            last = y;
        }
    }

    #[test]
    fn octaves_round_to_nearest() {
        for (min, max) in [
            (1.0, 2.0),
            (1.0, 4_294_967_296.0),
            (20.0, 20_000.0),
            (0.001, 10.0),
            (440.0, 441.0),
            (1.0, 1.999_999_9),
            (1e-40, 1e-39),
            (1e38, 3e38),
        ] {
            let exact = (max as f64 / min as f64).log2() * 4096.0;
            let error = Octaves::between(min, max).0 as f64 - exact;
            assert!(error.abs() < 0.51, "{min}..={max}: off by {error}");
        }
    }

    #[test]
    fn a_factor_is_a_mantissa_and_an_exponent() {
        let octaves = Octaves::between(1.0, 8.0);
        let factor = octaves.factor(0);
        assert_eq!((factor.exponent, factor.fraction), (0, 0));
        let factor = octaves.factor(ONE / 2);
        assert_eq!(factor.exponent, 1);
        // 2^1.5 is 1.41421 · 2
        assert!(factor.fraction.abs_diff(27146) <= 10, "{}", factor.fraction);

        let widest = Octaves::between(1.0, 4_294_967_296.0);
        assert_eq!(widest.factor(ONE - 1).exponent, 31);
    }
}
