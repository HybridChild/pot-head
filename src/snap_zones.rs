//! Snap zones, applied to the Q15 value after the change threshold.

use crate::fixed::{ONE, from_fraction, is_fraction};

/// A zone covering `target ± threshold` in which a pot outputs `target`, in normalized units, converted to fixed point when it is built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapZone {
    /// The output for a value inside the zone.
    pub(crate) target: u16,
    low: u16,
    high: u16,
}

impl SnapZone {
    /// A zone covering `target ± threshold`, clipped to 0.0..=1.0.
    ///
    /// Panics unless `target` and `threshold` are in 0.0..=1.0, which in a `static` is a compile error.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::SnapZone;
    ///
    /// static BAD: SnapZone = SnapZone::new(1.5, 0.1);
    /// ```
    pub const fn new(target: f32, threshold: f32) -> Self {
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
        }
    }

    #[inline]
    pub(crate) fn contains(&self, value: u16) -> bool {
        self.low <= value && value <= self.high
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
        let zone = SnapZone::new(0.5, 0.1);

        assert!(zone.contains(from_fraction(0.4)));
        assert!(zone.contains(from_fraction(0.5)));
        assert!(zone.contains(from_fraction(0.6)));
        assert!(!zone.contains(from_fraction(0.39)));
        assert!(!zone.contains(from_fraction(0.61)));
    }

    #[test]
    fn clips_to_the_normalized_range() {
        let bottom = SnapZone::new(0.0, 0.02);
        assert!(bottom.contains(0));
        assert!(bottom.contains(from_fraction(0.02)));

        let top = SnapZone::new(1.0, 0.02);
        assert!(top.contains(ONE));
        assert_eq!(top.target, ONE);
    }

    #[test]
    fn overlaps() {
        let a = SnapZone::new(0.0, 0.05);
        let b = SnapZone::new(0.5, 0.05);
        let c = SnapZone::new(0.03, 0.03);

        assert!(!a.overlaps(&b));
        assert!(!b.overlaps(&c));
        assert!(a.overlaps(&c));
        assert!(c.overlaps(&a));
    }
}
