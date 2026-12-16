use crate::change_threshold;
use crate::config::Config;
use crate::grab_mode::GrabMode;
use crate::range::{OutputType, ReadingType};
use crate::snap_zones::SnapZone;
use crate::state::State;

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
    /// Returns `Some` on the first call and whenever the output differs from the previous call's, compared as `TOut`, so a coarse integer output reports only the steps it takes. Returns `None` while the change threshold, a dead zone or grab mode holds the output; [`output`](Self::output) reads it then.
    ///
    /// A reading outside the `Input` range is clamped. Never fails, allocates nothing, and costs one check per snap zone. A call whose output is unchanged skips the denormalize, so an `f32` output costs no floating point on it; a changed one denormalizes twice.
    pub fn process(&mut self, input: TIn) -> Option<TOut> {
        let normalized = input.normalize(&self.config.input);

        let curved = self.config.curve.apply(normalized);

        let held =
            change_threshold::apply(self.config.change_threshold, curved, &mut self.state.held);

        let zone = self.snap_zone(held);
        let snapped = zone.map_or(held, |zone| zone.apply(self.state.last_output));

        // While grab mode waits, a dead zone holds the virtual value itself, so grab mode
        // compares the knob's own value there. A snap zone's target counts as reached.
        let reached = match zone {
            Some(zone) if zone.is_dead() => held,
            _ => snapped,
        };
        let output = self.apply_grab_mode(reached, snapped);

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
    /// While grab mode waits for a grab this is the virtual value. Before the first `process()` it is the `min` the `Output` range was built with.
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

    /// While the knob has yet to grab the parameter, holds the virtual value, which is the last output. Returns `value` from the call in which `reached` grabs it.
    fn apply_grab_mode(&mut self, reached: u16, value: u16) -> u16 {
        let virtual_value = self.state.last_output;
        match self.config.grab_mode {
            GrabMode::None => {
                self.state.grabbed = true;
            }

            GrabMode::Pickup => {
                if !self.state.grabbed {
                    // The first reading after a release has no previous one, so it stands in
                    // for both and grabs only a pot resting on the virtual value.
                    let last = if self.state.has_last_physical {
                        self.state.last_physical
                    } else {
                        reached
                    };
                    self.state.has_last_physical = true;
                    self.state.last_physical = reached;

                    // Grab when the virtual value lies between the last reading and this one,
                    // ends included: a strict test never grabs a pot that starts on the value.
                    let crossed = (last <= virtual_value && virtual_value <= reached)
                        || (reached <= virtual_value && virtual_value <= last);
                    if !crossed {
                        return virtual_value;
                    }
                    self.state.grabbed = true;
                }
                self.state.last_physical = reached;
            }
        }
        value
    }

    /// Where the knob is, in the same output space as [`output`](Self::output): the value after the curve and the change threshold, before snap zones and grab mode.
    ///
    /// For a display that shows the knob beside the virtual value while grab mode waits.
    pub fn physical_position(&self) -> TOut {
        TOut::denormalize(self.state.held, &self.config.output)
    }

    /// Whether grab mode is holding the parameter's virtual value until the knob reaches it. Always false with grab mode off.
    pub fn is_waiting_for_grab(&self) -> bool {
        self.config.grab_mode == GrabMode::Pickup && !self.state.grabbed
    }

    /// Set the parameter's virtual value, such as after a preset load or automation, and release it from the knob.
    ///
    /// `value` is in the same output space as [`output`](Self::output) and becomes the output at once, so `process()` does not report it as a change. A pot's first `process()` call reports its output whatever it is.
    ///
    /// This is all a preset load needs, on the active pot and on idle ones. When only switching which parameter a physical pot controls, use [`release`](Self::release), which keeps the virtual value.
    pub fn set_virtual_value(&mut self, value: TOut) {
        self.state.last_output = value.normalize_output(&self.config.output);
        self.release();
    }

    /// Release the parameter from the knob, so the knob must reach its value again to grab it.
    ///
    /// Call this on the outgoing pot when switching which parameter the knob controls; the incoming pot needs no call, since it was released when it was last switched away from. The pot's output stays as the parameter's virtual value: the last value the knob set if it was grabbed, and the value it was waiting for if it was not.
    pub fn release(&mut self) {
        self.state.grabbed = false;
        self.state.has_last_physical = false;
    }
}
