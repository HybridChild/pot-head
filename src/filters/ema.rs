/// Exponential moving average state, in Q30 so that a small `alpha` still converges.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EmaFilter {
    /// The average in Q30: the Q15 value shifted left by 15.
    average: u32,
    initialized: bool,
}

impl EmaFilter {
    /// A filter that has seen nothing yet; its first input passes through.
    pub const fn new() -> Self {
        Self {
            average: 0,
            initialized: false,
        }
    }

    /// `average += alpha · (input − average)`, with `alpha` in Q15. The first call returns its input.
    ///
    /// Each step rounds the difference to Q15 before scaling it, so the average settles within half an LSB of a constant input whatever `alpha` is. The step rounds ties down and the output rounds them up, so the average stops where the output equals the input.
    #[inline]
    pub fn apply(&mut self, input: u16, alpha: u16) -> u16 {
        debug_assert!(alpha > 0 && alpha <= crate::fixed::ONE);

        let target = (input as u32) << 15;
        if !self.initialized {
            self.average = target;
            self.initialized = true;
            return input;
        }

        // Both sides are at most 2^30, so the difference and the step fit an i32.
        let difference = target as i32 - self.average as i32;
        let step = ((difference + (1 << 14) - 1) >> 15) * alpha as i32;
        self.average = (self.average as i32 + step) as u32;
        ((self.average + (1 << 14)) >> 15) as u16
    }

    /// Seed the filter with `value`, so the next call starts from it.
    #[cfg(feature = "grab-mode")]
    pub fn reset(&mut self, value: u16) {
        self.average = (value as u32) << 15;
        self.initialized = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed::{ONE, from_fraction};

    const ALPHA_0_5: u16 = ONE / 2;

    #[test]
    fn first_call_returns_input() {
        let mut filter = EmaFilter::new();
        assert_eq!(filter.apply(12345, from_fraction(0.3)), 12345);
    }

    #[test]
    fn step_response_halves_the_gap() {
        let mut filter = EmaFilter::new();
        filter.apply(0, ALPHA_0_5);

        assert_eq!(filter.apply(ONE, ALPHA_0_5), ONE / 2);
        assert_eq!(filter.apply(ONE, ALPHA_0_5), ONE / 4 * 3);
    }

    #[test]
    fn lower_alpha_smooths_more() {
        let mut slow = EmaFilter::new();
        let mut fast = EmaFilter::new();
        slow.apply(0, from_fraction(0.1));
        fast.apply(0, from_fraction(0.9));

        assert!(fast.apply(ONE, from_fraction(0.9)) > slow.apply(ONE, from_fraction(0.1)));
    }

    #[test]
    fn alpha_one_does_not_filter() {
        let mut filter = EmaFilter::new();
        filter.apply(0, ONE);
        assert_eq!(filter.apply(1000, ONE), 1000);
        assert_eq!(filter.apply(30000, ONE), 30000);
    }

    #[test]
    fn small_alpha_converges_exactly() {
        for alpha in [1, 3, 33, from_fraction(0.01), from_fraction(0.3)] {
            for (from, to) in [(0, ONE), (ONE, 0), (100, 101), (101, 100), (20000, 12345)] {
                let mut filter = EmaFilter::new();
                filter.apply(from, alpha);
                let mut output = from;
                for _ in 0..2_000_000 {
                    output = filter.apply(to, alpha);
                    if output == to {
                        break;
                    }
                }
                assert_eq!(output, to, "alpha {alpha}, {from} → {to}");
            }
        }
    }

    #[cfg(feature = "grab-mode")]
    #[test]
    fn reset_seeds_the_average() {
        let mut filter = EmaFilter::new();
        filter.apply(0, ALPHA_0_5);
        filter.reset(ONE);
        assert_eq!(filter.apply(0, ALPHA_0_5), ONE / 2);
    }
}
