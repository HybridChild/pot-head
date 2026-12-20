//! The reading and output ranges: the only places a reading and `TOut` meet the pipeline.
//!
//! Each range is built by a `const fn` that validates it and precomputes what the conversion needs. A generic `const fn` can store a `TOut` but not compare or convert one, so an output range is built by a `const fn` on its concrete type, such as `Output::f32`, and converted through a sealed trait at run time.

use crate::fixed::ONE;

pub(crate) mod sealed {
    use super::Output;

    /// Maps Q15 into an output value, and compares output values for snap zones and grabbing.
    pub trait Scale: Copy + PartialOrd {
        /// What the output range precomputes for the conversion.
        type Factors: Copy + core::fmt::Debug;
        fn denormalize(n: u16, output: &Output<Self>) -> Self;
        /// The nearest value in the output range, and the range's `min` for NaN.
        fn clamp_to_range(self, output: &Output<Self>) -> Self;
        /// Whether `self` is in `target ± margin`, for a `margin` of 0 or more.
        fn is_within(self, margin: Self, target: Self) -> bool;
        /// Whether a knob that gives `self` rests on the held output `held`, and so grabs it.
        fn rests_on(self, held: Self, output: &Output<Self>) -> bool;
    }
}

/// A type a pot outputs: `u8`, `u16`, `u32`, `i8`, `i16`, `i32` or `f32`. Sealed.
pub trait OutputType: sealed::Scale {}

/// The reading range of a pot, such as `Input::new(0, 4095)` for a 12-bit ADC.
///
/// A reading outside the range is clamped to it.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    min: i32,
    max: i32,
    /// The multiplier `round(2^31 / span)`.
    mul: u32,
}

impl Input {
    /// A reading range. Panics unless `min < max` and `max - min` is at most 65535.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<f32> = Config::new(Input::new(0, 65536), Output::f32(0.0, 1.0));
    /// ```
    pub const fn new(min: i32, max: i32) -> Self {
        assert!(min < max, "input_min must be below input_max");
        let span = max.abs_diff(min);
        // A wider span would overflow the u32 product in `normalize`.
        assert!(
            span <= u16::MAX as u32,
            "input_max - input_min must fit 16 bits"
        );
        Self {
            min,
            max,
            mul: ((1 << 31) + span / 2) / span,
        }
    }

    /// Maps a reading into Q15.
    #[inline]
    pub(crate) fn normalize(&self, reading: i32) -> u16 {
        let clamped = if reading < self.min {
            self.min
        } else if reading > self.max {
            self.max
        } else {
            reading
        };
        let offset = (clamped - self.min) as u32;
        // `mul` is off by at most 1/2, so the product is at most 2^31 + span / 2 and the result is within span / 2^17 of a step of the exact one before rounding. For a 16-bit span that is under half a step, so `max` gives exactly 1.0.
        ((offset * self.mul + (1 << 15)) >> 16) as u16
    }
}

/// The output range of a pot, built by the constructor named after its type, such as `Output::f32(0.0, 100.0)`.
///
/// `min` is the output at the bottom of the reading range and `max` at the top. A `min` above `max` reverses the pot. Equal ends do not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(7, 7));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Output<T: sealed::Scale> {
    min: T,
    max: T,
    factors: <T as sealed::Scale>::Factors,
}

impl<T: sealed::Scale> Output<T> {
    /// The output at the bottom of the reading range.
    pub(crate) const fn min(&self) -> T {
        self.min
    }

    /// The output at the top of the reading range.
    pub(crate) const fn max(&self) -> T {
        self.max
    }
}

impl Output<f32> {
    /// An `f32` output range. Panics unless both ends are finite and differ.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, f32::INFINITY));
    /// ```
    ///
    /// Without an FPU this links soft-float routines.
    pub const fn f32(min: f32, max: f32) -> Self {
        assert!(
            min.is_finite() && max.is_finite(),
            "output_min and output_max must be finite"
        );
        assert!(min != max, "output_min must not equal output_max");
        let span = max - min;
        assert!(span.is_finite(), "output_max - output_min must be finite");
        Self {
            min,
            max,
            factors: span / ONE as f32,
        }
    }
}

impl sealed::Scale for f32 {
    /// The span divided by 1.0 in Q15: the size of one level, negative on a reversed range.
    type Factors = f32;

    #[inline]
    fn denormalize(n: u16, output: &Output<Self>) -> Self {
        // `min + (max - min)` can round to either side of `max`.
        if n == ONE {
            return output.max;
        }
        n as f32 * output.factors + output.min
    }

    fn clamp_to_range(self, output: &Output<Self>) -> Self {
        if self.is_nan() {
            return output.min;
        }
        let (low, high) = if output.min < output.max {
            (output.min, output.max)
        } else {
            (output.max, output.min)
        };
        if self < low {
            low
        } else if self > high {
            high
        } else {
            self
        }
    }

    /// Compares bit patterns, which order as the values do when neither is negative or NaN. Without an FPU this saves a soft-float call per zone. The `abs` on `margin` turns -0.0, whose bit pattern is above every positive one, into 0.0.
    #[inline]
    fn is_within(self, margin: Self, target: Self) -> bool {
        (self - target).abs().to_bits() <= margin.abs().to_bits()
    }

    /// Allows half a level, because a held value such as 0.7 on a range of 0.0 to 1.0 can lie between two levels, and a knob resting there never gives it exactly.
    #[inline]
    fn rests_on(self, held: Self, output: &Output<Self>) -> bool {
        (self - held).abs() <= output.factors.abs() * 0.5
    }
}

