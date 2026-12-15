/// Exponential moving average of one ADC channel; each reading weighs 1/4.
///
/// The weight suits the demo, which reads its knob about ten times a second. An application reading its ADC faster wants a smaller one.
pub struct Ema {
    sum: u32,
}

impl Ema {
    const SHIFT: u32 = 2;

    pub fn new(reading: u16) -> Self {
        Self {
            sum: (reading as u32) << Self::SHIFT,
        }
    }

    pub fn update(&mut self, reading: u16) -> u16 {
        self.sum = self.sum - (self.sum >> Self::SHIFT) + reading as u32;
        (self.sum >> Self::SHIFT) as u16
    }
}
