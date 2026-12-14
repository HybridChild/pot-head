/// Moving average over the last `W` Q15 samples, with an exact integer running sum.
///
/// The first sample fills the whole window, so the average always divides by the constant `W`, which compiles to a multiply or a shift rather than a run-time division.
#[derive(Debug, Clone, Copy)]
pub(crate) struct MovingAvgFilter<const W: usize> {
    buffer: [u16; W],
    sum: u32,
    index: usize,
    seeded: bool,
}

impl<const W: usize> MovingAvgFilter<W> {
    /// An empty filter. `Config::moving_average` guarantees `0 < W <= 65536`, so the sum fits a `u32`.
    pub const fn new() -> Self {
        Self {
            buffer: [0; W],
            sum: 0,
            index: 0,
            seeded: false,
        }
    }

    /// Fill the window with `value`.
    pub fn seed(&mut self, value: u16) {
        self.buffer = [value; W];
        self.sum = value as u32 * W as u32;
        self.index = 0;
        self.seeded = true;
    }

    /// Add `input` and return the average of the last `W` samples, rounded to nearest.
    #[inline]
    pub fn apply(&mut self, input: u16) -> u16 {
        if !self.seeded {
            self.seed(input);
            return input;
        }

        self.sum = self.sum - self.buffer[self.index] as u32 + input as u32;
        self.buffer[self.index] = input;
        self.index += 1;
        if self.index == W {
            self.index = 0;
        }

        ((self.sum + W as u32 / 2) / W as u32) as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_sample_fills_the_window() {
        let mut filter = MovingAvgFilter::<4>::new();
        assert_eq!(filter.apply(1000), 1000);
        assert_eq!(filter.apply(2000), 1250);
        assert_eq!(filter.apply(3000), 1750);
        assert_eq!(filter.apply(4000), 2500);
        assert_eq!(filter.apply(5000), 3500);
    }

    #[test]
    fn window_slides() {
        let mut filter = MovingAvgFilter::<3>::new();
        filter.apply(0);
        for x in [300, 600, 900] {
            filter.apply(x);
        }
        assert_eq!(filter.apply(1200), 900);
        assert_eq!(filter.apply(1500), 1200);
    }

    #[test]
    fn filters_a_spike() {
        let mut filter = MovingAvgFilter::<5>::new();
        filter.apply(1000);
        assert_eq!(filter.apply(6000), 2000);
    }

    #[test]
    fn step_response() {
        let mut filter = MovingAvgFilter::<4>::new();
        filter.apply(0);
        assert_eq!(filter.apply(4000), 1000);
        assert_eq!(filter.apply(4000), 2000);
        assert_eq!(filter.apply(4000), 3000);
        assert_eq!(filter.apply(4000), 4000);
    }

    #[test]
    fn seed_replaces_the_history() {
        let mut filter = MovingAvgFilter::<4>::new();
        for _ in 0..4 {
            filter.apply(0);
        }
        filter.seed(8000);
        assert_eq!(filter.apply(8000), 8000);
    }

    #[test]
    fn sum_stays_exact_over_a_long_sweep() {
        let mut filter = MovingAvgFilter::<7>::new();
        let mut window = [0u32; 7];
        let mut output = 0;
        for i in 0..1_000_000u32 {
            let x = ((i as u64 * 7919) % 32769) as u16;
            if i == 0 {
                window = [x as u32; 7];
            } else {
                window[((i - 1) % 7) as usize] = x as u32;
            }
            output = filter.apply(x);
        }
        let exact = (window.iter().sum::<u32>() + 3) / 7;
        assert_eq!(output as u32, exact);
    }
}
