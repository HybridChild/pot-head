/// Exponential Moving Average filter state
#[derive(Debug, Clone, Copy)]
pub(crate) struct EmaFilter {
    previous: f32,
    initialized: bool,
}

impl EmaFilter {
    /// Create new EMA filter with uninitialized state
    pub const fn new() -> Self {
        Self {
            previous: 0.0,
            initialized: false,
        }
    }

    /// Apply EMA filter: output = alpha * input + (1 - alpha) * previous
    ///
    /// First call initializes the filter to the input value.
    pub fn apply(&mut self, input: f32, alpha: f32) -> f32 {
        debug_assert!(
            alpha > 0.0 && alpha <= 1.0,
            "EMA alpha must be in range (0.0, 1.0], got {}",
            alpha
        );

        if !self.initialized {
            self.previous = input;
            self.initialized = true;
            return input;
        }

        let output = alpha * input + (1.0 - alpha) * self.previous;
        self.previous = output;
        output
    }

    /// Reset filter state, seeding it to a known value.
    ///
    /// The next `apply()` call will start from `value` rather than cold-starting at 0. Only `PotHead::attach` needs it, so it exists only with the `grab-mode` feature.
    #[cfg(feature = "grab-mode")]
    pub fn reset(&mut self, value: f32) {
        self.previous = value;
        self.initialized = true;
    }
}

impl Default for EmaFilter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_call_returns_input() {
        let mut filter = EmaFilter::new();
        assert_eq!(filter.apply(0.5, 0.3), 0.5);
    }

    #[test]
    fn applies_smoothing() {
        let mut filter = EmaFilter::new();
        filter.apply(0.0, 0.3);

        // Step input from 0.0 to 1.0
        let output = filter.apply(1.0, 0.3);
        // output = 0.3 * 1.0 + 0.7 * 0.0 = 0.3
        assert!((output - 0.3).abs() < 1e-6);
    }

    #[test]
    fn lower_alpha_more_smoothing() {
        let mut filter_low = EmaFilter::new();
        let mut filter_high = EmaFilter::new();

        filter_low.apply(0.0, 0.1);
        filter_high.apply(0.0, 0.9);

        let out_low = filter_low.apply(1.0, 0.1);
        let out_high = filter_high.apply(1.0, 0.9);

        // Higher alpha should respond more to new input
        assert!(out_high > out_low);
    }

    #[cfg(feature = "grab-mode")]
    #[test]
    fn reset_seeds_to_value() {
        let mut filter = EmaFilter::new();
        filter.apply(0.5, 0.3);
        filter.apply(0.7, 0.3);

        filter.reset(0.8);

        // After reset, first call starts from seeded value (0.3 * 1.0 + 0.7 * 0.8)
        let expected = 0.3 * 1.0 + 0.7 * 0.8;
        assert!((filter.apply(1.0, 0.3) - expected).abs() < 1e-6);
    }

    #[test]
    fn step_response() {
        let mut filter = EmaFilter::new();
        filter.apply(0.0, 0.5);

        // Step from 0.0 to 1.0
        let out1 = filter.apply(1.0, 0.5);
        assert!((out1 - 0.5).abs() < 1e-6, "Expected 0.5, got {}", out1);

        let out2 = filter.apply(1.0, 0.5);
        assert!((out2 - 0.75).abs() < 1e-6, "Expected 0.75, got {}", out2);
    }

    #[test]
    fn converges_to_constant() {
        let mut filter = EmaFilter::new();
        filter.apply(0.0, 0.3);

        let mut output = 0.0;
        for _ in 0..100 {
            output = filter.apply(1.0, 0.3);
        }

        assert!((output - 1.0).abs() < 0.01);
    }

    #[test]
    fn alpha_1_does_not_filter() {
        let mut filter = EmaFilter::new();
        filter.apply(0.0, 1.0);

        assert_eq!(filter.apply(0.5, 1.0), 0.5);
        assert_eq!(filter.apply(0.9, 1.0), 0.9);
    }

    #[test]
    fn filters_noise() {
        let mut filter = EmaFilter::new();

        // Noisy signal around 0.5
        let noisy = [0.5, 0.6, 0.4, 0.55, 0.45, 0.52];
        let filtered = noisy.map(|sample| filter.apply(sample, 0.2));

        assert!(variance(&filtered) < variance(&noisy));
    }

    fn variance(data: &[f32]) -> f32 {
        let mean = data.iter().sum::<f32>() / data.len() as f32;
        data.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / data.len() as f32
    }
}
