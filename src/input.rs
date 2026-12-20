//! The reading range: where a reading enters the pipeline, with the slack, which is a fraction of the knob's travel across it.
//!
//! An `Input` is built by a `const fn` that validates it and precomputes what normalizing needs.

use crate::fixed::from_fraction;
use crate::slack;

/// The reading range of a pot, such as `Input::new(0, 4095)` for a 12-bit ADC.
///
/// `min` is the reading at the bottom of the knob's travel and `max` the one at the top. A `min` above `max` reverses the pot, as in `Input::new(4095, 0)` for one whose readings fall as the knob turns up. A reading outside the range is clamped to it.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    min: i32,
    max: i32,
    /// The multiplier `round(2^31 / span)`.
    mul: u32,
    /// Half the slack in Q15; 0 when the stage is off.
    half_slack: u16,
}

impl Input {
    /// A reading range. Panics if `min` and `max` are equal or more than 65535 apart.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<f32> = Config::new(Input::new(0, 65536), Output::f32(0.0, 1.0));
    /// ```
    pub const fn new(min: i32, max: i32) -> Self {
        assert!(min != max, "min must not equal max");
        let span = max.abs_diff(min);
        // A wider span would overflow the u32 product in `normalize`.
        assert!(span <= u16::MAX as u32, "max - min must fit 16 bits");
        Self {
            min,
            max,
            mul: ((1 << 31) + span / 2) / span,
            half_slack: 0,
        }
    }

    /// Let the knob turn back by `slack` before the output follows, which holds the output still against noise up to `slack` wide, peak to peak. While the knob turns one way, the output trails it by half of `slack`, and it reaches both ends of the range when the knob does. `slack` is a fraction of the knob's travel across this range and applies before the curve. 0.0 passes every change through, as without this call.
    ///
    /// Panics unless `slack` is in 0.0..=1.0.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::Input;
    ///
    /// static BAD: Input = Input::new(0, 4095).slack(1.5);
    /// ```
    pub const fn slack(mut self, slack: f32) -> Self {
        assert!(slack >= 0.0 && slack <= 1.0, "slack must be in 0.0..=1.0");
        self.half_slack = from_fraction(slack / 2.0);
        self
    }

    /// Maps a reading into Q15.
    #[inline]
    pub(crate) fn normalize(&self, reading: i32) -> u16 {
        let (low, high) = if self.min < self.max {
            (self.min, self.max)
        } else {
            (self.max, self.min)
        };
        // How far the reading is from `min`, which on a reversed range counts down.
        let offset = reading.max(low).min(high).abs_diff(self.min);
        // `mul` is off by at most 1/2, so the product is at most 2^31 + span / 2 and the result is within span / 2^17 of a step of the exact one before rounding. For a 16-bit span that is under half a step, so `max` gives exactly 1.0.
        ((offset * self.mul + (1 << 15)) >> 16) as u16
    }

    /// Where `normalized`, a reading in Q15, takes the knob's position from `position`, as [`slack::follow`] describes.
    #[inline]
    pub(crate) fn follow(&self, normalized: u16, position: u16) -> u16 {
        slack::follow(self.half_slack, normalized, position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixed::ONE;

    #[test]
    fn every_u8_span_maps_its_ends_exactly_and_is_monotonic() {
        for min in 0..=254 {
            for max in (min + 1)..=255 {
                let input = Input::new(min, max);
                assert_eq!(input.normalize(min), 0);
                assert_eq!(input.normalize(max), ONE, "{min}..={max}");
                let mut last = 0;
                for x in min..=max {
                    let n = input.normalize(x);
                    assert!(n >= last);
                    last = n;
                }
            }
        }
    }

    #[test]
    fn every_u16_span_maps_its_ends_exactly() {
        for max in 1..=65535 {
            let input = Input::new(0, max);
            assert_eq!(input.normalize(0), 0);
            assert_eq!(input.normalize(max), ONE, "0..={max}");
        }
    }

    #[test]
    fn readings_round_to_the_nearest_step() {
        for max in [
            1, 2, 3, 255, 1000, 1023, 4095, 4096, 32767, 32768, 65534, 65535,
        ] {
            let input = Input::new(0, max);
            // Half a step, plus the error of the rounded multiplier.
            let bound = 0.5 + max as f64 / (1u32 << 17) as f64;
            for x in 0..=max {
                let exact = x as f64 * ONE as f64 / max as f64;
                let n = input.normalize(x) as f64;
                assert!((n - exact).abs() <= bound, "{x} of {max}: {n} vs {exact}");
            }
        }
        // The reading at 70% lands on the level nearest 0.7.
        let input = Input::new(0, 1000);
        assert_eq!(input.normalize(700), from_fraction(0.7));
    }

    #[test]
    fn signed_ranges() {
        let input = Input::new(-32768, 32767);
        assert_eq!(input.normalize(-32768), 0);
        assert_eq!(input.normalize(32767), ONE);

        let input = Input::new(-100, 100);
        assert_eq!(input.normalize(0), ONE / 2);
    }

    #[test]
    fn ranges_at_the_ends_of_i32() {
        for (min, max) in [(i32::MIN, i32::MIN + 65535), (i32::MAX - 65535, i32::MAX)] {
            let input = Input::new(min, max);
            assert_eq!(input.normalize(min), 0);
            assert_eq!(input.normalize(max), ONE);
            assert_eq!(input.normalize(i32::MIN), 0);
            assert_eq!(input.normalize(i32::MAX), ONE);
        }
    }

    #[test]
    fn clamps_readings_outside_the_range() {
        let input = Input::new(100, 200);
        assert_eq!(input.normalize(50), 0);
        assert_eq!(input.normalize(300), ONE);
    }

    #[test]
    fn a_reversed_input_mirrors_the_rising_one() {
        for (min, max) in [
            (0, 1),
            (0, 4095),
            (0, 65535),
            (-100, 155),
            (i32::MAX - 9, i32::MAX),
        ] {
            let rising = Input::new(min, max);
            let reversed = Input::new(max, min);
            for offset in 0..=(max - min) {
                assert_eq!(
                    reversed.normalize(max - offset),
                    rising.normalize(min + offset),
                    "{offset} from the start of {max}..={min}"
                );
            }
            assert_eq!(reversed.normalize(i32::MAX), 0);
            assert_eq!(reversed.normalize(i32::MIN), ONE);
        }
    }
}
