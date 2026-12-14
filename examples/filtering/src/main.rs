//! Demonstrates noise filtering with pot-head
//!
//! This example shows how to use EMA and Moving Average filters
//! to smooth noisy ADC readings.

use pot_head::{Config, Input, Output, PotHead};

static NO_FILTER_CONFIG: Config<u16, u16> = Config::new(Input::u16(0, 4095), Output::u16(0, 4095));

static MA_FILTER_CONFIG: Config<u16, u16, 5> =
    Config::new(Input::u16(0, 4095), Output::u16(0, 4095)).moving_average();

static EMA_FILTER_CONFIG: Config<u16, u16> =
    Config::new(Input::u16(0, 4095), Output::u16(0, 4095)).ema(0.3);

static FILTER_HYSTERESIS_CONFIG: Config<u16, u16> =
    Config::new(Input::u16(0, 4095), Output::u16(0, 4095))
        .ema(0.3)
        .change_threshold(0.01);

fn main() {
    println!("=== pot-head Filtering Examples ===\n");

    let noisy_samples = [2048, 2100, 2000, 2080, 1990, 2050, 2020, 2060];

    // Example 1: No Filter (for comparison)
    println!("1. No Filter (raw passthrough)");
    let mut pot = PotHead::new(&NO_FILTER_CONFIG);

    println!("   Input → Output");
    for &sample in &noisy_samples {
        let held = if pot.process(sample).is_some() {
            ""
        } else {
            "  (held)"
        };
        println!("   {:4} → {:4}{}", sample, pot.output(), held);
    }
    println!();

    // Example 2: Moving Average Filter
    println!("2. Moving Average Filter (window=5)");
    let mut pot = PotHead::new(&MA_FILTER_CONFIG);

    // Simulate noisy readings
    println!("   Input → Output (filtered)");
    for &sample in &noisy_samples {
        let held = if pot.process(sample).is_some() {
            ""
        } else {
            "  (held)"
        };
        println!("   {:4} → {:4}{}", sample, pot.output(), held);
    }
    println!();

    // Example 3: EMA Filter (Exponential Moving Average)
    println!("3. EMA Filter (alpha=0.3)");
    let mut pot = PotHead::new(&EMA_FILTER_CONFIG);

    // Simulate noisy readings around 2048 (50%)
    println!("   Input → Output (filtered)");
    for &sample in &noisy_samples {
        let held = if pot.process(sample).is_some() {
            ""
        } else {
            "  (held)"
        };
        println!("   {:4} → {:4}{}", sample, pot.output(), held);
    }
    println!();

    // Example 4: Filter + Hysteresis
    println!("4. EMA Filter + 1% Threshold hysteresis");
    let mut pot = PotHead::new(&FILTER_HYSTERESIS_CONFIG);

    println!("   Combining smooth filtering with change threshold");
    println!("   Small changes ignored, large changes smoothed");
    println!("   Input → Output");

    for &sample in &noisy_samples {
        let held = if pot.process(sample).is_some() {
            ""
        } else {
            "  (held)"
        };
        println!("   {:4} → {:4}{}", sample, pot.output(), held);
    }
}