impl OutputType for f32 {}

macro_rules! integer_output_type {
    ($t:ident, $wide:ty) => {
        impl Output<$t> {
            #[doc = concat!("A `", stringify!($t), "` output range. Panics if `min == max`.")]
            pub const fn $t(min: $t, max: $t) -> Self {
                assert!(min != max, "output_min must not equal output_max");
                Self {
                    min,
                    max,
                    factors: (),
                }
            }
        }

        impl sealed::Scale for $t {
            type Factors = ();

            #[inline]
            fn denormalize(n: u16, output: &Output<Self>) -> Self {
                let min = output.min as $wide;
                let span = output.max as $wide - min;
                // Rounds to nearest; n = 1.0 gives exactly `max`.
                (min + ((n as $wide * span + (ONE / 2) as $wide) >> 15)) as $t
            }

            fn clamp_to_range(self, output: &Output<Self>) -> Self {
                if output.min < output.max {
                    self.clamp(output.min, output.max)
                } else {
                    self.clamp(output.max, output.min)
                }
            }

            // Saturates, so a zone does not wrap at the ends of the type.
            #[inline]
            fn is_within(self, margin: Self, target: Self) -> bool {
                self >= target.saturating_sub(margin) && self <= target.saturating_add(margin)
            }

            #[inline]
            fn rests_on(self, held: Self, _output: &Output<Self>) -> bool {
                self == held
            }
        }

        impl OutputType for $t {}
    };
}

// 1.0 in Q15 times a span below 2^16 fits an i32.
integer_output_type!(u8, i32);
integer_output_type!(i8, i32);
integer_output_type!(u16, i32);
integer_output_type!(i16, i32);
integer_output_type!(u32, i64);
integer_output_type!(i32, i64);

#[cfg(test)]
mod tests {
    use super::sealed::Scale;
    use super::*;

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
        assert_eq!(input.normalize(700), crate::fixed::from_fraction(0.7));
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
    fn f32_output_maps_levels_linearly() {
        let output = Output::f32(-60.0, 0.0);
        assert_eq!(f32::denormalize(0, &output), -60.0);
        assert_eq!(f32::denormalize(ONE, &output), 0.0);
        assert_eq!(f32::denormalize(ONE / 2, &output), -30.0);
    }

    #[test]
    fn f32_clamps_to_rising_and_reversed_ranges() {
        for output in [Output::f32(-60.0, 6.0), Output::f32(6.0, -60.0)] {
            assert_eq!((-0.1f32).clamp_to_range(&output), -0.1);
            assert_eq!((-60.1f32).clamp_to_range(&output), -60.0);
            assert_eq!(6.1f32.clamp_to_range(&output), 6.0);
            assert_eq!(f32::NEG_INFINITY.clamp_to_range(&output), -60.0);
            assert_eq!(f32::INFINITY.clamp_to_range(&output), 6.0);
            assert_eq!(f32::NAN.clamp_to_range(&output), output.min);
        }
    }

    #[test]
    fn f32_rests_within_half_a_level() {
        // One level is 1.0
        for output in [Output::f32(0.0, 32768.0), Output::f32(32768.0, 0.0)] {
            assert!(100.0f32.rests_on(100.5, &output));
            assert!(100.0f32.rests_on(99.5, &output));
            assert!(!100.0f32.rests_on(100.75, &output));
            assert!(!100.0f32.rests_on(99.25, &output));
        }
    }

    #[test]
    fn f32_output_reaches_both_ends_exactly() {
        // Rising and falling ranges where `min + (max - min)` rounds to just short of `max` and to just past it.
        for (min, max) in [(-10.0, -3.8), (-10.0, -3.7), (10.0, 3.8), (10.0, 3.7)] {
            let output = Output::f32(min, max);
            assert_ne!(min + (max - min), max, "{min}..={max}");
            assert_eq!(f32::denormalize(0, &output), min, "{min}..={max}");
            assert_eq!(f32::denormalize(ONE, &output), max, "{min}..={max}");
        }
    }

    #[test]
    fn integer_output_rounds_and_reaches_both_ends() {
        let output = Output::u8(0, 127);
        assert_eq!(u8::denormalize(0, &output), 0);
        assert_eq!(u8::denormalize(ONE, &output), 127);
        assert_eq!(u8::denormalize(ONE / 2, &output), 64);

        let output = Output::u32(0, u32::MAX);
        assert_eq!(u32::denormalize(ONE, &output), u32::MAX);
    }

    #[test]
    fn reversed_integer_output() {
        let output = Output::i16(1000, -1000);
        assert_eq!(i16::denormalize(0, &output), 1000);
        assert_eq!(i16::denormalize(ONE, &output), -1000);
        assert_eq!(i16::denormalize(ONE / 2, &output), 0);
        assert_eq!(1001i16.clamp_to_range(&output), 1000);
        assert_eq!((-1001i16).clamp_to_range(&output), -1000);
        assert_eq!(999i16.clamp_to_range(&output), 999);
    }

    #[test]
    fn full_16_bit_output_spans_do_not_overflow() {
        for (min, max) in [(0, u16::MAX), (u16::MAX, 0)] {
            let output = Output::u16(min, max);
            assert_eq!(u16::denormalize(0, &output), min);
            assert_eq!(u16::denormalize(ONE, &output), max);
        }
        for (min, max) in [(i16::MIN, i16::MAX), (i16::MAX, i16::MIN)] {
            let output = Output::i16(min, max);
            assert_eq!(i16::denormalize(0, &output), min);
            assert_eq!(i16::denormalize(ONE, &output), max);
        }
    }
}
