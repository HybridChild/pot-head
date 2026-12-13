use num_traits::AsPrimitive;

use crate::config::{Config, ConfigError};
use crate::filters::{FilterState, NoiseFilter};
use crate::state::State;

#[cfg(feature = "grab-mode")]
use crate::grab_mode::GrabMode;

/// One pot: a reference to its shared `Config` and its runtime state.
///
/// `TIn` is the reading type, `TOut` the output type and `W` the moving-average window, all matching the `Config`.
pub struct PotHead<TIn: 'static, TOut: 'static = TIn, const W: usize = 0> {
    config: &'static Config<TIn, TOut, W>,
    state: State<f32, W>,
}

impl<TIn, TOut, const W: usize> PotHead<TIn, TOut, W>
where
    TIn: 'static + Copy + PartialOrd + AsPrimitive<f32>,
    TOut: 'static + Copy + PartialOrd + AsPrimitive<f32>,
    f32: AsPrimitive<TOut>,
{
    /// Validate `config` with `Config::validate` and create a pot in its initial state.
    pub fn new(config: &'static Config<TIn, TOut, W>) -> Result<Self, ConfigError> {
        config.validate()?;

        Ok(Self {
            config,
            state: State::new(&config.filter),
        })
    }

    /// The configuration this pot was created with.
    pub fn config(&self) -> &Config<TIn, TOut, W> {
        self.config
    }

    /// Run one reading through the pipeline and return the output.
    ///
    /// A reading outside `input_min..=input_max` is clamped. Never fails, allocates nothing, and costs one check per snap zone. The filters act per call, so the call rate sets the smoothing time.
    pub fn process(&mut self, input: TIn) -> TOut {
        // Normalize input to 0.0..1.0
        let normalized = self.normalize_input(input);

        // Apply noise filter
        let filtered = self.apply_filter(normalized);

        // Apply response curve
        let curved = self.config.curve.apply(filtered);

        // Apply hysteresis
        let hysteresis_applied = self
            .config
            .hysteresis
            .apply(curved, &mut self.state.hysteresis);

        // Capture physical position BEFORE snap zones and grab mode
        #[cfg(feature = "grab-mode")]
        {
            self.state.physical_position = hysteresis_applied;
        }

        // Apply snap zones
        let snapped = self.apply_snap_zones(hysteresis_applied);

        // Apply grab mode logic
        #[cfg(feature = "grab-mode")]
        let output = self.apply_grab_mode(snapped);

        #[cfg(not(feature = "grab-mode"))]
        let output = snapped;

        // Update last output for dead zones
        self.state.last_output = output;

        // Denormalize to output range
        self.denormalize_output(output)
    }

    fn apply_filter(&mut self, value: f32) -> f32 {
        match &mut self.state.filter {
            FilterState::None => value,

            FilterState::Ema(filter) => match self.config.filter {
                NoiseFilter::ExponentialMovingAverage { alpha } => filter.apply(value, alpha),
                _ => value,
            },

            #[cfg(feature = "moving-average")]
            FilterState::MovingAverage(filter) => filter.apply(value),
        }
    }

    fn apply_snap_zones(&self, value: f32) -> f32 {
        // Process zones in order - first match wins
        for zone in self.config.snap_zones {
            if zone.contains(value) {
                return zone.apply(value, self.state.last_output);
            }
        }
        value // No zone matched
    }

    fn normalize_input(&self, input: TIn) -> f32 {
        let input_f = input.as_();
        let min_f = self.config.input_min.as_();
        let max_f = self.config.input_max.as_();

        // Clamp input to valid range
        let clamped = if input_f < min_f {
            min_f
        } else if input_f > max_f {
            max_f
        } else {
            input_f
        };

        // Normalize to 0.0..1.0
        // Safe division: validation ensures max_f > min_f
        (clamped - min_f) / (max_f - min_f)
    }

    #[cfg(feature = "grab-mode")]
    fn normalize_output(&self, value: TOut) -> f32 {
        let value_f = value.as_();
        let min_f = self.config.output_min.as_();
        let max_f = self.config.output_max.as_();
        (value_f - min_f) / (max_f - min_f)
    }

    fn denormalize_output(&self, normalized: f32) -> TOut {
        let min_f = self.config.output_min.as_();
        let max_f = self.config.output_max.as_();

        let output_f = min_f + normalized * (max_f - min_f);
        output_f.as_()
    }

    #[cfg(feature = "grab-mode")]
    fn apply_grab_mode(&mut self, value: f32) -> f32 {
        match self.config.grab_mode {
            GrabMode::None => {
                // Direct control, no grab logic
                self.state.grabbed = true; // Always consider grabbed
                self.state.virtual_value = value;
                value
            }

            GrabMode::Pickup => {
                if !self.state.grabbed {
                    // Check if pot crosses virtual value from below
                    if value >= self.state.virtual_value {
                        self.state.grabbed = true;
                    } else {
                        // Hold virtual value until grabbed
                        return self.state.virtual_value;
                    }
                }
                // Pot is grabbed - update virtual value
                self.state.virtual_value = value;
                value
            }

            GrabMode::PassThrough => {
                if !self.state.grabbed {
                    // First read after grab reset - initialize last_physical position
                    if !self.state.passthrough_initialized {
                        self.state.last_physical = value;
                        self.state.passthrough_initialized = true;
                        return self.state.virtual_value;
                    }

                    // Check if pot crosses virtual value from either direction
                    let crossing_from_below = value >= self.state.virtual_value
                        && self.state.last_physical < self.state.virtual_value;

                    let crossing_from_above = value <= self.state.virtual_value
                        && self.state.last_physical > self.state.virtual_value;

                    if crossing_from_below || crossing_from_above {
                        self.state.grabbed = true;
                        self.state.last_physical = value;
                        self.state.virtual_value = value;
                        return value;
                    }

                    // Not grabbed yet - update last physical and hold virtual value
                    self.state.last_physical = value;
                    return self.state.virtual_value;
                }
                // Pot is grabbed - update both physical and virtual
                self.state.last_physical = value;
                self.state.virtual_value = value;
                value
            }
        }
    }

    /// Returns the current physical input position, in the same output space as `process()` returns.
    /// Useful for UI display when grab mode is active.
    ///
    /// This always reflects where the pot physically is (after normalize→filter→curve→hysteresis),
    /// but BEFORE virtual modifications like snap zones and grab mode logic.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn physical_position(&self) -> TOut {
        self.denormalize_output(self.state.physical_position)
    }

    /// Returns the current output value, in the same output space as `process()` returns, without updating state.
    /// Useful for reading the locked virtual value in grab mode.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn current_output(&self) -> TOut {
        self.denormalize_output(self.state.virtual_value)
    }

    /// Returns true if grab mode is active but not yet grabbed.
    /// When true, `physical_position() != current_output()`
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
    /// `value` is in the same output space as `process()` returns.
    ///
    /// When switching which parameter a physical pot controls, use [`attach`](Self::attach) instead —
    /// it also seeds the filter to prevent false grabs on reactivation.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn set_virtual_value(&mut self, value: TOut) {
        self.state.virtual_value = self.normalize_output(value);
        self.state.grabbed = false;
        self.state.passthrough_initialized = false;
    }

    /// Attach a physical pot to this parameter.
    ///
    /// Call this when switching which parameter the pot controls. Seeds the EMA filter
    /// to the current physical position so grab detection starts from a clean state —
    /// no cold-start ramp that PassThrough mode could misread as physical movement.
    ///
    /// If the parameter value has changed since it was last active (e.g. after a preset
    /// load), call `set_virtual_value` before `attach`.
    ///
    /// Pair with [`detach`](Self::detach) on the outgoing parameter.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn attach(&mut self, current_input: TIn) {
        let normalized = self.normalize_input(current_input);
        if let FilterState::Ema(ema) = &mut self.state.filter {
            ema.reset(normalized);
        }
        self.state.grabbed = false;
        self.state.passthrough_initialized = false;
    }

    /// Detach the physical pot from this parameter.
    ///
    /// If the pot was grabbed (actively tracking this parameter), snapshots the current
    /// physical position into `virtual_value` so the user must pass through it again to
    /// re-grab on the next [`attach`](Self::attach). If the pot was not yet grabbed
    /// (still waiting to cross the stored value), `virtual_value` is left unchanged —
    /// it already holds the correct stored parameter value and overwriting it with the
    /// physical position would corrupt it.
    ///
    /// Safe to call unconditionally when switching pot control to another parameter.
    /// Pair with [`attach`](Self::attach) on the incoming parameter.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn detach(&mut self) {
        if self.state.grabbed {
            self.state.virtual_value = self.state.last_output;
        }
        self.state.grabbed = false;
        self.state.passthrough_initialized = false;
    }
}
