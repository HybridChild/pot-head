//! The reading and output ranges: the only places `TIn` and `TOut` meet the pipeline.
//!
//! A generic `const fn` can store a `TIn` but not compare or convert one, so each range is built by a `const fn` on its concrete type, such as `Input::u16`, which validates it and precomputes what the conversion needs. The conversion itself runs through a sealed trait at run time.

use core::fmt::Debug;

use crate::fixed::ONE;

pub(crate) mod sealed {
    use super::{Input, Output};

    /// Maps a reading into Q15.
    pub trait Normalize: Copy {
        fn normalize(self, input: &Input<Self>) -> u16;
    }

    /// Maps Q15 into an output value, and an output value back into Q15.
    pub trait Scale: Copy + PartialEq + Sized {
        /// What the output range precomputes for the conversion.
        type Factors: Copy + core::fmt::Debug;
        fn denormalize(n: u16, output: &Output<Self>) -> Self
        where
            Self: super::OutputType;
        fn normalize_output(self, output: &Output<Self>) -> u16
        where
            Self: super::OutputType;
    }
}

/// A type a pot reads: `u8`, `u16`, `u32`, `i8`, `i16` or `i32`. Sealed.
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
    /// The high 16 bits of `round(2^(31 + shift) / span)`, which lies in (2^31, 2^32].
    mul_high: u32,
    /// The low 16 bits of the same multiplier.
    mul_low: u32,
    /// The smallest shift with `span < 2^shift`, so `offset · mul_high` stays below `2^(15 + shift)`, at most 2^31 for a 16-bit span.
    shift: u8,
}

impl<T: Copy> Input<T> {
    const fn with_span(min: T, max: T, span: u64) -> Self {
        let mut shift = 0;
        while (1u64 << shift) <= span {
            shift += 1;
        }
        let mul = ((1u128 << (31 + shift)) + span as u128 / 2) / span as u128;
        Self {
            min,
            max,
            mul_high: (mul >> 16) as u32,
            mul_low: (mul & 0xFFFF) as u32,
            shift,
        }
    }
}

macro_rules! reading_type {
    ($t:ident, $wide:ty, $product:ty) => {
        impl Input<$t> {
            #[doc = concat!("A `", stringify!($t), "` reading range. Panics unless `min < max`, which in a `static` is a compile error.")]
            pub const fn $t(min: $t, max: $t) -> Self {
                assert!(min < max, "input_min must be below input_max");
                Self::with_span(min, max, (max as i64 - min as i64) as u64)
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
                let offset = (clamped as $wide - input.min as $wide) as $product;
                // `offset · mul / 2^16` in two products, each within $product, then rounded to nearest at the final shift: the result is the exact `offset · 2^15 / span` to within 2^-16 of a step before rounding, so a reading on a virtual value set by `set_virtual_value` lands on the same step.
                let scaled = offset * input.mul_high as $product
                    + ((offset * input.mul_low as $product) >> 16);
                let half = 1 << (input.shift - 1);
                (((scaled + half) >> input.shift) as u16).min(ONE)
            }
        }

        impl ReadingType for $t {}
    };
}

// A 16-bit offset times a 16-bit half of the multiplier fits a u32; a 32-bit one needs a u64.
reading_type!(u8, i32, u32);
reading_type!(i8, i32, u32);
reading_type!(u16, i32, u32);
reading_type!(i16, i32, u32);
reading_type!(u32, i64, u64);
reading_type!(i32, i64, u64);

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
        n as f32 * output.factors.0 + output.min
    }

    fn normalize_output(self, output: &Output<Self>) -> u16 {
        // The cast saturates, mapping NaN and values below the range to 0.
        (((self - output.min) * output.factors.1 + 0.5) as u16).min(ONE)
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
                let mut offset = (self as i64 - output.min as i64) * ONE as i64;
                let mut span = output.max as i64 - output.min as i64;
                if span < 0 {
                    offset = -offset;
                    span = -span;
                }
                (offset + span / 2).div_euclid(span).clamp(0, ONE as i64) as u16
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
    fn readings_round_to_the_nearest_step() {
        for max in [
            1u16, 2, 3, 255, 1000, 1023, 4095, 4096, 32767, 32768, 65534, 65535,
        ] {
            let input = Input::u16(0, max);
            assert_eq!(max.normalize(&input), ONE, "0..={max}");
            let step = (max / 4096).max(1);
            for x in (0..=max).step_by(step as usize) {
                let exact = x as f64 * ONE as f64 / max as f64;
                let n = x.normalize(&input) as f64;
                assert!(
                    (n - exact).abs() <= 0.5 + 1e-4,
                    "{x} of {max}: {n} vs {exact}"
                );
            }
        }
        // The reading at 70% lands on the step `set_virtual_value(0.7)` gives.
        let input = Input::u16(0, 1000);
        assert_eq!(700u16.normalize(&input), crate::fixed::from_fraction(0.7));
    }

    #[test]
    fn wide_and_signed_ranges() {
        let input = Input::u32(0, u32::MAX);
        assert_eq!(u32::MAX.normalize(&input), ONE);
        assert_eq!((u32::MAX / 2 + 1).normalize(&input), ONE / 2);

        let input = Input::i32(i32::MIN, i32::MAX);
        assert_eq!(i32::MIN.normalize(&input), 0);
        assert_eq!(i32::MAX.normalize(&input), ONE);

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
}
