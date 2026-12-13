use num_traits::AsPrimitive;

use crate::curves::ResponseCurve;
use crate::filters::NoiseFilter;
use crate::hysteresis::HysteresisMode;
use crate::snap_zones::SnapZone;

#[cfg(feature = "grab-mode")]
use crate::grab_mode::GrabMode;

/// Why a `Config` was rejected by `PotHead::new` or one of its validation methods.
#[derive(Debug, PartialEq)]
pub enum ConfigError {
    /// `input_min` is not below `input_max`.
    InvalidInputRange,
    /// `output_min` equals `output_max`.
    InvalidOutputRange,
    /// A Schmitt trigger's `rising` is not above its `falling`.
    InvalidHysteresis,
    /// The EMA `alpha` is outside 0.0 < alpha <= 1.0, or the window `W` does not match the filter: above 0 for `MovingAverage`, 0 for any other filter.
    InvalidFilter,
    /// Two snap zones overlap. Returned only by `Config::validate_snap_zones`.
    OverlappingSnapZones,
}

impl core::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            ConfigError::InvalidInputRange => write!(f, "input_min must be less than input_max"),
            ConfigError::InvalidOutputRange => write!(f, "output_min must not equal output_max"),
            ConfigError::InvalidHysteresis => write!(f, "invalid hysteresis configuration"),
            ConfigError::InvalidFilter => write!(f, "invalid filter configuration"),
            ConfigError::OverlappingSnapZones => write!(f, "snap zones must not overlap"),
        }
    }
}

/// A pot's configuration, shared by every `PotHead` that borrows it.
///
/// `W` is the moving-average window in samples: 0 unless `filter` is `NoiseFilter::MovingAverage`, which needs it above 0.
pub struct Config<TIn, TOut = TIn, const W: usize = 0> {
    /// Lowest reading. A lower reading is clamped to it. Must be below `input_max`.
    pub input_min: TIn,
    /// Highest reading. A higher reading is clamped to it.
    pub input_max: TIn,
    /// Output for a reading at `input_min`. Above `output_max` reverses the pot. Must differ from `output_max`.
    pub output_min: TOut,
    /// Output for a reading at `input_max`.
    pub output_max: TOut,
    /// Hysteresis, applied after the curve. Its thresholds are normalized.
    pub hysteresis: HysteresisMode,
    /// Response curve, applied after the filter.
    pub curve: ResponseCurve,
    /// Noise filter, applied to the normalized reading before the curve.
    pub filter: NoiseFilter,
    /// Snap and dead zones, applied after hysteresis. Targets and widths are normalized. Zones are checked in order and the first one containing the value applies.
    pub snap_zones: &'static [SnapZone],

    /// How the pot takes over a parameter whose stored value differs from the knob position.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub grab_mode: GrabMode,
}

impl<TIn, TOut, const W: usize> Config<TIn, TOut, W>
where
    TIn: Copy + PartialOrd + AsPrimitive<f32>,
    TOut: Copy + PartialOrd + AsPrimitive<f32>,
{
    /// Check every rule `PotHead::new` enforces and return the first one broken.
    ///
    /// Overlapping snap zones are allowed; `validate_snap_zones` checks for them.
    pub fn validate(&self) -> Result<(), ConfigError> {
        // Input range must be valid (min < max)
        if self.input_min >= self.input_max {
            return Err(ConfigError::InvalidInputRange);
        }

        // Output range must not be degenerate (min == max would cause division issues)
        if self.output_min == self.output_max {
            return Err(ConfigError::InvalidOutputRange);
        }

        // Validate hysteresis configuration
        self.hysteresis
            .validate()
            .map_err(|_| ConfigError::InvalidHysteresis)?;

        // Validate filter configuration
        self.filter
            .validate()
            .map_err(|_| ConfigError::InvalidFilter)?;

        // The window parameter is the moving-average window, and only a moving average has one
        #[cfg(feature = "moving-average")]
        let has_window = matches!(self.filter, NoiseFilter::MovingAverage);
        #[cfg(not(feature = "moving-average"))]
        let has_window = false;

        if has_window != (W > 0) {
            return Err(ConfigError::InvalidFilter);
        }

        Ok(())
    }

    /// Validate that no snap zones overlap.
    /// This is an optional validation helper - overlaps are allowed by default.
    /// Call this during development if you want to ensure clean, non-overlapping zones.
    pub fn validate_snap_zones(&self) -> Result<(), ConfigError> {
        for (i, zone1) in self.snap_zones.iter().enumerate() {
            for zone2 in self.snap_zones.iter().skip(i + 1) {
                if zone1.overlaps(zone2) {
                    return Err(ConfigError::OverlappingSnapZones);
                }
            }
        }
        Ok(())
    }
}
