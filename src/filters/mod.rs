//! Noise filters, applied to the normalized Q15 reading before the curve.

mod ema;

#[cfg(feature = "moving-average")]
mod moving_avg;

use ema::EmaFilter;

#[cfg(feature = "moving-average")]
use moving_avg::MovingAvgFilter;

/// The configured noise filter. `Config` sets the window of a moving average in its type parameter `W`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Filter {
    /// No filtering.
    None,
    /// Exponential moving average with `alpha` in Q15, above 0.
    Ema { alpha: u16 },
    /// Moving average over `W` samples.
    #[cfg(feature = "moving-average")]
    MovingAverage,
}

/// Runtime state of the configured noise filter.
#[derive(Debug, Clone, Copy)]
pub(crate) enum FilterState<const W: usize> {
    None,
    Ema(EmaFilter),
    #[cfg(feature = "moving-average")]
    MovingAverage(MovingAvgFilter<W>),
}

impl<const W: usize> FilterState<W> {
    /// The state for `filter`, with nothing filtered yet.
    pub const fn new(filter: Filter) -> Self {
        match filter {
            Filter::None => FilterState::None,
            Filter::Ema { .. } => FilterState::Ema(EmaFilter::new()),
            #[cfg(feature = "moving-average")]
            Filter::MovingAverage => FilterState::MovingAverage(MovingAvgFilter::new()),
        }
    }

    #[inline]
    pub fn apply(&mut self, filter: Filter, value: u16) -> u16 {
        match (self, filter) {
            (FilterState::Ema(state), Filter::Ema { alpha }) => state.apply(value, alpha),
            #[cfg(feature = "moving-average")]
            (FilterState::MovingAverage(state), _) => state.apply(value),
            _ => value,
        }
    }

    /// Seed the filter with `value`, so its history does not ramp from an old position.
    #[cfg(feature = "grab-mode")]
    pub fn seed(&mut self, value: u16) {
        match self {
            FilterState::None => {}
            FilterState::Ema(state) => state.reset(value),
            #[cfg(feature = "moving-average")]
            FilterState::MovingAverage(state) => state.seed(value),
        }
    }
}

#[cfg(all(test, feature = "moving-average"))]
mod tests {
    use super::*;
    use crate::fixed::{ONE, from_fraction};

    #[test]
    fn ema_responds_faster_than_a_long_window() {
        let mut ema = EmaFilter::new();
        let mut ma = MovingAvgFilter::<8>::new();
        ema.apply(0, ONE / 2);
        ma.apply(0);

        assert!(ema.apply(ONE, ONE / 2) > ma.apply(ONE));
    }

    #[test]
    fn both_stay_within_the_noise() {
        let mut ema = EmaFilter::new();
        let mut ma = MovingAvgFilter::<5>::new();
        let noisy = [16384, 17000, 15800, 16700, 16000, 16384];

        for x in noisy {
            let e = ema.apply(x, from_fraction(0.3));
            let m = ma.apply(x);
            assert!((15800..=17000).contains(&e));
            assert!((15800..=17000).contains(&m));
        }
    }
}
