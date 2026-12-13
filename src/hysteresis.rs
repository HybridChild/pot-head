/// Schmitt trigger output state
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SchmittState {
    Low,
    High,
}

/// Hysteresis modes for noise reduction and oscillation prevention.
/// Operates on normalized values (0.0-1.0) in the processing pipeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HysteresisMode {
    /// No hysteresis applied
    None,

    /// Ignore changes smaller than threshold
    ChangeThreshold {
        /// Change, as a fraction of the output range, that the value must exceed to move the output.
        threshold: f32,
    },

    /// Separate rising/falling thresholds to prevent boundary oscillation.
    /// The output takes only the values `rising` and `falling`, so the pot acts as a two-level switch.
    SchmittTrigger {
        /// Normalized level at or above which the output switches to `rising`.
        rising: f32,
        /// Normalized level at or below which the output switches to `falling`. Must be below `rising`.
        falling: f32,
    },
}

/// State for hysteresis processing
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HysteresisState {
    pub last_output: f32,
    pub schmitt_state: SchmittState,
}

impl Default for HysteresisState {
    fn default() -> Self {
        Self {
            last_output: 0.0,
            schmitt_state: SchmittState::Low,
        }
    }
}

impl HysteresisMode {
    pub(crate) fn apply(&self, input: f32, state: &mut HysteresisState) -> f32 {
        match self {
            HysteresisMode::None => input,

            HysteresisMode::ChangeThreshold { threshold } => {
                // Calculate absolute difference between input and last output
                let diff = if input > state.last_output {
                    input - state.last_output
                } else {
                    state.last_output - input
                };

                // Only update if change exceeds threshold
                let output = if diff > *threshold {
                    input
                } else {
                    state.last_output
                };

                state.last_output = output;
                output
            }

            HysteresisMode::SchmittTrigger { rising, falling } => {
                // Update state based on thresholds
                if input >= *rising {
                    state.schmitt_state = SchmittState::High;
                } else if input <= *falling {
                    state.schmitt_state = SchmittState::Low;
                }

                // Output depends on current state
                let output = match state.schmitt_state {
                    SchmittState::High => *rising,
                    SchmittState::Low => *falling,
                };

                state.last_output = output;
                output
            }
        }
    }

    /// Check the mode's own parameters: a Schmitt trigger needs `rising` above `falling`. `Config::validate` runs this check.
    pub(crate) fn validate(&self) -> Result<(), &'static str> {
        match self {
            HysteresisMode::None => Ok(()),

            HysteresisMode::ChangeThreshold { .. } => Ok(()),

            HysteresisMode::SchmittTrigger { rising, falling } => {
                if rising <= falling {
                    Err("Schmitt trigger: rising threshold must be greater than falling threshold")
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Values are multiples of 1/64, exact in f32, so threshold comparisons are exact.

    #[test]
    fn test_none_passes_through() {
        let mode = HysteresisMode::None;
        let mut state = HysteresisState::default();

        assert_eq!(mode.apply(0.25, &mut state), 0.25);
        assert_eq!(mode.apply(0.5, &mut state), 0.5);
        assert_eq!(mode.apply(0.125, &mut state), 0.125);
    }

    #[test]
    fn test_change_threshold_ignores_small_changes() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 0.125 };
        let mut state = HysteresisState {
            last_output: 0.5,
            schmitt_state: SchmittState::Low,
        };

        // Small changes should be ignored
        assert_eq!(mode.apply(0.5625, &mut state), 0.5);
        assert_eq!(mode.apply(0.4375, &mut state), 0.5);
        assert_eq!(mode.apply(0.609375, &mut state), 0.5);

        // Large change should update
        assert_eq!(mode.apply(0.640625, &mut state), 0.640625);
        assert_eq!(state.last_output, 0.640625);

        // Small changes from new value should be ignored
        assert_eq!(mode.apply(0.703125, &mut state), 0.640625);
        assert_eq!(mode.apply(0.578125, &mut state), 0.640625);

        // Large change downward should update
        assert_eq!(mode.apply(0.5, &mut state), 0.5);
        assert_eq!(state.last_output, 0.5);
    }

    #[test]
    fn test_change_threshold_exact_boundary() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 0.125 };
        let mut state = HysteresisState {
            last_output: 0.5,
            schmitt_state: SchmittState::Low,
        };

