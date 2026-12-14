//! Hysteresis, applied to the Q15 value after the curve.

/// The configured hysteresis, with thresholds in Q15.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Hysteresis {
    /// The value passes through.
    None,
    /// The output moves only when the value differs from it by more than `threshold`.
    ChangeThreshold { threshold: u16 },
    /// The output is `rising` from when the value reaches `rising` until it falls to `falling`, and `falling` otherwise.
    SchmittTrigger { rising: u16, falling: u16 },
}

/// Runtime state of the hysteresis stage.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct HysteresisState {
    pub last_output: u16,
    pub high: bool,
}

impl Hysteresis {
    pub(crate) fn apply(self, input: u16, state: &mut HysteresisState) -> u16 {
        let output = match self {
            Hysteresis::None => return input,

            Hysteresis::ChangeThreshold { threshold } => {
                if input.abs_diff(state.last_output) > threshold {
                    input
                } else {
                    state.last_output
                }
            }

            Hysteresis::SchmittTrigger { rising, falling } => {
                if input >= rising {
                    state.high = true;
                } else if input <= falling {
                    state.high = false;
                }
                if state.high { rising } else { falling }
            }
        };
        state.last_output = output;
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn q(sixty_fourths: u16) -> u16 {
        sixty_fourths * 512
    }

    #[test]
    fn none_passes_through() {
        let mut state = HysteresisState::default();
        for x in [q(16), q(32), q(8)] {
            assert_eq!(Hysteresis::None.apply(x, &mut state), x);
        }
    }

    #[test]
    fn change_threshold_ignores_small_changes() {
        let mode = Hysteresis::ChangeThreshold { threshold: q(8) };
        let mut state = HysteresisState {
            last_output: q(32),
            high: false,
        };

        assert_eq!(mode.apply(q(36), &mut state), q(32));
        assert_eq!(mode.apply(q(28), &mut state), q(32));

        assert_eq!(mode.apply(q(41), &mut state), q(41));
        assert_eq!(state.last_output, q(41));

        assert_eq!(mode.apply(q(45), &mut state), q(41));
        assert_eq!(mode.apply(q(32), &mut state), q(32));
    }

    #[test]
    fn change_threshold_must_be_exceeded() {
        let mode = Hysteresis::ChangeThreshold { threshold: q(8) };
        let mut state = HysteresisState {
            last_output: q(32),
            high: false,
        };

        assert_eq!(mode.apply(q(40), &mut state), q(32));
        assert_eq!(mode.apply(q(24), &mut state), q(32));
        assert_eq!(mode.apply(q(40) + 1, &mut state), q(40) + 1);
    }

    #[test]
    fn schmitt_trigger_switches_only_at_its_thresholds() {
        let mode = Hysteresis::SchmittTrigger {
            rising: q(48),
            falling: q(16),
        };
        let mut state = HysteresisState::default();

        for x in [q(36), q(44), q(20), q(40)] {
            assert_eq!(mode.apply(x, &mut state), q(16));
        }
        assert_eq!(mode.apply(q(48), &mut state), q(48));
        for x in [q(36), q(44), q(20), q(40)] {
            assert_eq!(mode.apply(x, &mut state), q(48));
        }
        assert_eq!(mode.apply(q(16), &mut state), q(16));
    }
}
