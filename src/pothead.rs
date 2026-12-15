use crate::config::Config;
use crate::range::{OutputType, ReadingType};
use crate::snap_zones::SnapZone;
use crate::state::State;

#[cfg(feature = "grab-mode")]
use crate::grab_mode::GrabMode;

/// One pot: a reference to its shared `Config` and its runtime state.
///
/// `TIn` is the reading type and `TOut` the output type, both matching the `Config`.
///
/// A `PotHead` can live in a `static`, since `new` is a `const fn`.
#[derive(Debug, Clone, Copy)]
pub struct PotHead<TIn: 'static, TOut: 'static + OutputType = TIn> {
    config: &'static Config<TIn, TOut>,
    state: State,
}

impl<TIn: ReadingType, TOut: OutputType> PotHead<TIn, TOut> {
    /// A pot in its initial state. The `Config` was validated when it was built, so this cannot fail.
    pub const fn new(config: &'static Config<TIn, TOut>) -> Self {
        Self {
            config,
            state: State::new(),
        }
    }

    /// The configuration this pot was created with.
    pub fn config(&self) -> &Config<TIn, TOut> {
        self.config
    }

    /// Run one reading through the pipeline and return the output if it changed.
    ///
    /// Returns `Some` on the first call and whenever the output differs from the previous call's, compared as `TOut`, so a coarse integer output reports only the steps it takes. Returns `None` while hysteresis, a dead zone or grab mode holds the output; [`output`](Self::output) reads it then.
    ///
    /// A reading outside the `Input` range is clamped. Never fails, allocates nothing, and costs one check per snap zone. A call whose output is unchanged skips the denormalize, so an `f32` output costs no floating point on it; a changed one denormalizes twice.
    pub fn process(&mut self, input: TIn) -> Option<TOut> {
        let normalized = input.normalize(&self.config.input);

        let curved = self.config.curve.apply(normalized);

        let hysteresis_applied = self
            .config
            .hysteresis
            .apply(curved, &mut self.state.hysteresis);

        // Capture physical position BEFORE snap zones and grab mode
        #[cfg(feature = "grab-mode")]
        {
            self.state.physical_position = hysteresis_applied;
        }

        let zone = self.snap_zone(hysteresis_applied);
        let snapped = zone.map_or(hysteresis_applied, |zone| {
            zone.apply(self.state.last_output)
        });

        // While grab mode waits, a dead zone holds the stored value itself, so grab mode
        // compares the knob's own value there. A snap zone's target counts as reached.
        #[cfg(feature = "grab-mode")]
        let output = {
            let reached = match zone {
                Some(zone) if zone.is_dead() => hysteresis_applied,
                _ => snapped,
            };
            self.apply_grab_mode(reached, snapped)
        };

        #[cfg(not(feature = "grab-mode"))]
        let output = snapped;

        let previous = core::mem::replace(&mut self.state.last_output, output);
        let first = !core::mem::replace(&mut self.state.has_output, true);
        if !first && output == previous {
            return None;
        }

        // Neighbouring Q15 levels can denormalize to the same integer, so compare as `TOut`.
        let value = TOut::denormalize(output, &self.config.output);
        if !first && value == TOut::denormalize(previous, &self.config.output) {
            return None;
        }
        Some(value)
    }

    /// The pot's current output: what the last [`process`](Self::process) call produced, whether or not it reported a change.
    ///
    /// While grab mode waits for a grab this is the stored parameter value. Before the first `process()` it is the `min` the `Output` range was built with.
    pub fn output(&self) -> TOut {
        TOut::denormalize(self.state.last_output, &self.config.output)
    }

    /// The snap zone `value` falls in. Zones are checked in order and the first match wins.
    fn snap_zone(&self, value: u16) -> Option<&'static SnapZone> {
        self.config
            .snap_zones
            .iter()
            .find(|zone| zone.contains(value))
    }

    /// Until `reached` grabs the parameter, holds its stored value, which is the last output; from then on returns `value`.
    #[cfg(feature = "grab-mode")]
    fn apply_grab_mode(&mut self, reached: u16, value: u16) -> u16 {
        let stored = self.state.last_output;
        match self.config.grab_mode {
            GrabMode::None => {
                // Direct control, no grab logic
                self.state.grabbed = true; // Always consider grabbed
            }

            GrabMode::Pickup => {
                // Check if pot crosses the stored value from below
                if !self.state.grabbed {
                    if reached < stored {
                        return stored;
                    }
                    self.state.grabbed = true;
                }
            }

            GrabMode::PassThrough => {
                if !self.state.grabbed {
                    // The first reading after a reset has no previous one, so it stands in
                    // for both and grabs only a pot resting on the virtual value.
                    let last = if self.state.passthrough_initialized {
                        self.state.last_physical
                    } else {
                        reached
                    };
                    self.state.passthrough_initialized = true;
                    self.state.last_physical = reached;

                    // Grab when the stored value lies between the last reading and this one,
                    // ends included: a strict test never grabs a pot that starts on the value.
                    let crossed = (last <= stored && stored <= reached)
                        || (reached <= stored && stored <= last);
                    if !crossed {
                        return stored;
                    }
                    self.state.grabbed = true;
                }
                self.state.last_physical = reached;
            }
        }
        value
    }

    /// Returns the current physical input position, in the same output space as `output()`.
    /// Useful for UI display when grab mode is active.
    ///
    /// This always reflects where the pot physically is (after normalize→curve→hysteresis),
    /// but BEFORE virtual modifications like snap zones and grab mode logic.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn physical_position(&self) -> TOut {
        TOut::denormalize(self.state.physical_position, &self.config.output)
    }

    /// Returns true if grab mode is active but not yet grabbed.
    /// When true, `physical_position() != output()`
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn is_waiting_for_grab(&self) -> bool {
        matches!(
            self.config.grab_mode,
            GrabMode::Pickup | GrabMode::PassThrough
        ) && !self.state.grabbed
    }

    /// Set the virtual parameter value (e.g., after preset change or automation).
    /// This unlocks grab mode, requiring the pot to be grabbed again.
    ///
    /// `value` is in the same output space as `output()`, and becomes the output at once: `output()` returns it, and `process()` reports no change until the knob grabs it and moves.
    ///
    /// This is all a preset load needs, on the active pot and on idle ones. When only switching which parameter a physical pot controls, use [`release`](Self::release), which keeps the stored value.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn set_virtual_value(&mut self, value: TOut) {
        self.state.last_output = value.normalize_output(&self.config.output);
        self.release();
    }

    /// Release the parameter from the knob, so the knob must reach its value again to grab it.
    ///
    /// Call this on the outgoing pot when switching which parameter the knob controls; the incoming pot needs no call, since it was released when it was last switched away from. The pot's output stays as the parameter's stored value: the last value the knob set if it was grabbed, and the value it was waiting for if it was not.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn release(&mut self) {
        self.state.grabbed = false;
        self.state.passthrough_initialized = false;
    }
}
