//! The reading and output ranges: the only places a reading and `TOut` meet the pipeline. Each also holds the settings in its units.
//!
//! Each range is built by a `const fn` that validates it and precomputes what the conversion needs. A generic `const fn` can store a `TOut` but not compare or convert one, so an output range is built by a `const fn` on its concrete type, such as `Output::f32`, and converted through a sealed trait at run time.

use crate::curves::{Curve, LOG_TABLE};
use crate::fixed::ONE;
use crate::slack::{from_fraction, is_fraction};
use crate::snap_zones::SnapZone;

pub(crate) mod sealed {
    use super::Output;

    /// Maps Q15 into an output value, and compares output values with snap zones.
    pub trait Scale: 'static + Copy + PartialOrd {
        /// What the output range precomputes for the conversion.
        type Step: Copy + core::fmt::Debug;
        fn denormalize(n: u16, output: &Output<Self>) -> Self;
        /// Whether `self` is in `target ± margin`, for a `margin` of 0 or more.
        fn is_within(self, margin: Self, target: Self) -> bool;
    }
}

/// A type a pot outputs: `u8`, `u16`, `u32`, `i8`, `i16`, `i32` or `f32`. Sealed.
pub trait OutputType: sealed::Scale {}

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
    pub(crate) half_slack: u16,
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
        assert!(is_fraction(slack), "slack must be in 0.0..=1.0");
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
}

/// The output range of a pot, built by the constructor named after its type, such as `Output::f32(0.0, 100.0)`.
///
/// `min` is the output at the bottom of the knob's travel and `max` at the top. To reverse a pot, reverse its [`Input`]. A `min` that is not below `max` does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(127, 0));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Output<T: sealed::Scale> {
    min: T,
    max: T,
    step: <T as sealed::Scale>::Step,
    pub(crate) curve: Curve,
    pub(crate) snap_zones: &'static [SnapZone<T>],
}

impl<T: sealed::Scale> Output<T> {
    /// The output at the bottom of the knob's travel.
    pub(crate) const fn min(&self) -> T {
        self.min
    }

    /// Apply an audio taper, `(e^(3x) − 1) / (e^3 − 1)`. Computed from a 258-byte table, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic(&LOG_TABLE);
        self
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
