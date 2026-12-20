use crate::curves::Curve;
use crate::fixed::{from_fraction, is_fraction};
use crate::range::{Input, Output, OutputType, ReadingType};
use crate::snap_zones::SnapZone;

/// A pot's configuration, built at compile time and shared by every `PotHead` that borrows it.
///
/// `Config::new` takes the reading and output ranges and leaves every stage off; each builder method turns one on. Every method is a `const fn` that panics on a broken rule, so a configuration built in a `static` is checked by the compiler and a `PotHead` cannot be given a bad one. Settings in normalized units are converted to fixed point here, once.
///
/// ```
/// use pot_head::{Config, Input, Output, PotHead, SnapZone};
///
/// static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(-60.0, 0.0))
///     .logarithmic()
///     .change_threshold(0.005)
///     .snap_zones(&[SnapZone::new(1.0, 0.01)]);
///
/// let mut pot = PotHead::new(&VOLUME);
/// assert_eq!(pot.process(4095), Some(0.0));
/// ```
///
/// A broken rule does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<u16, f32> = Config::new(Input::u16(4095, 0), Output::f32(0.0, 1.0));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Config<TIn, TOut: OutputType = TIn> {
    pub(crate) input: Input<TIn>,
    pub(crate) output: Output<TOut>,
    pub(crate) curve: Curve,
    /// In Q15; 0 when the stage is off.
    pub(crate) change_threshold: u16,
    pub(crate) snap_zones: &'static [SnapZone],
    /// Whether the knob has to grab the parameter before it controls it.
    pub(crate) grabbing: bool,
}

impl<TIn: ReadingType, TOut: OutputType> Config<TIn, TOut> {
    /// A pot mapping `input` to `output` linearly, with every stage off.
    pub const fn new(input: Input<TIn>, output: Output<TOut>) -> Self {
        Self {
            input,
            output,
            curve: Curve::Linear,
            change_threshold: 0,
            snap_zones: &[],
            grabbing: false,
        }
    }

    /// Apply an audio taper, `(e^(3x) − 1) / (e^3 − 1)`. Computed from a 258-byte table, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic;
        self
    }

    /// Hold the output until the knob has moved by more than `threshold`, a fraction of its travel across the `Input` range, or reaches either end of the range. It applies before the curve. 0.0 passes every change through, as without this call.
    ///
    /// Panics unless `threshold` is in 0.0..=1.0.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).change_threshold(1.5);
    /// ```
    pub const fn change_threshold(mut self, threshold: f32) -> Self {
        assert!(
            is_fraction(threshold),
            "change threshold must be in 0.0..=1.0"
        );
        self.change_threshold = from_fraction(threshold);
        self
    }

    /// Output a zone's target for a value inside it, after the change threshold and the curve. Zones are checked in order and the first one containing the value applies, so zones may overlap.
    pub const fn snap_zones(mut self, zones: &'static [SnapZone]) -> Self {
        self.snap_zones = zones;
        self
    }

    /// Make the knob grab the parameter before it controls it: the pot holds its output until the knob crosses that value, from either side, or rests on it. Without this call the knob controls the output at once, so the output jumps when the two differ, such as after a preset change.
    ///
    /// A new pot holds the `min` its `Output` range was built with; [`PotHead::set_output`](crate::PotHead::set_output) sets another value.
    pub const fn grabbing(mut self) -> Self {
        self.grabbing = true;
        self
    }
}
