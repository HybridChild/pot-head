//! The reading and output ranges: the only places `TIn` and `TOut` meet the pipeline.
//!
//! A generic `const fn` can store a `TIn` but not compare or convert one, so each range is built by a `const fn` on its concrete type, such as `Input::u16`, which validates it and precomputes what the conversion needs. The conversion itself runs through a sealed trait at run time.

use crate::fixed::ONE;

pub(crate) mod sealed {
    use super::{Input, Output};

    /// Maps a reading into Q15.
    pub trait Normalize: Copy {
        fn normalize(self, input: &Input<Self>) -> u16;
    }

    /// Maps Q15 into an output value, and an output value back into Q15.
    pub trait Scale: Copy + Sized {
        /// What the output range precomputes for the conversion.
        type Factors: Copy + core::fmt::Debug;
        fn denormalize(n: u16, output: &Output<Self>) -> Self
        where
            Self: super::OutputType;
        fn normalize_output(self, output: &Output<Self>) -> u16
        where
            Self: super::OutputType;
        /// Whether two Q15 levels are the same output. Both change reporting and grab mode ask this, so a knob that shows the virtual value also grabs it.
        fn same_output(a: u16, b: u16, output: &Output<Self>) -> bool
        where
            Self: super::OutputType;
    }
}

/// A type a pot reads: `u8`, `u16`, `i8` or `i16`. Sealed.
pub trait ReadingType: sealed::Normalize {}

/// A type a pot outputs: `u8`, `u16`, `u32`, `i8`, `i16`, `i32` or `f32`. Sealed.
pub trait OutputType: sealed::Scale {}

/// The reading range of a pot, built by the constructor named after its type, such as `Input::u16(0, 4095)`.
///
/// A reading outside the range is clamped to it.
#[derive(Clone, Copy, Debug)]
pub struct Input<T> {
    min: T,
    max: T,
    /// The multiplier `round(2^31 / span)`.
    mul: u32,
}

macro_rules! reading_type {
    ($t:ident) => {
        impl Input<$t> {
            #[doc = concat!("A `", stringify!($t), "` reading range. Panics unless `min < max`, which in a `static` is a compile error.")]
            pub const fn $t(min: $t, max: $t) -> Self {
                assert!(min < max, "input_min must be below input_max");
                let span = (max as i32 - min as i32) as u32;
                Self {
                    min,
                    max,
                    mul: ((1 << 31) + span / 2) / span,
                }
            }
        }

        impl sealed::Normalize for $t {
            #[inline]
            fn normalize(self, input: &Input<Self>) -> u16 {
                let clamped = if self < input.min {
                    input.min
                } else if self > input.max {
                    input.max
                } else {
                    self
                };
                let offset = (clamped as i32 - input.min as i32) as u32;
                // `mul` is off by at most 1/2, so the product is at most 2^31 + span / 2 and the result is within span / 2^17 of a step of the exact one before rounding. For a 16-bit span that is under half a step, so `max` gives exactly 1.0.
                ((offset * input.mul + (1 << 15)) >> 16) as u16
            }
        }

        impl ReadingType for $t {}
    };
}

// A wider reading would overflow the u32 product.
reading_type!(u8);
reading_type!(i8);
reading_type!(u16);
reading_type!(i16);

/// The output range of a pot, built by the constructor named after its type, such as `Output::f32(0.0, 100.0)`.
///
/// `min` is the output at the bottom of the reading range and `max` at the top. A `min` above `max` reverses the pot. Equal ends do not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<u16, u8> = Config::new(Input::u16(0, 4095), Output::u8(7, 7));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Output<T: OutputType> {
    min: T,
    max: T,
    factors: <T as sealed::Scale>::Factors,
}

impl Output<f32> {
    /// An `f32` output range. Panics unless both ends are finite and differ, which in a `static` is a compile error.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, f32::INFINITY));
    /// ```
    ///
    /// Converting the result costs one integer-to-float conversion, one multiply and one add, which without an FPU links the soft-float routines for them.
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
            factors: (span / ONE as f32, ONE as f32 / span),
        }
    }
}

impl sealed::Scale for f32 {
    /// The span divided by 1.0 in Q15, and its reciprocal.
    type Factors = (f32, f32);

    #[inline]
    fn denormalize(n: u16, output: &Output<Self>) -> Self {
        // `min + (max - min)` can round to either side of `max`.
        if n == ONE {
            return output.max;
        }
        n as f32 * output.factors.0 + output.min
    }

    fn normalize_output(self, output: &Output<Self>) -> u16 {
        // The cast saturates, mapping NaN and values below the range to 0.
        (((self - output.min) * output.factors.1 + 0.5) as u16).min(ONE)
    }

    /// Compares the levels, which takes no floating point. Levels that round to the same `f32`, in a range that is narrow but far from zero, count as different.
    #[inline]
    fn same_output(a: u16, b: u16, _output: &Output<Self>) -> bool {
        a == b
    }
}

impl OutputType for f32 {}

