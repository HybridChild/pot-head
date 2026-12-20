use crate::config::Config;
use crate::range::OutputType;
use crate::slack;

/// One pot: a reference to its shared `Config` and its runtime state.
///
/// `TOut` is the output type, matching the `Config`.
///
/// A `PotHead` can live in a `static`, since `new` is a `const fn`.
///
/// Not `Copy`: `let mut pot = pots[0]` would compile and process readings on a copy, leaving the pot in the array unchanged.
#[derive(Debug, Clone)]
pub struct PotHead<TOut: OutputType> {
    config: &'static Config<TOut>,
    state: State<TOut>,
}

impl<TOut: OutputType> PotHead<TOut> {
    /// A pot in its initial state. The `Config` was validated when it was built, so this cannot fail.
    ///
    /// The knob controls the output from the first reading, until [`release`](Self::release) or [`set_output`](Self::set_output) is called. That reading is taken as it is, whatever the slack.
    pub const fn new(config: &'static Config<TOut>) -> Self {
        Self {
            config,
            state: State::new(config.output.min()),
        }
    }

    /// Run one reading through the pipeline and return the output if it changed.
    ///
    /// Returns `Some` whenever the output changed, and for a new pot's first reading whatever its output. Outputs are compared as `TOut`, so a coarse integer output reports only the steps it takes. Returns `None` while the slack or grabbing holds the output; [`output`](Self::output) reads it then.
    ///
    /// `reading` is in the units of the `Input` range, in any type that converts to `i32` without loss, such as `u16`. A reading outside the range is clamped. Never fails, allocates nothing, and costs one check per snap zone, plus the [floating-point work of an `f32` output](https://github.com/HybridChild/pot-head/blob/main/docs/FEATURES.md#input-and-output-types).
    pub fn process(&mut self, reading: impl Into<i32>) -> Option<TOut> {
        let normalized = self.config.input.normalize(reading.into());

        let new = self.state.grab == Grab::New;
        if self.state.has_reading() {
            let released = self.state.grab == Grab::Released;
            let followed = slack::follow(
                self.config.input.half_slack,
                normalized,
                self.state.position,
            );
            if followed != self.state.position {
                // The knob has been elsewhere since the release, and trailing it could record the wrong side of the held output.
                self.state.position = if released { normalized } else { followed };
            } else if !released {
                // The same position gives the same output and the same side of a held one. After a release the side is unknown, so this reading has to record it.
                return None;
            }
        } else {
            // There is no position for the slack to measure from.
            self.state.position = normalized;
        }

        let knob = self.snapped_position();
        self.state.grab = match self.state.grab {
            Grab::New | Grab::Grabbed => Grab::Grabbed,
            last => {
                let side = Grab::side(knob, self.state.output);
                if side == last || matches!(last, Grab::Preset | Grab::Released) {
                    self.state.grab = side;
                    return None;
                }
                Grab::Grabbed
            }
        };

        let previous = core::mem::replace(&mut self.state.output, knob);
        (new || knob != previous).then_some(knob)
    }

    /// The pot's current output: what the last [`process`](Self::process) call produced, whether or not it reported a change.
    ///
    /// While the pot waits for a grab this is the held output. Before the first `process()` it is the `min` of the `Output` range.
    pub fn output(&self) -> TOut {
        self.state.output
    }

    /// What the knob's position gives after the curve, denormalize and snap zones: the pot's output if the knob has grabbed the parameter.
    fn snapped_position(&self) -> TOut {
        self.apply_snap_zones(self.physical_position())
    }

    /// The target of the snap zone `value` falls in, or `value` outside every zone. Zones are checked in order and the first match wins.
    fn apply_snap_zones(&self, value: TOut) -> TOut {
        self.config
            .output
            .snap_zones
            .iter()
            .find(|zone| zone.contains(value))
            .map_or(value, |zone| zone.target)
    }

