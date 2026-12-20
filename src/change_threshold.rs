//! The change threshold, applied to the normalized Q15 value before the curve.

use crate::fixed::ONE;

/// Returns `held`, after moving it to `input` if the two differ by more than `threshold` or `input` is an end of the range. A threshold of 0 passes every change through.
///
/// Without the exception for the ends, a slow sweep would stop short of them by up to `threshold`. Noise at an end is still held, since leaving it takes a change above `threshold`.
pub(crate) fn apply(threshold: u16, input: u16, held: &mut u16) -> u16 {
    if input.abs_diff(*held) > threshold || input == 0 || input == ONE {
        *held = input;
    }
    *held
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn q(sixty_fourths: u16) -> u16 {
        sixty_fourths * 512
    }

    #[test]
    fn zero_passes_every_change_through() {
        let mut held = 0;
        for x in [q(16), q(16) + 1, q(16), q(8), 0] {
            assert_eq!(apply(0, x, &mut held), x);
            assert_eq!(held, x);
        }
    }

    #[test]
    fn ignores_small_changes() {
        let mut held = q(32);

        assert_eq!(apply(q(8), q(36), &mut held), q(32));
        assert_eq!(apply(q(8), q(28), &mut held), q(32));

        assert_eq!(apply(q(8), q(41), &mut held), q(41));
        assert_eq!(held, q(41));

        assert_eq!(apply(q(8), q(45), &mut held), q(41));
        assert_eq!(apply(q(8), q(32), &mut held), q(32));
    }

    #[test]
    fn must_be_exceeded() {
        let mut held = q(32);

        assert_eq!(apply(q(8), q(40), &mut held), q(32));
        assert_eq!(apply(q(8), q(24), &mut held), q(32));
        assert_eq!(apply(q(8), q(40) + 1, &mut held), q(40) + 1);
    }
    #[test]
    fn the_ends_always_pass() {
        let mut held = ONE - 1;
        assert_eq!(apply(q(8), ONE, &mut held), ONE);
        assert_eq!(apply(q(8), ONE - 1, &mut held), ONE);
        assert_eq!(apply(q(8), ONE - q(8), &mut held), ONE);

        let mut held = 1;
        assert_eq!(apply(q(8), 0, &mut held), 0);
        assert_eq!(apply(q(8), 1, &mut held), 0);
        assert_eq!(apply(q(8), q(8), &mut held), 0);
    }
}