macro_rules! integer_output_type {
    ($t:ident, $wide:ty) => {
        impl Output<$t> {
            #[doc = concat!("A `", stringify!($t), "` output range. Panics if `min == max`, which in a `static` is a compile error.")]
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

            fn normalize_output(self, output: &Output<Self>) -> u16 {
                // With an `i32`, a full 16-bit span reaches exactly `i32::MAX` in the rounded sum, so there is no room for another bit of scale.
                let mut offset = (self as $wide - output.min as $wide) * ONE as $wide;
                let mut span = output.max as $wide - output.min as $wide;
                if span < 0 {
                    offset = -offset;
                    span = -span;
                }
                (offset + span / 2)
                    .div_euclid(span)
                    .clamp(0, ONE as $wide) as u16
            }

            /// Compares the denormalized values, since neighbouring levels can round to the same integer.
            #[inline]
            fn same_output(a: u16, b: u16, output: &Output<Self>) -> bool {
                a == b || Self::denormalize(a, output) == Self::denormalize(b, output)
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
    use super::sealed::{Normalize, Scale};
    use super::*;

    #[test]
    fn every_u8_span_maps_its_ends_exactly_and_is_monotonic() {
        for min in 0..=254u8 {
            for max in (min + 1)..=255u8 {
                let input = Input::u8(min, max);
                assert_eq!(min.normalize(&input), 0);
                assert_eq!(max.normalize(&input), ONE, "{min}..={max}");
                let mut last = 0;
                for x in min..=max {
                    let n = x.normalize(&input);
                    assert!(n >= last);
                    last = n;
                }
            }
        }
    }

    #[test]
    fn every_u16_span_maps_its_ends_exactly() {
        for max in 1..=u16::MAX {
            let input = Input::u16(0, max);
            assert_eq!(0u16.normalize(&input), 0);
            assert_eq!(max.normalize(&input), ONE, "0..={max}");
        }
    }

    #[test]
    fn readings_round_to_the_nearest_step() {
        for max in [
            1u16, 2, 3, 255, 1000, 1023, 4095, 4096, 32767, 32768, 65534, 65535,
        ] {
            let input = Input::u16(0, max);
            // Half a step, plus the error of the rounded multiplier.
            let bound = 0.5 + max as f64 / (1u32 << 17) as f64;
            for x in 0..=max {
                let exact = x as f64 * ONE as f64 / max as f64;
                let n = x.normalize(&input) as f64;
                assert!((n - exact).abs() <= bound, "{x} of {max}: {n} vs {exact}");
            }
        }
        // The reading at 70% lands on the step `set_virtual_value(0.7)` gives.
        let input = Input::u16(0, 1000);
        assert_eq!(700u16.normalize(&input), crate::fixed::from_fraction(0.7));
    }

    #[test]
    fn signed_ranges() {
        let input = Input::i16(i16::MIN, i16::MAX);
        assert_eq!(i16::MIN.normalize(&input), 0);
        assert_eq!(i16::MAX.normalize(&input), ONE);

        let input = Input::i16(-100, 100);
        assert_eq!(0i16.normalize(&input), ONE / 2);
    }

    #[test]
    fn clamps_readings_outside_the_range() {
        let input = Input::u16(100, 200);
        assert_eq!(50u16.normalize(&input), 0);
        assert_eq!(300u16.normalize(&input), ONE);
    }

    #[test]
    fn f32_output_round_trips() {
        let output = Output::f32(-60.0, 0.0);
        assert_eq!(f32::denormalize(0, &output), -60.0);
        assert_eq!(f32::denormalize(ONE, &output), 0.0);
        assert_eq!(f32::denormalize(ONE / 2, &output), -30.0);
        assert_eq!((-30.0f32).normalize_output(&output), ONE / 2);
        assert_eq!((-90.0f32).normalize_output(&output), 0);
        assert_eq!(10.0f32.normalize_output(&output), ONE);
        assert_eq!(f32::NAN.normalize_output(&output), 0);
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
        assert_eq!(64u8.normalize_output(&output), 16513);

        let output = Output::u32(0, u32::MAX);
        assert_eq!(u32::denormalize(ONE, &output), u32::MAX);
    }

    #[test]
    fn reversed_integer_output() {
        let output = Output::i16(1000, -1000);
        assert_eq!(i16::denormalize(0, &output), 1000);
        assert_eq!(i16::denormalize(ONE, &output), -1000);
        assert_eq!(i16::denormalize(ONE / 2, &output), 0);
        assert_eq!(1000i16.normalize_output(&output), 0);
        assert_eq!((-1000i16).normalize_output(&output), ONE);
        assert_eq!(0i16.normalize_output(&output), ONE / 2);
    }

    #[test]
    fn full_16_bit_output_spans_do_not_overflow() {
        for (min, max) in [(0, u16::MAX), (u16::MAX, 0)] {
            let output = Output::u16(min, max);
            assert_eq!(min.normalize_output(&output), 0);
            assert_eq!(max.normalize_output(&output), ONE);
        }
        for (min, max) in [(i16::MIN, i16::MAX), (i16::MAX, i16::MIN)] {
            let output = Output::i16(min, max);
            assert_eq!(min.normalize_output(&output), 0);
            assert_eq!(max.normalize_output(&output), ONE);
        }

        // The values farthest outside a narrow range.
        let output = Output::i16(i16::MAX - 1, i16::MAX);
        assert_eq!(i16::MIN.normalize_output(&output), 0);
        let output = Output::i16(i16::MIN + 1, i16::MIN);
        assert_eq!(i16::MAX.normalize_output(&output), 0);
        let output = Output::i16(i16::MIN, i16::MIN + 1);
        assert_eq!(i16::MAX.normalize_output(&output), ONE);
    }
}
