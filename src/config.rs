use crate::curves::Curve;
use crate::fixed::{from_fraction, is_fraction};
use crate::range::{Input, Output, OutputType, ReadingType};
use crate::snap_zones::SnapZone;

/// A pot's configuration, built at compile time and shared by every `PotHead` that borrows it.
///
/// `Config::new` takes the reading and output ranges and leaves every stage off; each builder method turns one on. Every method is a `const fn` that panics on a broken rule, so a configuration built in a `static` is checked by the compiler and a `PotHead` cannot be given a bad one. Settings in normalized units are converted to fixed point here, once.
///
/// ```
/// use pot_head::{Config, Input, Output, PotHead, SnapZone, SnapZoneType};
///
/// static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(-60.0, 0.0))
///     .logarithmic()
///     .change_threshold(0.005)
///     .snap_zones(&[SnapZone::new(1.0, 0.01, SnapZoneType::Snap)]);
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
    /// Whether grab mode is on.
    pub(crate) pickup: bool,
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
            pickup: false,
        }
    }

    /// Apply an audio taper, `(e^(3x) − 1) / (e^3 − 1)`. Computed from a 258-byte table, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic;
        self
    }

    /// Hold the output until the value differs from it by more than `threshold`, a fraction of the output range. 0.0 passes every change through, as without this call.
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

    /// Apply snap and dead zones after the change threshold. Zones are checked in order and the first one containing the value applies; overlaps are allowed unless `disjoint_snap_zones` follows.
    pub const fn snap_zones(mut self, zones: &'static [SnapZone]) -> Self {
        self.snap_zones = zones;
        self
    }

    /// Require that no two snap zones share a value.
    ///
    /// Panics if two zones overlap.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output, SnapZone, SnapZoneType};
    ///
    /// static BAD: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    ///     .snap_zones(&[
    ///         SnapZone::new(0.5, 0.1, SnapZoneType::Snap),
    ///         SnapZone::new(0.55, 0.1, SnapZoneType::Dead),
    ///     ])
    ///     .disjoint_snap_zones();
    /// ```
    pub const fn disjoint_snap_zones(self) -> Self {
        let zones = self.snap_zones;
        let mut i = 0;
        while i < zones.len() {
            let mut j = i + 1;
            while j < zones.len() {
                assert!(!zones[i].overlaps(&zones[j]), "snap zones must not overlap");
                j += 1;
            }
            i += 1;
        }
        self
    }

    /// Turn on grab mode: the output holds the parameter's virtual value until the knob crosses it, from either side, or rests on it. Without this call the knob controls the output at once, so the output jumps when the two differ, such as after a preset change.
    ///
    /// A new pot's virtual value is the `min` its `Output` range was built with; [`PotHead::set_virtual_value`](crate::PotHead::set_virtual_value) sets another.
    pub const fn pickup(mut self) -> Self {
        self.pickup = true;
        self
    }
}
