use core::marker::PhantomData;

/// Schmitt trigger output state
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SchmittState {
    Low,
    High,
}

/// Hysteresis modes for noise reduction and oscillation prevention.
/// Operates on normalized values (0.0-1.0) in the processing pipeline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HysteresisMode<T> {
    /// No hysteresis applied
    None(PhantomData<T>),

    /// Ignore changes smaller than threshold
    ChangeThreshold { threshold: T },

    /// Separate rising/falling thresholds to prevent boundary oscillation
    SchmittTrigger { rising: T, falling: T },
}

/// State for hysteresis processing.
/// Type parameter T matches the normalized value type (typically f32).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HysteresisState<T> {
    pub last_output: T,
    pub schmitt_state: SchmittState,
}

impl<T> Default for HysteresisState<T>
where
    T: Default,
{
    fn default() -> Self {
        Self {
            last_output: T::default(),
            schmitt_state: SchmittState::Low,
        }
    }
}

impl<T> HysteresisMode<T> {
    pub const fn none() -> Self {
        HysteresisMode::None(PhantomData)
    }
}

impl<T> HysteresisMode<T>
where
    T: Copy + PartialOrd + core::ops::Sub<Output = T> + core::ops::Add<Output = T>,
{
    pub(crate) fn apply(&self, input: T, state: &mut HysteresisState<T>) -> T {
        match self {
            HysteresisMode::None(_) => input,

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

    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            HysteresisMode::None(_) => Ok(()),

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

    #[test]
    fn test_none_passes_through() {
        let mode: HysteresisMode<i32> = HysteresisMode::None(PhantomData);
        let mut state = HysteresisState::default();

        assert_eq!(mode.apply(100, &mut state), 100);
        assert_eq!(mode.apply(200, &mut state), 200);
        assert_eq!(mode.apply(50, &mut state), 50);
    }

    #[test]
    fn test_change_threshold_ignores_small_changes() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 10 };
        let mut state = HysteresisState {
            last_output: 100,
            schmitt_state: SchmittState::Low,
        };

        // Small changes should be ignored
        assert_eq!(mode.apply(105, &mut state), 100);
        assert_eq!(mode.apply(95, &mut state), 100);
        assert_eq!(mode.apply(109, &mut state), 100);

        // Large change should update
        assert_eq!(mode.apply(111, &mut state), 111);
        assert_eq!(state.last_output, 111);

        // Small changes from new value should be ignored
        assert_eq!(mode.apply(115, &mut state), 111);
        assert_eq!(mode.apply(107, &mut state), 111);

        // Large change downward should update
        assert_eq!(mode.apply(100, &mut state), 100);
        assert_eq!(state.last_output, 100);
    }

    #[test]
    fn test_change_threshold_exact_boundary() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 10 };
        let mut state = HysteresisState {
            last_output: 100,
            schmitt_state: SchmittState::Low,
        };

        // Exactly at threshold should NOT trigger (need to EXCEED threshold)
        assert_eq!(mode.apply(110, &mut state), 100);
        assert_eq!(mode.apply(90, &mut state), 100);

        // Just beyond threshold should trigger
        assert_eq!(mode.apply(111, &mut state), 111);
    }

    #[test]
    fn test_schmitt_trigger_basic() {
        let mode = HysteresisMode::SchmittTrigger {
            rising: 2050,
            falling: 2045,
        };
        let mut state = HysteresisState {
            last_output: 2045,
            schmitt_state: SchmittState::Low,
        };

        // Below rising threshold - should stay low
        assert_eq!(mode.apply(2048, &mut state), 2045);
        assert_eq!(state.schmitt_state, SchmittState::Low);

        // At rising threshold - should switch high
        assert_eq!(mode.apply(2050, &mut state), 2050);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Above falling threshold but below rising - should stay high
        assert_eq!(mode.apply(2047, &mut state), 2050);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // At falling threshold - should switch low
        assert_eq!(mode.apply(2045, &mut state), 2045);
        assert_eq!(state.schmitt_state, SchmittState::Low);
    }

    #[test]
    fn test_schmitt_trigger_prevents_oscillation() {
        let mode = HysteresisMode::SchmittTrigger {
            rising: 100,
            falling: 90,
        };
        let mut state = HysteresisState {
            last_output: 90,
            schmitt_state: SchmittState::Low,
        };

        // Input oscillating around 95 - output should remain stable
        assert_eq!(mode.apply(96, &mut state), 90); // Start low
        assert_eq!(mode.apply(98, &mut state), 90); // Still low
        assert_eq!(mode.apply(92, &mut state), 90); // Still low
        assert_eq!(mode.apply(97, &mut state), 90); // Still low
        assert_eq!(state.schmitt_state, SchmittState::Low);

        // Only switches when crossing rising threshold
        assert_eq!(mode.apply(100, &mut state), 100);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Now oscillating stays high
        assert_eq!(mode.apply(96, &mut state), 100);
        assert_eq!(mode.apply(98, &mut state), 100);
        assert_eq!(mode.apply(92, &mut state), 100);
        assert_eq!(mode.apply(97, &mut state), 100);
        assert_eq!(state.schmitt_state, SchmittState::High);

        // Only switches when crossing falling threshold
        assert_eq!(mode.apply(90, &mut state), 90);
        assert_eq!(state.schmitt_state, SchmittState::Low);
    }

    #[test]
    fn test_schmitt_validation() {
        let valid = HysteresisMode::SchmittTrigger {
            rising: 100,
            falling: 90,
        };
        assert!(valid.validate().is_ok());

        let invalid = HysteresisMode::SchmittTrigger {
            rising: 90,
            falling: 100,
        };
        assert!(invalid.validate().is_err());

        let invalid_equal = HysteresisMode::SchmittTrigger {
            rising: 100,
            falling: 100,
        };
        assert!(invalid_equal.validate().is_err());
    }

    #[test]
    fn test_none_validation() {
        let mode: HysteresisMode<i32> = HysteresisMode::None(PhantomData);
        assert!(mode.validate().is_ok());
    }

    #[test]
    fn test_change_threshold_validation() {
        let mode = HysteresisMode::ChangeThreshold { threshold: 10 };
        assert!(mode.validate().is_ok());
    }
}
