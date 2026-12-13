/// Noise filtering implementations
///
/// Filters smooth noisy ADC readings. All filtering happens in normalized f32 space.
mod ema;

#[cfg(feature = "moving-average")]
mod moving_avg;

pub use ema::EmaFilter;

#[cfg(feature = "moving-average")]
pub use moving_avg::MovingAvgFilter;

/// Runtime state of the configured noise filter.
#[derive(Debug, Clone)]
pub enum FilterState<const W: usize> {
    /// No filter configured
    None,
    /// Exponential moving average state
    Ema(EmaFilter),
    /// Moving average state, holding the last `W` samples
    #[cfg(feature = "moving-average")]
    MovingAverage(MovingAvgFilter<W>),
}

impl<const W: usize> FilterState<W> {
    /// The state for `filter`, with nothing filtered yet.
    pub const fn new(filter: &NoiseFilter) -> Self {
        match filter {
            NoiseFilter::None => FilterState::None,
            NoiseFilter::ExponentialMovingAverage { .. } => FilterState::Ema(EmaFilter::new()),
            #[cfg(feature = "moving-average")]
            NoiseFilter::MovingAverage => FilterState::MovingAverage(MovingAvgFilter::new()),
        }
    }
}

/// Noise filter configuration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoiseFilter {
    /// No filtering applied
    None,

    /// Exponential moving average: output = alpha * input + (1 - alpha) * previous
    /// Lower alpha = more smoothing, higher = more responsive
    /// Requires: 0.0 < alpha <= 1.0
    ExponentialMovingAverage { alpha: f32 },

    /// Simple moving average over the last `W` samples, where `W` is the window parameter of the `Config` holding this filter.
    #[cfg(feature = "moving-average")]
    MovingAverage,
}

impl NoiseFilter {
    /// Check the filter's own parameters. `Config::validate` also checks the moving-average window.
    pub const fn validate(&self) -> Result<(), &'static str> {
        match self {
            NoiseFilter::None => Ok(()),

            NoiseFilter::ExponentialMovingAverage { alpha } => {
                if *alpha <= 0.0 || *alpha > 1.0 {
                    return Err("EMA alpha must be in range (0.0, 1.0]");
                }
                Ok(())
            }

            #[cfg(feature = "moving-average")]
            NoiseFilter::MovingAverage => Ok(()),
        }
    }
}
