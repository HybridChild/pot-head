use crate::curves::{Curve, LOG_TABLE};
use crate::fixed::{from_fraction, is_fraction};
use crate::range::{Input, Output, OutputType};
use crate::snap_zones::SnapZone;

/// A pot's configuration, built at compile time and shared by every `PotHead` that borrows it.
///
/// `Config::new` takes the reading and output ranges and leaves every stage off; each builder method turns one on. Every method is a `const fn` that panics on a broken rule, so a configuration built in a `static` is checked by the compiler and a `PotHead` cannot be given a bad one. The change threshold is converted to fixed point here, once.
///
/// ```
/// use pot_head::{Config, Input, Output, PotHead, SnapZone};
///
/// static VOLUME: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
///     .logarithmic()
///     .change_threshold(0.005)
///     .snap_zones(&[SnapZone::new(1.0, 0.02)]);
///
/// let mut pot = PotHead::new(&VOLUME);
/// assert_eq!(pot.process(4095), Some(1.0));
/// ```
///
/// A broken rule does not compile:
///
/// ```compile_fail,E0080
/// use pot_head::{Config, Input, Output};
///
/// static BAD: Config<f32> = Config::new(Input::new(4095, 0), Output::f32(0.0, 1.0));
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Config<TOut: 'static + OutputType> {
    pub(crate) input: Input,
    pub(crate) output: Output<TOut>,
    pub(crate) curve: Curve,
    /// In Q15; 0 when the stage is off.
    pub(crate) change_threshold: u16,
    pub(crate) snap_zones: &'static [SnapZone<TOut>],
}

impl<TOut: OutputType> Config<TOut> {
    /// A pot mapping `input` to `output` linearly, with every stage off.
    pub const fn new(input: Input, output: Output<TOut>) -> Self {
        Self {
            input,
            output,
            curve: Curve::Linear,
            change_threshold: 0,
            snap_zones: &[],
        }
    }

    /// Apply an audio taper, `(e^(3x) − 1) / (e^3 − 1)`. Computed from a 258-byte table, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic(&LOG_TABLE);
        self
    }

    /// Hold the output until the knob has moved by more than `threshold`, a fraction of its travel across the `Input` range, or reaches either end of the range. It applies before the curve. 0.0 passes every change through, as without this call.
    ///
    /// Panics unless `threshold` is in 0.0..=1.0.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0)).change_threshold(1.5);
    /// ```
    pub const fn change_threshold(mut self, threshold: f32) -> Self {
        assert!(
            is_fraction(threshold),
            "change threshold must be in 0.0..=1.0"
        );
        self.change_threshold = from_fraction(threshold);
        self
    }
}

// A generic `const fn` cannot compare a `TOut`, so each output type has its own.
macro_rules! snap_zones_method {
    ($($t:ident),*) => {$(
        impl Config<$t> {
            /// Output a zone's target for a value inside it, in output units, after the change threshold and the curve. Zones are checked in order and the first one containing the value applies, so zones may overlap.
            ///
            /// Panics unless every target is in the `Output` range and every margin is 0 or more.
            pub const fn snap_zones(mut self, zones: &'static [SnapZone<$t>]) -> Self {
                let (min, max) = (self.output.min(), self.output.max());
                let (low, high) = if min < max { (min, max) } else { (max, min) };
                let mut i = 0;
                while i < zones.len() {
                    let SnapZone { target, margin } = zones[i];
                    assert!(
                        low <= target && target <= high,
                        "snap zone target must be in the output range"
                    );
                    assert!(margin >= 0 as $t, "snap zone margin must be 0 or more");
                    i += 1;
                }
                self.snap_zones = zones;
                self
            }
        }
    )*};
}

snap_zones_method!(u8, u16, u32, i8, i16, i32, f32);
