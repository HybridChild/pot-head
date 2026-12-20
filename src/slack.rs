//! The slack, applied to the normalized Q15 value before the curve.

use crate::fixed::ONE;

/// Where `input` takes the knob's position from `position`: `input` itself at an end of the range, `position` while that is an end and `input` is within the whole slack of it, and otherwise the nearest value at most `half_slack` from `input`. The position trails the knob like a gear with play: it stays while the knob moves within the slack, and moves along once the play is taken up. With a slack of 0 it is always `input`.
///
/// Without the exception for the ends, the position would stop `half_slack` short of them. A reading at an end puts the position at the edge of the noise rather than inside it, so leaving an end takes the whole slack: half of it would let a knob that rests just short of the end chatter on and off it.
pub(crate) fn follow(half_slack: u16, input: u16, position: u16) -> u16 {
    if input == 0 || input == ONE {
        return input;
    }
    // Cannot overflow: `half_slack` is at most 0.5.
    let slack = 2 * half_slack;
    if (position == 0 && input <= slack) || (position == ONE && input >= ONE - slack) {
        return position;
    }
    // Cannot overflow: `input` is below 1.0 and `half_slack` at most 0.5.
    position
        .max(input.saturating_sub(half_slack))
        .min(input + half_slack)
}

/// Convert a fraction in 0.0..=1.0 to Q15, rounding to nearest. Callers validate the range first.
pub(crate) const fn from_fraction(x: f32) -> u16 {
    debug_assert!(x >= 0.0 && x <= 1.0);
    (x * ONE as f32 + 0.5) as u16
}

/// Whether `x` is a fraction in 0.0..=1.0. False for NaN.
pub(crate) const fn is_fraction(x: f32) -> bool {
    x >= 0.0 && x <= 1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn q(sixty_fourths: u16) -> u16 {
        sixty_fourths * 512
    }

    #[test]
    fn zero_passes_every_change_through() {
        assert_eq!(follow(0, q(16) + 1, q(16)), q(16) + 1);
        assert_eq!(follow(0, q(16), q(16) + 1), q(16));
        assert_eq!(follow(0, q(16), q(16)), q(16));
    }

    #[test]
    fn stays_within_half_the_slack() {
        for input in [q(24), q(28), q(32), q(36), q(40)] {
            assert_eq!(follow(q(8), input, q(32)), q(32));
        }
    }

    #[test]
    fn trails_by_half_the_slack() {
        assert_eq!(follow(q(8), q(40) + 1, q(32)), q(32) + 1);
        assert_eq!(follow(q(8), q(24) - 1, q(32)), q(32) - 1);

        assert_eq!(follow(q(8), q(60), q(32)), q(52));
        assert_eq!(follow(q(8), q(4), q(32)), q(12));
    }

    #[test]
    fn turning_back_takes_up_the_whole_slack() {
        let turned_up = follow(q(8), q(40), 0);
        assert_eq!(turned_up, q(32));
        assert_eq!(follow(q(8), q(24), turned_up), turned_up);
        assert_eq!(follow(q(8), q(24) - 1, turned_up), turned_up - 1);
    }

    #[test]
    fn reaches_the_ends() {
        assert_eq!(follow(q(8), ONE, q(32)), ONE);
        assert_eq!(follow(q(8), ONE, ONE - 1), ONE);
        assert_eq!(follow(q(8), ONE - 1, ONE), ONE);
        assert_eq!(follow(q(8), ONE - q(8), ONE), ONE);

        assert_eq!(follow(q(8), 0, q(32)), 0);
        assert_eq!(follow(q(8), 0, 1), 0);
        assert_eq!(follow(q(8), 1, 0), 0);
        assert_eq!(follow(q(8), q(8), 0), 0);
    }

    #[test]
    fn leaving_an_end_takes_the_whole_slack() {
        assert_eq!(follow(q(8), ONE - q(16), ONE), ONE);
        assert_eq!(follow(q(8), ONE - q(16) - 1, ONE), ONE - q(8) - 1);

        assert_eq!(follow(q(8), q(16), 0), 0);
        assert_eq!(follow(q(8), q(16) + 1, 0), q(8) + 1);
    }

    #[test]
    fn the_widest_slack_does_not_overflow() {
        assert_eq!(follow(ONE / 2, ONE - 1, ONE), ONE);
        assert_eq!(follow(ONE / 2, 1, 0), 0);
        assert_eq!(follow(ONE / 2, ONE - 1, 1), ONE / 2 - 1);
        assert_eq!(follow(ONE / 2, 1, ONE - 1), ONE / 2 + 1);
    }

    #[test]
    fn converts_the_ends_exactly() {
        assert_eq!(from_fraction(0.0), 0);
        assert_eq!(from_fraction(1.0), ONE);
        assert_eq!(from_fraction(0.5), ONE / 2);
    }

    #[test]
    fn rounds_to_nearest() {
        // 0.3 · 32768 = 9830.4
        assert_eq!(from_fraction(0.3), 9830);
        // 0.01 · 32768 = 327.68
        assert_eq!(from_fraction(0.01), 328);
    }

    #[test]
    fn rejects_nan_and_out_of_range() {
        assert!(!is_fraction(f32::NAN));
        assert!(!is_fraction(-0.01));
        assert!(!is_fraction(1.01));
        assert!(is_fraction(0.0));
        assert!(is_fraction(1.0));
    }
}
