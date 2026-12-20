//! Response curves, applied to the Q15 value after the slack.

use crate::fixed::ONE;

/// The configured response curve.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Curve {
    /// Output equals input.
    Linear,
    /// Audio taper: `(x + 5x³) / 6`.
    Logarithmic,
}

impl Curve {
    #[inline]
    pub(crate) fn apply(self, x: u16) -> u16 {
        match self {
            Curve::Linear => x,
            Curve::Logarithmic => audio_taper(x),
        }
    }
}

/// 1/6 in Q15.
const ONE_SIXTH: u32 = 5461;
/// 5/6 in Q15, as what 1/6 leaves of 1.0, so that the top of the range is exact.
const FIVE_SIXTHS: u32 = ONE as u32 - ONE_SIXTH;

/// `(x + 5x³) / 6`, computed as `x · (1/6 + 5/6 · x²)`.
///
/// Never divide by 6: thumbv6m has no divide instruction, so the division links a 390-byte routine. Never multiply the sum by a rounded 1/6 either, which gives 32769 at the top.
#[inline]
fn audio_taper(x: u16) -> u16 {
    debug_assert!(x <= ONE);
    let x = x as u32;
    let square = (x * x) >> 15;
    let slope = ONE_SIXTH + ((FIVE_SIXTHS * square) >> 15);
    ((x * slope + (1 << 14)) >> 15) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(x: u16) -> f64 {
        let x = x as f64 / ONE as f64;
        (x + 5.0 * x * x * x) / 6.0 * ONE as f64
    }

    #[test]
    fn linear_passes_through() {
        for x in [0, 1, 8192, 16384, ONE] {
            assert_eq!(Curve::Linear.apply(x), x);
        }
    }

    #[test]
    fn logarithmic_is_within_3_lsb_everywhere() {
        for x in 0..=ONE {
            let error = (Curve::Logarithmic.apply(x) as f64 - exact(x)).abs();
            assert!(error < 3.0, "{x}: off by {error}");
        }
    }

    #[test]
    fn logarithmic_is_monotonic_and_maps_the_ends_exactly() {
        assert_eq!(Curve::Logarithmic.apply(0), 0);
        assert_eq!(Curve::Logarithmic.apply(ONE), ONE);
        let mut last = 0;
        for x in 0..=ONE {
            let y = Curve::Logarithmic.apply(x);
            assert!(y >= last);
            last = y;
        }
    }

    #[test]
    fn logarithmic_spreads_the_bottom() {
        assert!(Curve::Logarithmic.apply(ONE / 4) < ONE / 8);
        assert!(Curve::Logarithmic.apply(ONE / 2) < ONE / 4);
    }
}
