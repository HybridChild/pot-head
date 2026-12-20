use crate::change_threshold;
use crate::config::Config;
use crate::range::OutputType;

/// One pot: a reference to its shared `Config` and its runtime state.
///
/// `TOut` is the output type, matching the `Config`.
///
/// A `PotHead` can live in a `static`, since `new` is a `const fn`.
///
/// Not `Copy`: `let mut pot = pots[0]` would compile and process readings on a copy, leaving the pot in the array unchanged.
#[derive(Debug, Clone)]
pub struct PotHead<TOut: 'static + OutputType> {
    config: &'static Config<TOut>,
    state: State<TOut>,
}

impl<TOut: OutputType> PotHead<TOut> {
    /// A pot in its initial state. The `Config` was validated when it was built, so this cannot fail.
    ///
    /// The knob controls the output from the first reading, until [`release`](Self::release) or [`set_output`](Self::set_output) is called. That reading is taken as it is, whatever the change threshold.
    pub const fn new(config: &'static Config<TOut>) -> Self {
        Self {
            config,
            state: State::new(config.output.min()),
        }
    }

    /// Run one reading through the pipeline and return the output if it changed.
    ///
    /// Returns `Some` whenever the output changed, and for a new pot's first reading whatever its output. Outputs are compared as `TOut`, so a coarse integer output reports only the steps it takes. Returns `None` while the change threshold or grabbing holds the output; [`output`](Self::output) reads it then.
    ///
    /// `reading` is in the units of the `Input` range, in any type that converts to `i32` without loss, such as `u16`. A reading outside the range is clamped. Never fails, allocates nothing, and costs one check per snap zone. An `f32` output costs floating point only on a call in which the knob moved past the change threshold, on the pot's first one and on the first one after a release: one conversion to `f32`, a subtraction per snap zone checked, and a comparison with the last output.
    pub fn process(&mut self, reading: impl Into<i32>) -> Option<TOut> {
        let normalized = self.config.input.normalize(reading.into());

        let new = self.state.grab == Grab::New;
        // Before the first reading there is no position for the change threshold to measure from.
        if !self.state.has_reading()
            || change_threshold::moves(
                self.config.change_threshold,
                normalized,
                self.state.position,
            )
        {
            self.state.position = normalized;
        } else if self.state.grab != Grab::Released {
            // The same position gives the same output, unless a release since the last call lets the knob grab where it rests.
            return None;
        }

        let curved = self.config.curve.apply(self.state.position);

        let value = TOut::denormalize(curved, &self.config.output);

        let snapped = self.apply_snap_zones(value);

        let output = self.apply_grabbing(snapped);

        let previous = core::mem::replace(&mut self.state.output, output);
        (new || output != previous).then_some(output)
    }

    /// The pot's current output: what the last [`process`](Self::process) call produced, whether or not it reported a change.
    ///
    /// While the pot waits for a grab this is the held output. Before the first `process()` it is the `min` the `Output` range was built with.
    pub fn output(&self) -> TOut {
        self.state.output
    }

    /// The target of the snap zone `value` falls in, or `value` outside every zone. Zones are checked in order and the first match wins.
    fn apply_snap_zones(&self, value: TOut) -> TOut {
        self.config
            .snap_zones
            .iter()
            .find(|zone| zone.contains(value))
            .map_or(value, |zone| zone.target)
    }

    /// While the knob has yet to grab the parameter, holds the last output. Returns `value` from the call in which it grabs the parameter, which on a new pot is the first.
    fn apply_grabbing(&mut self, value: TOut) -> TOut {
        if matches!(self.state.grab, Grab::New | Grab::Grabbed) {
            self.state.grab = Grab::Grabbed;
            return value;
        }

        let held_output = self.state.output;
        // Resting on the value grabs too: a pot that starts on it may never cross it.
        let resting = value.rests_on(held_output, &self.config.output);
        let below = value < held_output;
        self.state.grab = match self.state.grab {
            _ if resting => Grab::Grabbed,
            Grab::Below if !below => Grab::Grabbed,
            Grab::Above if below => Grab::Grabbed,
            _ if below => Grab::Below,
            _ => Grab::Above,
        };

        if self.state.grab == Grab::Grabbed {
            value
        } else {
            held_output
        }
    }

