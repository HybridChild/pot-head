//! Snap and dead zones, applied to the Q15 value after the change threshold.

use crate::fixed::{ONE, from_fraction, is_fraction};

/// What a pot outputs inside a snap zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapZoneType {
    /// The zone's target.
    Snap,
    /// The last output from before the value entered the zone.
    Dead,
}

/// A zone covering `target ± threshold`, in normalized units, converted to fixed point when it is built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapZone {
    target: u16,
    low: u16,
    high: u16,
    zone_type: SnapZoneType,
}

impl SnapZone {
    /// A zone covering `target ± threshold`, clipped to 0.0..=1.0. A `Snap` zone outputs `target`.
    ///
    /// Panics unless `target` and `threshold` are in 0.0..=1.0, which in a `static` is a compile error.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{SnapZone, SnapZoneType};
    ///
    /// static BAD: SnapZone = SnapZone::new(1.5, 0.1, SnapZoneType::Snap);
    /// ```
    pub const fn new(target: f32, threshold: f32, zone_type: SnapZoneType) -> Self {
        assert!(is_fraction(target), "snap zone target must be in 0.0..=1.0");
        assert!(
            is_fraction(threshold),
            "snap zone threshold must be in 0.0..=1.0"
        );
        let target = from_fraction(target);
        let threshold = from_fraction(threshold);
        let high = target as u32 + threshold as u32;
        Self {
            target,
            low: target.saturating_sub(threshold),
            high: if high > ONE as u32 { ONE } else { high as u16 },
            zone_type,
        }
    }

    #[inline]
    pub(crate) fn contains(&self, value: u16) -> bool {
        self.low <= value && value <= self.high
    }

    /// The output for a value inside the zone.
    #[inline]
    pub(crate) fn apply(&self, last_output: u16) -> u16 {
        match self.zone_type {
            SnapZoneType::Snap => self.target,
            SnapZoneType::Dead => last_output,
        }
    }

    /// Whether the zone holds the last output rather than snapping to its target.
    #[cfg(feature = "grab-mode")]
    #[inline]
    pub(crate) fn is_dead(&self) -> bool {
        matches!(self.zone_type, SnapZoneType::Dead)
    }

    /// Whether the two zones share a value.
    pub(crate) const fn overlaps(&self, other: &SnapZone) -> bool {
        self.low <= other.high && other.low <= self.high
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_its_ends() {
        let zone = SnapZone::new(0.5, 0.1, SnapZoneType::Snap);

        assert!(zone.contains(from_fraction(0.4)));
        assert!(zone.contains(from_fraction(0.5)));
        assert!(zone.contains(from_fraction(0.6)));
        assert!(!zone.contains(from_fraction(0.39)));
        assert!(!zone.contains(from_fraction(0.61)));
    }

    #[test]
    fn snap_outputs_target_and_dead_holds() {
        let snap = SnapZone::new(0.5, 0.1, SnapZoneType::Snap);
        let dead = SnapZone::new(0.5, 0.1, SnapZoneType::Dead);

        assert_eq!(snap.apply(123), ONE / 2);
        assert_eq!(dead.apply(123), 123);
    }

    #[test]
    fn clips_to_the_normalized_range() {
        let bottom = SnapZone::new(0.0, 0.02, SnapZoneType::Snap);
        assert!(bottom.contains(0));
        assert!(bottom.contains(from_fraction(0.02)));

        let top = SnapZone::new(1.0, 0.02, SnapZoneType::Snap);
        assert!(top.contains(ONE));
        assert_eq!(top.apply(0), ONE);
    }

    #[test]
    fn overlaps() {
        let a = SnapZone::new(0.0, 0.05, SnapZoneType::Snap);
        let b = SnapZone::new(0.5, 0.05, SnapZoneType::Snap);
        let c = SnapZone::new(0.03, 0.03, SnapZoneType::Snap);

        assert!(!a.overlaps(&b));
        assert!(!b.overlaps(&c));
        assert!(a.overlaps(&c));
        assert!(c.overlaps(&a));
    }
}
