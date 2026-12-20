//! The output range: where `TOut` enters the pipeline, with the stages whose settings it holds: the curve, the conversion to `TOut` and the snap zones.
//!
//! An `Output` is built by a `const fn` that validates it and precomputes what the conversion needs. A generic `const fn` can store a `TOut` but not compare or convert one, so an output range is built by a `const fn` on its concrete type, such as `Output::f32`, and converted through a sealed trait at run time.

use crate::curves::Curve;
use crate::fixed::ONE;
use crate::snap_zones::SnapZone;

pub(crate) mod sealed {
    use super::{Output, OutputType};

    /// Maps Q15 into an output value, and compares output values with snap zones.
    pub trait Scale: 'static + Copy + PartialOrd {
        /// What the output range precomputes for the conversion.
        type Step: Copy + core::fmt::Debug;
        fn denormalize(n: u16, output: &Output<Self>) -> Self
        where
            Self: OutputType;
        /// Whether `self` is in `target ± margin`, for a `margin` of 0 or more.
        fn is_within(self, margin: Self, target: Self) -> bool;
    }
}

/// A type a pot outputs: `u8`, `u16`, `u32`, `i8`, `i16`, `i32` or `f32`. Sealed.
pub trait OutputType: sealed::Scale {}

/// The output range of a pot, built by the constructor named after its type, such as `Output::f32(0.0, 100.0)`.
///
/// `min` is the output at the bottom of the knob's travel and `max` at the top. To reverse a pot, reverse its [`Input`](crate::Input). A `min` that is not below `max` does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(127, 0));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Output<T: OutputType> {
    /// The output at the bottom of the knob's travel, which is also a new pot's output.
    pub(crate) min: T,
    max: T,
    step: <T as sealed::Scale>::Step,
    curve: Curve,
    snap_zones: &'static [SnapZone<T>],
}

impl<T: OutputType> Output<T> {
    /// Apply an audio taper, `(x + 5x³) / 6`. Computed in integer arithmetic, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic;
        self
    }

    /// What the knob's `position` in Q15 gives after the curve and the conversion to `T`, before snap zones.
    pub(crate) fn physical(&self, position: u16) -> T {
        T::denormalize(self.curve.apply(position), self)
    }

    /// The target of the snap zone `value` falls in, or `value` outside every zone. Zones are checked in order and the first match wins.
    pub(crate) fn snap(&self, value: T) -> T {
        self.snap_zones
            .iter()
            .find(|zone| zone.contains(value))
            .map_or(value, |zone| zone.target)
    }

    /// The nearest value in the range, and `min` for NaN.
    ///
    /// Never compare with `>=` here: a second kind of comparison links another soft-float routine, about 100 bytes of flash on thumbv6m.
    pub(crate) fn clamp(&self, value: T) -> T {
        if value > self.max {
            self.max
        } else if value > self.min {
            value
        } else {
            self.min
        }
    }
}

impl Output<f32> {
    /// An `f32` output range. Panics unless `min < max` and both ends and their difference are finite.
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
            "min and max must be finite"
        );
        assert!(min < max, "min must be below max");
        let span = max - min;
        assert!(span.is_finite(), "max - min must be finite");
        Self {
            min,
            max,
            step: span / ONE as f32,
            curve: Curve::Linear,
            snap_zones: &[],
        }
    }
}

impl sealed::Scale for f32 {
    /// The span divided by 1.0 in Q15: the size of one level.
    type Step = f32;

    #[inline]
    fn denormalize(n: u16, output: &Output<Self>) -> Self {
        // `min + (max - min)` can round to either side of `max`.
        if n == ONE {
            return output.max;
        }
        n as f32 * output.step + output.min
    }

    /// Compares bit patterns, which order as the values do when neither is negative or NaN. Without an FPU this saves a soft-float call per zone. The `abs` on `margin` turns -0.0, whose bit pattern is above every positive one, into 0.0.
    #[inline]
    fn is_within(self, margin: Self, target: Self) -> bool {
        (self - target).abs().to_bits() <= margin.abs().to_bits()
    }
}

impl OutputType for f32 {}

