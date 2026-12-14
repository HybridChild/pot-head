mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn test_pothead_with_ema_filter() {
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(0.3);

    let mut pot = PotHead::new(&CONFIG);

    // First value initializes filter
    let out1 = output_after(&mut pot, 0);
    assert_eq!(out1, 0.0);

    // Step to max - should be smoothed
    let out2 = output_after(&mut pot, 4095);
    // With alpha=0.3: 0.3 * 1.0 + 0.7 * 0.0 = 0.3
    assert!((out2 - 0.3).abs() < 0.001, "Expected ~0.3, got {}", out2);

    // Another step - continues smoothing
    let out3 = output_after(&mut pot, 4095);
    // 0.3 * 1.0 + 0.7 * 0.3 = 0.51
    assert!((out3 - 0.51).abs() < 0.01, "Expected ~0.51, got {}", out3);
}

#[cfg(feature = "moving-average")]
#[test]
fn test_pothead_with_moving_average_filter() {
    static CONFIG: Config<u16, f32, 3> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).moving_average();

    let mut pot = PotHead::new(&CONFIG);

    // The first reading fills the window
    assert_eq!(output_after(&mut pot, 0), 0.0); // [0.0, 0.0, 0.0]
    assert_near(output_after(&mut pot, 30), 0.1); // [0.0, 0.0, 0.3]
    assert_near(output_after(&mut pot, 60), 0.3); // [0.0, 0.3, 0.6]

    // Window slides
    let out = output_after(&mut pot, 90); // [0.3, 0.6, 0.9]
    assert!((out - 0.6).abs() < 0.001, "Expected 0.6, got {}", out);
}

#[test]
fn test_filter_smooths_noisy_input() {
    static CONFIG: Config<u16, u16> =
        Config::new(Input::u16(0, 1000), Output::u16(0, 1000)).ema(0.2);

    let mut pot = PotHead::new(&CONFIG);

    // Noisy readings around 500
    let noisy_samples = [500, 510, 490, 505, 495, 500, 498, 502];
    let mut outputs = Vec::new();

    for &sample in &noisy_samples {
        outputs.push(output_after(&mut pot, sample));
    }

    // Output should be less noisy than input
    // Calculate variance of last few outputs
    let output_slice = &outputs[outputs.len() - 4..];
    let mean: f32 = output_slice.iter().map(|&x| x as f32).sum::<f32>() / 4.0;
    let variance: f32 = output_slice
        .iter()
        .map(|&x| {
            let diff = x as f32 - mean;
            diff * diff
        })
        .sum::<f32>()
        / 4.0;

    // Variance should be relatively small due to filtering
    assert!(
        variance < 20.0,
        "Variance {} too high - filtering not working",
        variance
    );
}

#[test]
fn test_no_filter_passes_through() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // No filtering - direct mapping
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert_near(output_after(&mut pot, 50), 0.5);
    assert_eq!(output_after(&mut pot, 100), 1.0);
}

#[test]
fn test_filter_combined_with_hysteresis() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .ema(0.5)
        .change_threshold(0.1);

    let mut pot = PotHead::new(&CONFIG);

    // Initialize at midpoint
    let initial = output_after(&mut pot, 500);
    assert!((initial - 0.5).abs() < 0.001);

    // Small change - filtered but still below hysteresis threshold
    let out2 = output_after(&mut pot, 550); // Filtered to ~0.525, below 0.1 threshold
    // Should stay at 0.5 due to hysteresis
    assert_eq!(out2, initial);

    // Large change - exceeds hysteresis after filtering
    let out3 = output_after(&mut pot, 800);
    assert!(out3 > initial);
}
