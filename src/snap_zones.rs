//! Snap zones, applied to the output value after denormalize.

use crate::output::OutputType;

/// A zone covering `target ± margin` in which a pot outputs exactly `target`, both in output units.
///
/// `SnapZone::new(0.0, 1.0)` on an output in dB is 0 dB ± 1 dB. On an integer output the zone contains the values the output takes after rounding, so 64 ± 1 covers 63, 64 and 65.
///
/// With an [`Input::slack`](crate::Input::slack), a margin wider than half that fraction of the output range, 1.34 times that fraction with the logarithmic curve, or `target · ((max / min)^(slack / 2) − 1)` with the exponential one, always snaps a knob resting on `target`, unless `target` is within the slack of an end in knob travel, where only a zone that covers that end does. A narrower one can be missed.
///
/// `Output::snap_zones` checks each zone against its range, so a target outside it does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Output, SnapZone};
///
/// static BAD: Output<f32> = Output::f32(-60.0, 6.0).snap_zones(&[SnapZone::new(7.0, 1.0)]);
/// ```
#[derive(Debug, Clone, Copy)]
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
