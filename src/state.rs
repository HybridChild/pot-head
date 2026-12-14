use crate::filters::{Filter, FilterState};
use crate::hysteresis::HysteresisState;

/// A pot's runtime state. Every value is in Q15.
#[derive(Debug, Clone, Copy)]
pub(crate) struct State<const W: usize> {
    pub hysteresis: HysteresisState,
    pub filter: FilterState<W>,

    /// The last output, which a dead zone holds.
    pub last_output: u16,

    /// Grab mode: whether the knob controls the parameter.
    #[cfg(feature = "grab-mode")]
    pub grabbed: bool,

    /// Grab mode: the parameter value, held until the knob grabs it.
    #[cfg(feature = "grab-mode")]
    pub virtual_value: u16,

    /// Grab mode: the knob after hysteresis, before snap zones.
    #[cfg(feature = "grab-mode")]
    pub physical_position: u16,

    /// Grab mode: the previous physical position, for `PassThrough` crossing detection.
    #[cfg(feature = "grab-mode")]
    pub last_physical: u16,

    /// Grab mode: whether `last_physical` holds a reading since the last reset.
    #[cfg(feature = "grab-mode")]
    pub passthrough_initialized: bool,
}

impl<const W: usize> State<W> {
    /// The initial state for a pot using `filter`.
    pub const fn new(filter: Filter) -> Self {
        Self {
            hysteresis: HysteresisState {
                last_output: 0,
                high: false,
            },
            filter: FilterState::new(filter),
            last_output: 0,
            #[cfg(feature = "grab-mode")]
            grabbed: false,
            #[cfg(feature = "grab-mode")]
            virtual_value: 0,
            #[cfg(feature = "grab-mode")]
            physical_position: 0,
            #[cfg(feature = "grab-mode")]
            last_physical: 0,
            #[cfg(feature = "grab-mode")]
            passthrough_initialized: false,
        }
    }
}
