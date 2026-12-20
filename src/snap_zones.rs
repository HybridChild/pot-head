//! Snap zones, applied to the output value after denormalize.

use crate::range::OutputType;

pub(crate) mod sealed {
    /// Compares an output value with a zone. Each output type has its own implementation, because the ends of an integer zone have to saturate.
    pub trait Snap: Copy {
        /// Whether `self` is in `target ± margin`, for a `margin` of 0 or more.
        fn is_within(self, margin: Self, target: Self) -> bool;
    }
}

/// A zone covering `target ± margin` in which a pot outputs exactly `target`, both in output units.
///
/// `SnapZone::new(0.0, 1.0)` on an output in dB is 0 dB ± 1 dB. On an integer output the zone contains the values the output takes after rounding, so 64 ± 1 covers 63, 64 and 65.
///
/// With a [`Config::change_threshold`](crate::Config::change_threshold), a margin wider than the same fraction of the output range, or 3.2 times that with the logarithmic curve, always snaps a knob resting on `target`. A narrower one can be missed.
///
/// `Config::snap_zones` checks each zone against the output range, so a target outside it does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output, SnapZone};
///
/// static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(-60.0, 6.0))
///     .snap_zones(&[SnapZone::new(7.0, 1.0)]);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapZone<TOut> {
    /// The output for a value inside the zone.
    pub(crate) target: TOut,
    pub(crate) margin: TOut,
}

impl<TOut: OutputType> SnapZone<TOut> {
    /// A zone covering `target ± margin`. The part of it outside the output range has no effect.
    pub const fn new(target: TOut, margin: TOut) -> Self {
        Self { target, margin }
    }

    #[inline]
    pub(crate) fn contains(&self, value: TOut) -> bool {
        value.is_within(self.margin, self.target)
    }
}

impl sealed::Snap for f32 {
    /// Compares bit patterns, which order as the values do when neither is negative or NaN. Without an FPU this saves a soft-float call per zone. The `abs` on `margin` turns -0.0, whose bit pattern is above every positive one, into 0.0.
    #[inline]
    fn is_within(self, margin: Self, target: Self) -> bool {
        (self - target).abs().to_bits() <= margin.abs().to_bits()
    }
}

macro_rules! integer_snap {
    ($($t:ty),+) => {$(
        impl sealed::Snap for $t {
            #[inline]
            fn is_within(self, margin: Self, target: Self) -> bool {
                self >= target.saturating_sub(margin) && self <= target.saturating_add(margin)
            }
        }
    )+};
}

integer_snap!(u8, u16, u32, i8, i16, i32);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f32_zone_contains_its_ends() {
        let zone = SnapZone::new(0.0f32, 1.0);

        assert!(zone.contains(-1.0));
        assert!(zone.contains(0.0));
        assert!(zone.contains(1.0));
        assert!(!zone.contains(-1.001));
        assert!(!zone.contains(1.001));
    }

    #[test]
    fn an_f32_zone_with_a_margin_of_zero_contains_only_its_target() {
        for margin in [0.0, -0.0] {
            let zone = SnapZone::new(-6.0f32, margin);
            assert!(zone.contains(-6.0));
            assert!(!zone.contains(-5.999));
            assert!(!zone.contains(-6.001));
        }
    }

    #[test]
    fn integer_zone_contains_its_ends() {
        let zone = SnapZone::new(64u8, 1);
        assert!([63, 64, 65].iter().all(|&value| zone.contains(value)));
        assert!(!zone.contains(62));
        assert!(!zone.contains(66));

        let zone = SnapZone::new(-10i16, 5);
        assert!(zone.contains(-15));
        assert!(zone.contains(-5));
        assert!(!zone.contains(-16));
        assert!(!zone.contains(-4));
    }

    #[test]
    fn a_zone_without_a_margin_contains_only_its_target() {
        let zone = SnapZone::new(64u8, 0);
        assert!(zone.contains(64));
        assert!(!zone.contains(63));
        assert!(!zone.contains(65));
    }

    #[test]
    fn integer_zones_do_not_wrap_at_the_ends_of_their_type() {
        let bottom = SnapZone::new(0u8, 2);
        assert!(bottom.contains(2));
        assert!(!bottom.contains(3));
        assert!(!bottom.contains(u8::MAX));

        let top = SnapZone::new(i32::MAX, 2);
        assert!(top.contains(i32::MAX - 2));
        assert!(!top.contains(i32::MAX - 3));
        assert!(!top.contains(i32::MIN));
    }
}
