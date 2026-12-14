use crate::config::Config;
use crate::range::{OutputType, ReadingType};
use crate::state::State;

#[cfg(feature = "grab-mode")]
use crate::grab_mode::GrabMode;

/// One pot: a reference to its shared `Config` and its runtime state.
///
/// `TIn` is the reading type, `TOut` the output type and `W` the moving-average window, all matching the `Config`.
///
/// A `PotHead` can live in a `static`, since `new` is a `const fn`.
#[derive(Debug, Clone, Copy)]
pub struct PotHead<TIn: 'static, TOut: 'static + OutputType = TIn, const W: usize = 0> {
    config: &'static Config<TIn, TOut, W>,
    state: State<W>,
}

impl<TIn: ReadingType, TOut: OutputType, const W: usize> PotHead<TIn, TOut, W> {
    /// A pot in its initial state. The `Config` was validated when it was built, so this cannot fail.
    pub const fn new(config: &'static Config<TIn, TOut, W>) -> Self {
        Self {
            config,
            state: State::new(config.filter),
        }
    }

    /// The configuration this pot was created with.
    pub fn config(&self) -> &Config<TIn, TOut, W> {
        self.config
    }

    /// Run one reading through the pipeline and return the output.
    ///
    /// A reading outside the `Input` range is clamped. Never fails, allocates nothing, and costs one check per snap zone. The filters act per call, so the call rate sets the smoothing time.
    pub fn process(&mut self, input: TIn) -> TOut {
        let normalized = input.normalize(&self.config.input);

        let filtered = self.state.filter.apply(self.config.filter, normalized);

        let curved = self.config.curve.apply(filtered);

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

        TOut::denormalize(output, &self.config.output)
    }

    fn apply_snap_zones(&self, value: u16) -> u16 {
        // Process zones in order - first match wins
        for zone in self.config.snap_zones {
            if zone.contains(value) {
                return zone.apply(self.state.last_output);
            }
        }
        value // No zone matched
    }

    #[cfg(feature = "grab-mode")]
    fn apply_grab_mode(&mut self, value: u16) -> u16 {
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
                    // The first reading after a reset has no previous one, so it stands in
                    // for both and grabs only a pot resting on the virtual value.
                    let last = if self.state.passthrough_initialized {
                        self.state.last_physical
                    } else {
                        value
                    };
                    self.state.passthrough_initialized = true;
                    self.state.last_physical = value;

                    // Grab when the virtual value lies between the last reading and this one,
                    // ends included: a strict test never grabs a pot that starts on the value.
                    let target = self.state.virtual_value;
                    let reached =
                        (last <= target && target <= value) || (value <= target && target <= last);
                    if !reached {
                        return target;
                    }
                    self.state.grabbed = true;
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
        TOut::denormalize(self.state.physical_position, &self.config.output)
    }

    /// Returns the current output value, in the same output space as `process()` returns, without updating state.
    /// Useful for reading the locked virtual value in grab mode.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn current_output(&self) -> TOut {
        TOut::denormalize(self.state.virtual_value, &self.config.output)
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
        self.state.virtual_value = value.normalize_output(&self.config.output);
        self.state.grabbed = false;
        self.state.passthrough_initialized = false;
    }

    /// Attach a physical pot to this parameter.
    ///
    /// Call this when switching which parameter the pot controls. Seeds the filter, EMA or moving average, with the current physical position so grab detection starts from a clean state — no ramp from an old position that PassThrough mode could misread as physical movement.
    ///
    /// If the parameter value has changed since it was last active (e.g. after a preset
    /// load), call `set_virtual_value` before `attach`.
    ///
    /// Pair with [`detach`](Self::detach) on the outgoing parameter.
    ///
    /// Requires the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn attach(&mut self, current_input: TIn) {
        self.state
            .filter
            .seed(current_input.normalize(&self.config.input));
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
