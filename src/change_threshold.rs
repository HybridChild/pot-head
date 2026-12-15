//! The change threshold, applied to the Q15 value after the curve.

/// Returns `held`, after moving it to `input` if the two differ by more than `threshold`. A threshold of 0 passes every change through.
pub(crate) fn apply(threshold: u16, input: u16, held: &mut u16) -> u16 {
    if input.abs_diff(*held) > threshold {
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
}
