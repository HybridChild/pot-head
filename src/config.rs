use crate::curves::Curve;
use crate::filters::Filter;
use crate::fixed::{from_fraction, is_fraction};
use crate::hysteresis::Hysteresis;
use crate::range::{Input, Output, OutputType, ReadingType};
use crate::snap_zones::SnapZone;

#[cfg(feature = "grab-mode")]
use crate::grab_mode::GrabMode;

/// A pot's configuration, built at compile time and shared by every `PotHead` that borrows it.
///
/// `Config::new` takes the reading and output ranges and leaves every stage off; each builder method turns one on. Every method is a `const fn` that panics on a broken rule, so a configuration built in a `static` is checked by the compiler and a `PotHead` cannot be given a bad one. Settings in normalized units are converted to fixed point here, once.
///
/// `W` is the moving-average window in samples, set by `moving_average` and 0 otherwise.
///
/// ```
/// use pot_head::{Config, Input, Output, PotHead, SnapZone, SnapZoneType};
///
/// static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(-60.0, 0.0))
///     .ema(0.3)
///     .logarithmic()
///     .change_threshold(0.005)
///     .snap_zones(&[SnapZone::new(1.0, 0.01, SnapZoneType::Snap)]);
///
/// let mut pot = PotHead::new(&VOLUME);
/// let level: f32 = pot.process(4095);
/// assert_eq!(level, 0.0);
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
pub struct Config<TIn, TOut: OutputType = TIn, const W: usize = 0> {
    pub(crate) input: Input<TIn>,
    pub(crate) output: Output<TOut>,
    pub(crate) filter: Filter,
    pub(crate) curve: Curve,
    pub(crate) hysteresis: Hysteresis,
    pub(crate) snap_zones: &'static [SnapZone],
    #[cfg(feature = "grab-mode")]
    pub(crate) grab_mode: GrabMode,
}

impl<TIn: ReadingType, TOut: OutputType> Config<TIn, TOut, 0> {
    /// A pot mapping `input` to `output` linearly, with every stage off.
    pub const fn new(input: Input<TIn>, output: Output<TOut>) -> Self {
        Self {
            input,
            output,
            filter: Filter::None,
            curve: Curve::Linear,
            hysteresis: Hysteresis::None,
            snap_zones: &[],
            #[cfg(feature = "grab-mode")]
            grab_mode: GrabMode::None,
        }
    }

    /// Smooth the normalized reading with an exponential moving average: `average += alpha · (reading − average)` on every call.
    ///
    /// Panics unless 0.0 < `alpha` <= 1.0 and `alpha` is at least 1/32768, the smallest step in fixed point.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(1.5);
    /// ```
    pub const fn ema(mut self, alpha: f32) -> Self {
        assert!(
            alpha > 0.0 && alpha <= 1.0,
            "EMA alpha must be in (0.0, 1.0]"
        );
        let alpha = from_fraction(alpha);
        assert!(alpha > 0, "EMA alpha must be at least 1/32768");
        self.filter = Filter::Ema { alpha };
        self
    }

    /// Smooth the normalized reading with the average of the last `N` readings, setting the window parameter `W` to `N`. The first reading, and the one passed to `PotHead::attach`, fills the whole window.
    ///
    /// Panics unless 0 < `N` <= 65536. `N` is usually inferred from the `static`'s type:
    ///
    /// ```
    /// use pot_head::{Config, Input, Output};
    ///
    /// static SMOOTH: Config<u16, f32, 8> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    ///     .moving_average();
    /// ```
    ///
    /// A window of 0 does not compile:
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<u16, f32, 0> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).moving_average();
    /// ```
    ///
    /// Requires the `moving-average` feature.
    #[cfg(feature = "moving-average")]
    pub const fn moving_average<const N: usize>(self) -> Config<TIn, TOut, N> {
        const {
            assert!(
                N > 0 && N <= 65536,
                "moving-average window must be in 1..=65536"
            )
        };
        Config {
            input: self.input,
            output: self.output,
            filter: Filter::MovingAverage,
            curve: self.curve,
            hysteresis: self.hysteresis,
            snap_zones: self.snap_zones,
            #[cfg(feature = "grab-mode")]
            grab_mode: self.grab_mode,
        }
    }
}

impl<TIn: ReadingType, TOut: OutputType, const W: usize> Config<TIn, TOut, W> {
    /// Apply an audio taper, `(e^(3x) − 1) / (e^3 − 1)`, after the filter. Computed from a 258-byte table, within 3/32768 of the exact curve.
    pub const fn logarithmic(mut self) -> Self {
        self.curve = Curve::Logarithmic;
        self
    }

    /// Hold the output until the value differs from it by more than `threshold`, a fraction of the output range.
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
        self.hysteresis = Hysteresis::ChangeThreshold {
            threshold: from_fraction(threshold),
        };
        self
    }

    /// Turn the pot into a two-level switch: the output becomes `rising` when the value reaches `rising`, and `falling` when it falls to `falling`. Both are normalized.
    ///
    /// Panics unless 0.0 <= `falling` < `rising` <= 1.0, with the two at least 1/32768 apart.
    ///
    /// ```compile_fail,E0080
    /// use pot_head::{Config, Input, Output};
    ///
    /// static BAD: Config<u16, f32> =
    ///     Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).schmitt_trigger(0.25, 0.75);
    /// ```
    pub const fn schmitt_trigger(mut self, rising: f32, falling: f32) -> Self {
        assert!(
            is_fraction(rising) && is_fraction(falling),
            "Schmitt trigger thresholds must be in 0.0..=1.0"
        );
        let rising = from_fraction(rising);
        let falling = from_fraction(falling);
        assert!(
            falling < rising,
            "Schmitt trigger: rising threshold must be greater than falling threshold"
        );
        self.hysteresis = Hysteresis::SchmittTrigger { rising, falling };
        self
    }

    /// Apply snap and dead zones after hysteresis. Zones are checked in order and the first one containing the value applies; overlaps are allowed unless `disjoint_snap_zones` follows.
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

    /// Set how the pot takes over a parameter whose stored value differs from the knob position.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub const fn grab_mode(mut self, mode: GrabMode) -> Self {
        self.grab_mode = mode;
        self
    }
}