    /// Where the knob is, in the same output space as [`output`](Self::output): the value after the change threshold and the curve, before snap zones and grabbing.
    ///
    /// For a display that shows the knob beside the held output while the pot waits for a grab.
    pub fn physical_position(&self) -> TOut {
        TOut::denormalize(
            self.config.curve.apply(self.state.position),
            &self.config.output,
        )
    }

    /// Whether the pot is holding its output until the knob reaches it: true from a [`release`](Self::release) or [`set_output`](Self::set_output) until the knob grabs the parameter, and false on a new pot.
    pub fn is_waiting_for_grab(&self) -> bool {
        !matches!(self.state.grab, Grab::New | Grab::Grabbed)
    }

    /// Set the pot's output, such as after a preset load or automation, and [`release`](Self::release) the parameter from the knob.
    ///
    /// `value` is in the same output space as [`output`](Self::output) and becomes the output at once, so `process()` does not report it as a change.
    ///
    /// `value` is clamped to the `Output` range, and `output()` returns it exactly. NaN sets the `min` the range was built with.
    ///
    /// The pot holds `value` until the knob grabs it, by crossing it from either side or resting on it. An `f32` output rests on `value` within 1/65536 of the range, so `process()` can report a change that small when the knob grabs it.
    ///
    /// This is all a preset load needs, on the active pot and on idle ones. Where one knob controls several parameters, call it on each idle pot at startup too, with the parameter's initial value: a new pot follows the knob, so its parameter would jump there when the pot becomes active. When only switching which parameter a physical pot controls, use [`release`](Self::release), which keeps the output.
    pub fn set_output(&mut self, value: TOut) {
        self.state.output = value.clamp_to_range(&self.config.output);
        self.state.grab = if self.state.has_reading() {
            Grab::Released
        } else {
            Grab::Preset
        };
    }

    /// Release the parameter from the knob, so the knob must reach its value again to grab it.
    ///
    /// Call this on the outgoing pot when switching which parameter the knob controls; the incoming pot needs no call, since it was released when it was last switched away from, or by `set_output` at startup. The pot holds its output: the last value the knob set if it was grabbed, and the value it was waiting for if it was not.
    ///
    /// A new pot, with neither a reading nor a `set_output` value, has no value to hold: this leaves it new, and it follows the knob from its first reading.
    pub fn release(&mut self) {
        if self.state.has_reading() {
            self.state.grab = Grab::Released;
        }
    }
}

/// A pot's runtime state.
#[derive(Debug, Clone)]
struct State<TOut> {
    /// The knob's position in Q15, after the change threshold and before the curve. The pot's first reading sets it. After that it moves only when the normalized reading differs from it by more than the threshold or is an end of the range.
    position: u16,

    /// The last output, which the next output is compared with. While the pot waits for a grab it is also the held output.
    output: TOut,

    /// Grabbing: whether the knob controls the parameter and, if not, where it was last seen.
    grab: Grab,
}

impl<TOut: OutputType> State<TOut> {
    /// The state of a pot that has processed nothing, whose output is `initial_output`.
    const fn new(initial_output: TOut) -> Self {
        Self {
            position: 0,
            output: initial_output,
            grab: Grab::New,
        }
    }

    /// Whether the pot has processed a reading, so that `position` is where the knob is.
    fn has_reading(&self) -> bool {
        !matches!(self.grab, Grab::New | Grab::Preset)
    }
}

/// Whether the knob has grabbed the parameter. While it has not, this records the side of the held output the knob is on, which is enough to detect a crossing because the held output changes only with a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    /// No reading and no `set_output` yet, so there is no value to hold: the first reading grabs.
    New,
    /// An output from `set_output` but no reading yet, so the knob's position is unknown as well as its side.
    Preset,
    /// No reading since the release, so the knob's side is unknown.
    Released,
    /// The last reading gave a value below the held output.
    Below,
    /// The last reading gave a value above the held output.
    Above,
    /// The knob controls the parameter.
    Grabbed,
}
