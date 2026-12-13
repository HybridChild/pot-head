use crate::hysteresis::HysteresisState;

use crate::filters::{FilterState, NoiseFilter};

pub(crate) struct State<T, const W: usize = 0> {
    /// Hysteresis processing state
    pub hysteresis: HysteresisState<T>,

    /// Noise filter state, matching the configured filter
    pub filter: FilterState<W>,

    /// Last output value (for dead zones)
    pub last_output: T,

    /// Grab mode: whether pot has been grabbed
    #[cfg(feature = "grab-mode")]
    pub grabbed: bool,

    /// Grab mode: virtual parameter value (locked when not grabbed)
    #[cfg(feature = "grab-mode")]
    pub virtual_value: T,

    /// Grab mode: physical position after processing (before snap zones)
    #[cfg(feature = "grab-mode")]
    pub physical_position: T,

    /// Grab mode: last physical position (for PassThrough crossing detection)
    #[cfg(feature = "grab-mode")]
    pub last_physical: T,

    /// Grab mode: whether we've initialized last_physical (for PassThrough first read)
    #[cfg(feature = "grab-mode")]
    pub passthrough_initialized: bool,
}

impl<T, const W: usize> State<T, W>
where
    T: Default + Copy,
{
    /// Initial state for a pot using `filter`
    pub fn new(filter: &NoiseFilter) -> Self {
        Self {
            hysteresis: HysteresisState::default(),
            filter: FilterState::new(filter),
            last_output: T::default(),
            #[cfg(feature = "grab-mode")]
            grabbed: false,
            #[cfg(feature = "grab-mode")]
            virtual_value: T::default(),
            #[cfg(feature = "grab-mode")]
            physical_position: T::default(),
            #[cfg(feature = "grab-mode")]
            last_physical: T::default(),
            #[cfg(feature = "grab-mode")]
            passthrough_initialized: false,
        }
    }
}