    /// Where the knob is, in the same output space as [`output`](Self::output): the value after the slack and the curve, before snap zones and grabbing.
    ///
    /// For a display that shows the knob beside the held output while the pot waits for a grab.
    pub fn physical_position(&self) -> TOut {
        TOut::denormalize(
            self.config.output.curve.apply(self.state.position),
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
    /// `value` is clamped to the `Output` range, and `output()` returns it exactly. NaN sets its `min`.
    ///
    /// The pot holds `value` until the knob grabs it, by reaching or crossing it from either side, or by moving off it if the knob is on it already. The last reading tells where the knob is relative to `value`, so the next one can already grab it, also when automation calls this before every `process()`.
    ///
    /// This is all a preset load needs, on the active pot and on idle ones. An idle pot's last reading is out of date, so it must have been [released](Self::release) when the knob was switched away from it: otherwise its parameter can jump to the knob. Where one knob controls several parameters, call this on each idle pot at startup too, with the parameter's initial value. When only switching which parameter a physical pot controls, use [`release`](Self::release), which keeps the output.
    ///
    /// On a pot that has processed a reading since its last release, this runs the curve, the conversion to `TOut` and the snap zones once, with the floating-point work of an `f32` output.
    pub fn set_output(&mut self, value: TOut) {
        let value = self.config.output.clamp(value);
        self.state.output = value;
        self.state.grab = match self.state.grab {
            Grab::New | Grab::Preset => Grab::Preset,
            Grab::Released => Grab::Released,
            Grab::Below | Grab::On | Grab::Above | Grab::Grabbed => {
                Grab::side(self.snapped_position(), value)
            }
        };
    }

    /// Release the parameter from the knob, so the knob must reach its value again, or move off it, to grab it.
    ///
    /// Always call this on the outgoing pot when switching which parameter the knob controls; the incoming pot needs no call, since it was released when it was last switched away from, or by `set_output` at startup. The pot holds its output: the last value the knob set if it was grabbed, and the value it was waiting for if it was not.
    ///
    /// It also makes the pot forget where the knob is relative to that value, because the knob moves on while it controls another parameter. The pot's next reading tells it again, and does not grab.
    ///
    /// A new pot, with neither a reading nor a `set_output` value, has no value to hold, so this does nothing.
    pub fn release(&mut self) {
        if self.state.has_reading() {
            self.state.grab = Grab::Released;
        }
    }
}

/// A pot's runtime state.
#[derive(Debug, Clone)]
struct State<TOut> {
    /// The knob's position in Q15, after the slack and before the curve. The pot's first reading sets it, and so does the first one after a release if it is more than half the slack away. Every other reading moves it as [`slack::follow`] does.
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

/// Whether the knob has grabbed the parameter. While it has not, this records where the knob is relative to the held output: below it, on it or above it. The knob grabs when a reading puts it on another side than the last one did. One side is enough to remember, because only `set_output` changes the held output, and it records the side anew.
///
/// Never nest the sides, as in `Waiting(Ordering)`: matching it takes about 180 bytes more flash on thumbv6m.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Grab {
    /// No reading and no `set_output` yet, so there is no value to hold: the first reading grabs.
    New,
    /// An output from `set_output` but no reading yet, so the knob's position is unknown as well as its side. The next reading records both.
    Preset,
    /// No reading since the release, so the knob's side is unknown. The next reading records it.
    Released,
    /// The last reading gave a value below the held output.
    Below,
    /// The last reading gave the held output itself.
    On,
    /// The last reading gave a value above the held output.
    Above,
    /// The knob controls the parameter.
    Grabbed,
}

impl Grab {
    /// The side of the held output that a knob giving `knob` is on.
    fn side<TOut: OutputType>(knob: TOut, held: TOut) -> Self {
        if knob == held {
            Self::On
        } else if knob < held {
            Self::Below
        } else {
            Self::Above
        }
    }
}