macro_rules! integer_output_type {
    ($t:ident, $wide:ty) => {
        impl Output<$t> {
            #[doc = concat!("A `", stringify!($t), "` output range. Panics unless `min < max`.")]
            pub const fn $t(min: $t, max: $t) -> Self {
                assert!(min < max, "min must be below max");
                Self {
                    min,
                    max,
                    step: (),
                    curve: Curve::Linear,
                    snap_zones: &[],
                }
            }
        }

        impl sealed::Scale for $t {
            type Step = ();

            #[inline]
            fn denormalize(n: u16, output: &Output<Self>) -> Self {
                let min = output.min as $wide;
                let span = output.max as $wide - min;
                // Rounds to nearest; n = 1.0 gives exactly `max`.
                (min + ((n as $wide * span + (ONE / 2) as $wide) >> 15)) as $t
            }

            // Saturates, so a zone does not wrap at the ends of the type.
            #[inline]
            fn is_within(self, margin: Self, target: Self) -> bool {
                self >= target.saturating_sub(margin) && self <= target.saturating_add(margin)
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

// A generic `const fn` cannot compare a `T`, so each output type has its own.
macro_rules! snap_zones_method {
    ($($t:ident),*) => {$(
        impl Output<$t> {
            /// Output a zone's target for a value inside it, in output units, after the curve. Zones are checked in order and the first one containing the value applies, so zones may overlap.
            ///
            /// Panics unless every target is in this range and every margin is 0 or more.
            pub const fn snap_zones(mut self, zones: &'static [SnapZone<$t>]) -> Self {
                let mut i = 0;
                while i < zones.len() {
                    let SnapZone { target, margin } = zones[i];
                    assert!(
                        self.min <= target && target <= self.max,
                        "snap zone target must be in the output range"
                    );
                    assert!(margin >= 0 as $t, "snap zone margin must be 0 or more");
                    i += 1;
                }
                self.snap_zones = zones;
                self
            }
        }
    )*};
}

snap_zones_method!(u8, u16, u32, i8, i16, i32, f32);

#[cfg(test)]
mod tests {
    use super::sealed::Scale;
    use super::*;

    #[test]
    fn f32_output_maps_levels_linearly() {
        let output = Output::f32(-60.0, 0.0);
        assert_eq!(f32::denormalize(0, &output), -60.0);
        assert_eq!(f32::denormalize(ONE, &output), 0.0);
        assert_eq!(f32::denormalize(ONE / 2, &output), -30.0);
    }

    #[test]
    fn clamps_outputs_to_the_range() {
        let output = Output::f32(-60.0, 6.0);
        assert_eq!(output.clamp(-0.1), -0.1);
        assert_eq!(output.clamp(-60.1), -60.0);
        assert_eq!(output.clamp(6.1), 6.0);
        assert_eq!(output.clamp(f32::NEG_INFINITY), -60.0);
        assert_eq!(output.clamp(f32::INFINITY), 6.0);
        assert_eq!(output.clamp(f32::NAN), -60.0);

        let output = Output::i16(-1000, 1000);
        assert_eq!(output.clamp(-1001), -1000);
        assert_eq!(output.clamp(-1000), -1000);
        assert_eq!(output.clamp(999), 999);
        assert_eq!(output.clamp(1001), 1000);
    }

    #[test]
    fn f32_output_reaches_both_ends_exactly() {
        // Ranges where `min + (max - min)` rounds to just past `max` and to just short of it.
        for (min, max) in [(-10.0, -3.8), (-10.0, -3.7)] {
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
    fn signed_integer_output() {
        let output = Output::i16(-1000, 1000);
        assert_eq!(i16::denormalize(0, &output), -1000);
        assert_eq!(i16::denormalize(ONE, &output), 1000);
        assert_eq!(i16::denormalize(ONE / 2, &output), 0);
    }

    #[test]
    fn full_16_bit_output_spans_do_not_overflow() {
        let output = Output::u16(0, u16::MAX);
        assert_eq!(u16::denormalize(0, &output), 0);
        assert_eq!(u16::denormalize(ONE, &output), u16::MAX);

        let output = Output::i16(i16::MIN, i16::MAX);
        assert_eq!(i16::denormalize(0, &output), i16::MIN);
        assert_eq!(i16::denormalize(ONE, &output), i16::MAX);
    }
}
