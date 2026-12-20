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
    state: State,
}

impl<TOut: OutputType> PotHead<TOut> {
    /// A pot in its initial state. The `Config` was validated when it was built, so this cannot fail.
    ///
    /// The knob controls the output from the first reading, until [`release`](Self::release) or [`set_output`](Self::set_output) is called.
    pub const fn new(config: &'static Config<TOut>) -> Self {
        Self {
            config,
            state: State::new(),
        }
    }

    /// Run one reading through the pipeline and return the output if it changed.
    ///
    /// Returns `Some` on the first call and whenever the output differs from the previous call's. An integer output is compared as `TOut`, so a coarse one reports only the steps it takes; an `f32` output is compared in steps of 1/32768 of its range. Returns `None` while the change threshold or grabbing holds the output; [`output`](Self::output) reads it then.
    ///
    /// `reading` is in the units of the `Input` range, in any type that converts to `i32` without loss, such as `u16`. A reading outside the range is clamped. Never fails, allocates nothing, and costs one check per snap zone. An `f32` output costs one conversion to `f32` on a call that returns `Some`, and no floating point on any other.
    pub fn process(&mut self, reading: impl Into<i32>) -> Option<TOut> {
        let normalized = self.config.input.normalize(reading.into());

        let held = change_threshold::apply(
            self.config.change_threshold,
            normalized,
            &mut self.state.held,
        );

        let curved = self.config.curve.apply(held);

        let snapped = self.apply_snap_zones(curved);

        let output = self.apply_grabbing(snapped);

        let previous = core::mem::replace(&mut self.state.last_output, output);
        let first = !core::mem::replace(&mut self.state.has_output, true);
        if !first && TOut::same_output(output, previous, &self.config.output) {
            return None;
        }
        Some(TOut::denormalize(output, &self.config.output))
    }

    /// The pot's current output: what the last [`process`](Self::process) call produced, whether or not it reported a change.
    ///
    /// While the pot waits for a grab this is the held output. Before the first `process()` it is the `min` the `Output` range was built with.
    pub fn output(&self) -> TOut {
        TOut::denormalize(self.state.last_output, &self.config.output)
    }

    /// The target of the snap zone `value` falls in, or `value` outside every zone. Zones are checked in order and the first match wins.
    fn apply_snap_zones(&self, value: u16) -> u16 {
        self.config
            .snap_zones
            .iter()
            .find(|zone| zone.contains(value))
            .map_or(value, |zone| zone.target)
    }

    /// While the knob has yet to grab the parameter, holds the last output. Returns `value` from the call in which it grabs the parameter.
    fn apply_grabbing(&mut self, value: u16) -> u16 {
        if self.state.grab == Grab::Grabbed {
            return value;
        }

        let held_output = self.state.last_output;
        // Resting on the value grabs too: a pot that starts on it may never cross it.
        let resting = TOut::same_output(value, held_output, &self.config.output);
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
            self.config.curve.apply(self.state.held),
            &self.config.output,
        )
    }

    /// Whether the pot is holding its output until the knob reaches it: true from a [`release`](Self::release) or [`set_output`](Self::set_output) until the knob grabs the parameter, and false on a new pot.
    pub fn is_waiting_for_grab(&self) -> bool {
        self.state.grab != Grab::Grabbed
    }

    /// Set the pot's output, such as after a preset load or automation, and [`release`](Self::release) the parameter from the knob.
    ///
    /// `value` is in the same output space as [`output`](Self::output) and becomes the output at once, so `process()` does not report it as a change. A pot's first `process()` call reports its output whatever it is.
    ///
    /// `value` is clamped to the `Output` range and rounded to the nearest of the pipeline's 32769 levels, so `output()` can differ from it slightly. An integer range spanning at most 32768 returns every value in it exactly; a full `u16` range returns about half of them off by one. An `f32` comes back within about 1/65536 of the range. NaN sets the `min` the range was built with.
    ///
    /// The pot holds `value` until the knob grabs it, by crossing it from either side or resting on it.
    ///
    /// This is all a preset load needs, on the active pot and on idle ones. Where one knob controls several parameters, call it on each idle pot at startup too, with the parameter's initial value: a new pot follows the knob, so its parameter would jump there when the pot becomes active. When only switching which parameter a physical pot controls, use [`release`](Self::release), which keeps the output.
    pub fn set_output(&mut self, value: TOut) {
        self.state.last_output = value.normalize_output(&self.config.output);
        self.release();
    }

    /// Release the parameter from the knob, so the knob must reach its value again to grab it.
    ///
    /// Call this on the outgoing pot when switching which parameter the knob controls; the incoming pot needs no call, since it was released when it was last switched away from, or by `set_output` at startup. The pot holds its output: the last value the knob set if it was grabbed, and the value it was waiting for if it was not. A pot that has processed nothing holds the `min` its `Output` range was built with.
    pub fn release(&mut self) {
        self.state.grab = Grab::Released;
    }
}

/// A pot's runtime state. Every value is in Q15.
#[derive(Debug, Clone)]
struct State {
    /// The knob's position after the change threshold and before the curve. It moves only when the normalized reading differs from it by more than the threshold or is an end of the range.
    held: u16,

    /// The last output, which the next output is compared with. While the pot waits for a grab it is also the held output.
    last_output: u16,

    /// Whether `process()` has run, so that its first output is always reported.
    has_output: bool,

    /// Grabbing: whether the knob controls the parameter and, if not, where it was last seen.
    grab: Grab,
}

impl State {
    /// The state of a pot that has processed nothing.
    const fn new() -> Self {
        Self {
            held: 0,
            last_output: 0,
            has_output: false,
            grab: Grab::Grabbed,
        }
    }
}

/// Whether the knob has grabbed the parameter. While it has not, this records the side of the held output the knob is on, which is enough to detect a crossing because the held output changes only with a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    /// No reading since the release, so the knob's side is unknown.
    Released,
    /// The last reading was below the held output.
    Below,
    /// The last reading was above the held output.
    Above,
    /// The knob controls the parameter.
    Grabbed,
}
