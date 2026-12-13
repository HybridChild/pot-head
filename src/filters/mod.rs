/// Noise filtering implementations
///
/// Filters smooth noisy ADC readings. All filtering happens in normalized f32 space.
mod ema;

#[cfg(feature = "moving-average")]
mod moving_avg;

use ema::EmaFilter;

#[cfg(feature = "moving-average")]
use moving_avg::MovingAvgFilter;

/// Runtime state of the configured noise filter.
#[derive(Debug, Clone)]
pub(crate) enum FilterState<const W: usize> {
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
    ExponentialMovingAverage {
        /// Weight of the newest reading.
        alpha: f32,
    },

    /// Simple moving average over the last `W` samples, where `W` is the window parameter of the `Config` holding this filter.
    ///
    /// Requires the `moving-average` feature.
    #[cfg(feature = "moving-average")]
    MovingAverage,
}

impl NoiseFilter {
    /// Check the filter's own parameters. `Config::validate` also checks the moving-average window.
    pub(crate) const fn validate(&self) -> Result<(), &'static str> {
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

#[cfg(all(test, feature = "moving-average"))]
mod tests {
    use super::*;

    #[test]
    fn both_smooth_noise() {
        let mut ema = EmaFilter::new();
        let mut ma = MovingAvgFilter::<5>::new();

        let noisy = [1.0, 1.1, 0.9, 1.05, 0.95, 1.0];

        let ema_outputs = noisy.map(|x| ema.apply(x, 0.3));
        let ma_outputs = noisy.map(|x| ma.apply(x));

        assert!(ema_outputs.iter().all(|&x| (0.9..=1.1).contains(&x)));
        assert!(ma_outputs.iter().all(|&x| (0.9..=1.1).contains(&x)));
    }

    #[test]
    fn ema_responds_faster_than_ma() {
        let mut ema = EmaFilter::new();
        let mut ma = MovingAvgFilter::<8>::new();

        ema.apply(0.0, 0.5);
        for _ in 0..8 {
            ma.apply(0.0);
        }

        // Step to 1.0: EMA with alpha 0.5 responds faster than an 8-sample window
        assert!(ema.apply(1.0, 0.5) > ma.apply(1.0));
    }
}
