//! Response curves, applied to the Q15 value after the change threshold.

use core::fmt;

use crate::fixed::ONE;

/// The configured response curve.
#[derive(Clone, Copy)]
pub(crate) enum Curve {
    /// Output equals input.
    Linear,
    /// Audio taper: `(e^(3x) − 1) / (e^3 − 1)`, from a table with linear interpolation. The configuration refers to the table, so a build links it only if one of its configurations uses it.
    Logarithmic(&'static Table),
}

impl Curve {
    #[inline]
    pub(crate) fn apply(self, x: u16) -> u16 {
        match self {
            Curve::Linear => x,
            Curve::Logarithmic(table) => interpolate(table, x),
        }
    }
}

/// Names the curve, where a derived `Debug` would print every table entry.
impl fmt::Debug for Curve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Curve::Linear => "Linear",
            Curve::Logarithmic(_) => "Logarithmic",
        })
    }
}

/// log2 of the number of table segments. 128 segments keep the interpolation within 2.5 LSB of the exact curve, and the table takes 258 bytes of flash.
const SEGMENT_BITS: u32 = 7;
const SEGMENTS: usize = 1 << SEGMENT_BITS;
/// Bits of a Q15 value below the segment index.
const FRACTION_BITS: u32 = 15 - SEGMENT_BITS;

/// A rising curve at each segment boundary, in Q15.
type Table = [u16; SEGMENTS + 1];

/// The logarithmic curve.
pub(crate) static LOG_TABLE: Table = log_table();

#[inline]
fn interpolate(table: &Table, x: u16) -> u16 {
    debug_assert!(x <= ONE);
    let i = (x >> FRACTION_BITS) as usize;
    if i >= SEGMENTS {
        return ONE;
    }
    let low = table[i] as u32;
    let high = table[i + 1] as u32;
    let fraction = (x & ((1 << FRACTION_BITS) - 1)) as u32;
    // The curve rises, so `high - low` cannot underflow.
    (low + (((high - low) * fraction + (1 << (FRACTION_BITS - 1))) >> FRACTION_BITS)) as u16
}

const fn log_table() -> Table {
    let top = exp(3.0) - 1.0;
    let mut table = [0u16; SEGMENTS + 1];
    let mut i = 0;
    while i <= SEGMENTS {
        let x = i as f64 / SEGMENTS as f64;
        table[i] = ((exp(3.0 * x) - 1.0) / top * ONE as f64 + 0.5) as u16;
        i += 1;
    }
    table
}

/// `e^x` for 0 ≤ x ≤ 3 by its Taylor series, for building the table at compile time. 40 terms leave the remainder far below `f64` precision.
const fn exp(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n < 40 {
        term = term * x / n as f64;
        sum += term;
        n += 1;
    }
    sum
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;

    const LOGARITHMIC: Curve = Curve::Logarithmic(&LOG_TABLE);

    fn exact(x: u16) -> f64 {
        let x = x as f64 / ONE as f64;
        ((3.0 * x).exp() - 1.0) / (3.0f64.exp() - 1.0) * ONE as f64
    }

    #[test]
    fn linear_passes_through() {
        for x in [0, 1, 8192, 16384, ONE] {
            assert_eq!(Curve::Linear.apply(x), x);
        }
    }

    #[test]
    fn table_matches_the_exact_curve() {
        for (i, &entry) in LOG_TABLE.iter().enumerate() {
            let x = (i << FRACTION_BITS) as u16;
            assert!((entry as f64 - exact(x)).abs() <= 0.5, "entry {i}");
        }
        assert_eq!(LOG_TABLE[0], 0);
        assert_eq!(LOG_TABLE[SEGMENTS], ONE);
    }

    #[test]
    fn logarithmic_is_within_3_lsb_everywhere() {
        for x in 0..=ONE {
            let error = (LOGARITHMIC.apply(x) as f64 - exact(x)).abs();
            assert!(error < 3.0, "{x}: off by {error}");
        }
    }

    #[test]
    fn logarithmic_is_monotonic_and_maps_the_ends_exactly() {
        assert_eq!(LOGARITHMIC.apply(0), 0);
        assert_eq!(LOGARITHMIC.apply(ONE), ONE);
        let mut last = 0;
        for x in 0..=ONE {
            let y = LOGARITHMIC.apply(x);
            assert!(y >= last);
            last = y;
        }
    }

    #[test]
    fn logarithmic_spreads_the_bottom() {
        assert!(LOGARITHMIC.apply(ONE / 4) < ONE / 8);
        assert!(LOGARITHMIC.apply(ONE / 2) < ONE / 4);
    }
}
