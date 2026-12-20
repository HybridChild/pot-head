//! The change threshold, applied to the normalized Q15 value before the curve.

use crate::fixed::ONE;

/// Whether `input` moves the knob from `position`, where it last moved the output: the two differ by more than `threshold`, or they differ at all and `input` is an end of the range. A threshold of 0 passes every change through.
///
/// Without the exception for the ends, a slow sweep would stop short of them by up to `threshold`. Noise at an end is still held, since leaving it takes a change above `threshold`.
pub(crate) fn moves(threshold: u16, input: u16, position: u16) -> bool {
    input != position && (input.abs_diff(position) > threshold || input == 0 || input == ONE)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn q(sixty_fourths: u16) -> u16 {
        sixty_fourths * 512
    }

    #[test]
    fn zero_passes_every_change_through() {
        assert!(moves(0, q(16) + 1, q(16)));
        assert!(moves(0, q(16), q(16) + 1));
        assert!(!moves(0, q(16), q(16)));
    }

    #[test]
    fn must_be_exceeded() {
        assert!(!moves(q(8), q(36), q(32)));
        assert!(!moves(q(8), q(28), q(32)));

        assert!(!moves(q(8), q(40), q(32)));
        assert!(!moves(q(8), q(24), q(32)));

        assert!(moves(q(8), q(40) + 1, q(32)));
        assert!(moves(q(8), q(24) - 1, q(32)));
    }

    #[test]
    fn the_ends_always_pass() {
        assert!(moves(q(8), ONE, ONE - 1));
        assert!(!moves(q(8), ONE - 1, ONE));
        assert!(!moves(q(8), ONE - q(8), ONE));

        assert!(moves(q(8), 0, 1));
        assert!(!moves(q(8), 1, 0));
        assert!(!moves(q(8), q(8), 0));
    }

    #[test]
    fn a_knob_resting_at_an_end_does_not_move() {
        assert!(!moves(q(8), 0, 0));
        assert!(!moves(q(8), ONE, ONE));
    }
}