        // Exactly at threshold should NOT trigger (need to EXCEED threshold)
        assert_eq!(mode.apply(0.625, &mut state), 0.5);
        assert_eq!(mode.apply(0.375, &mut state), 0.5);

        // Just beyond threshold should trigger
        assert_eq!(mode.apply(0.640625, &mut state), 0.640625);
    }

    #[test]
    fn test_schmitt_trigger_basic() {
        let mode = HysteresisMode::SchmittTrigger {
            rising: 0.75,
            falling: 0.25,
        };
        let mut state = HysteresisState {
            last_output: 0.25,
            schmitt_state: SchmittState::Low,
        };

        // Below rising threshold - should stay low
        assert_eq!(mode.apply(0.5, &mut state), 0.25);
        assert_eq!(state.schmitt_state, SchmittState::Low);

        // At rising threshold - should switch high
        assert_eq!(mode.apply(0.75, &mut state), 0.75);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Above falling threshold but below rising - should stay high
        assert_eq!(mode.apply(0.375, &mut state), 0.75);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // At falling threshold - should switch low
        assert_eq!(mode.apply(0.25, &mut state), 0.25);
        assert_eq!(state.schmitt_state, SchmittState::Low);
    }

    #[test]
    fn test_schmitt_trigger_prevents_oscillation() {
        let mode = HysteresisMode::SchmittTrigger {
            rising: 0.75,
            falling: 0.25,
        };
        let mut state = HysteresisState {
            last_output: 0.25,
            schmitt_state: SchmittState::Low,
        };

        // Input oscillating around 0.5 - output should remain stable
        assert_eq!(mode.apply(0.5625, &mut state), 0.25); // Start low
        assert_eq!(mode.apply(0.6875, &mut state), 0.25); // Still low
        assert_eq!(mode.apply(0.3125, &mut state), 0.25); // Still low
        assert_eq!(mode.apply(0.625, &mut state), 0.25); // Still low
        assert_eq!(state.schmitt_state, SchmittState::Low);

        // Only switches when crossing rising threshold
        assert_eq!(mode.apply(0.75, &mut state), 0.75);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Now oscillating stays high
        assert_eq!(mode.apply(0.5625, &mut state), 0.75);
        assert_eq!(mode.apply(0.6875, &mut state), 0.75);
        assert_eq!(mode.apply(0.3125, &mut state), 0.75);
        assert_eq!(mode.apply(0.625, &mut state), 0.75);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Only switches when crossing falling threshold
        assert_eq!(mode.apply(0.25, &mut state), 0.25);
        assert_eq!(state.schmitt_state, SchmittState::Low);
    }

    #[test]
    fn test_schmitt_validation() {
        let valid = HysteresisMode::SchmittTrigger {
            rising: 0.75,
            falling: 0.25,
        };
        assert!(valid.validate().is_ok());

        let invalid = HysteresisMode::SchmittTrigger {
            rising: 0.25,
            falling: 0.75,
        };
        assert!(invalid.validate().is_err());

        let invalid_equal = HysteresisMode::SchmittTrigger {
            rising: 0.5,
            falling: 0.5,
        };
        assert!(invalid_equal.validate().is_err());
    }

    #[test]
    fn test_none_validation() {
        assert!(HysteresisMode::None.validate().is_ok());
    }

    #[test]
    fn test_change_threshold_validation() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 0.125 };
        assert!(mode.validate().is_ok());
    }
}
