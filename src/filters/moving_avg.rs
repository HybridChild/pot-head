/// Simple moving average over the last `W` samples.
///
/// Keeps a running sum, so a call costs the same whatever `W` is, except that each time the buffer wraps the sum is recomputed from the buffer. Without that, `f32` rounding in the running sum accumulates without bound.
#[derive(Debug, Clone)]
pub(crate) struct MovingAvgFilter<const W: usize> {
    buffer: [f32; W],
    sum: f32,
    index: usize,
    count: usize,
}

impl<const W: usize> MovingAvgFilter<W> {
    /// Create an empty moving average filter. `W` must be greater than 0.
    pub const fn new() -> Self {
        debug_assert!(W > 0, "MovingAvgFilter window must be > 0");

        Self {
            buffer: [0.0; W],
            sum: 0.0,
            index: 0,
            count: 0,
        }
    }

    /// Apply moving average filter
    ///
    /// Averages the last `W` samples. Until `W` samples have arrived, averages all samples received so far.
    pub fn apply(&mut self, input: f32) -> f32 {
        if self.count == W {
            self.sum -= self.buffer[self.index];
        } else {
            self.count += 1;
        }

        self.buffer[self.index] = input;
        self.sum += input;

        self.index += 1;
        if self.index == W {
            self.index = 0;
            self.sum = self.buffer.iter().sum();
        }

        self.sum / self.count as f32
    }
}

impl<const W: usize> Default for MovingAvgFilter<W> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_call_returns_input() {
        let mut filter = MovingAvgFilter::<4>::new();
        assert_eq!(filter.apply(0.5), 0.5);
    }

    #[test]
    fn averages_samples() {
        let mut filter = MovingAvgFilter::<3>::new();

        filter.apply(1.0);
        filter.apply(2.0);
        let avg = filter.apply(3.0);

        // Average of [1.0, 2.0, 3.0] = 2.0
        assert!((avg - 2.0).abs() < 1e-6);
    }

    #[test]
    fn circular_buffer_wraps() {
        let mut filter = MovingAvgFilter::<3>::new();

        filter.apply(1.0);
        filter.apply(2.0);
        filter.apply(3.0);
        let avg = filter.apply(4.0);

        // Buffer now contains [4.0, 2.0, 3.0]
        // Average = 3.0
        assert!((avg - 3.0).abs() < 1e-6);
    }

    #[test]
    fn smooths_noise() {
        let mut filter = MovingAvgFilter::<4>::new();

        let samples = [1.0, 1.1, 0.9, 1.0];
        let mut last = 0.0;

        for &sample in &samples {
            last = filter.apply(sample);
        }

        // Last output should be average of all samples
        let expected = (1.0 + 1.1 + 0.9 + 1.0) / 4.0;
        assert!((last - expected).abs() < 1e-6);
    }

    #[test]
    fn running_sum_does_not_drift() {
        let mut filter = MovingAvgFilter::<4>::new();

        // A slow sweep: the case where an uncorrected f32 running sum drifts furthest.
        let mut last = 0.0;
        let mut window = [0.0f32; 4];
        for i in 0..2_000_000u32 {
            let x = (i as f32 * 1e-4).sin() * 0.5 + 0.5;
            window[(i % 4) as usize] = x;
            last = filter.apply(x);
        }

        let exact = window.iter().sum::<f32>() / 4.0;
        assert!((last - exact).abs() < 1e-6, "{last} vs {exact}");
    }

    #[test]
    fn averages_samples_received_until_full() {
        let mut filter = MovingAvgFilter::<4>::new();

        assert_eq!(filter.apply(1.0), 1.0);
        assert_eq!(filter.apply(2.0), 1.5);
        assert_eq!(filter.apply(3.0), 2.0);
        assert_eq!(filter.apply(4.0), 2.5);
    }

    #[test]
    fn window_slides() {
        let mut filter = MovingAvgFilter::<3>::new();

        filter.apply(1.0);
        filter.apply(2.0);
        filter.apply(3.0);

        // Buffer: [6.0, 2.0, 3.0]
        let out1 = filter.apply(6.0);
        assert!((out1 - 3.666666).abs() < 0.001);

        // Buffer: [6.0, 9.0, 3.0]
        let out2 = filter.apply(9.0);
        assert!((out2 - 6.0).abs() < 0.001);
    }

    #[test]
    fn constant_input() {
        let mut filter = MovingAvgFilter::<5>::new();

        for _ in 0..10 {
            let out = filter.apply(0.42);
            assert!((out - 0.42).abs() < 1e-6);
        }
    }

    #[test]
    fn filters_spike() {
        let mut filter = MovingAvgFilter::<5>::new();

        for _ in 0..4 {
            filter.apply(1.0);
        }

        // Buffer: [1.0, 1.0, 1.0, 1.0, 5.0]
        let out = filter.apply(5.0);
        assert!((out - 1.8).abs() < 0.001);
    }

    #[test]
    fn step_response() {
        let mut filter = MovingAvgFilter::<4>::new();

        for _ in 0..4 {
            filter.apply(0.0);
        }

        // Step from 0.0 to 1.0
        assert!((filter.apply(1.0) - 0.25).abs() < 0.001);
        assert!((filter.apply(1.0) - 0.5).abs() < 0.001);
        assert!((filter.apply(1.0) - 0.75).abs() < 0.001);
        assert!((filter.apply(1.0) - 1.0).abs() < 0.001);
    }
}
