mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn test_pothead_with_no_hysteresis() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Start at midpoint
    let output1 = output_after(&mut pot, 2048);
    assert!((output1 - 0.5).abs() < 0.001);

    // Small change should pass through (no hysteresis blocking it)
    let output2 = output_after(&mut pot, 2049);
    assert!(
        output2 > output1,
        "Small changes should pass through with no hysteresis"
    );

    // Another small change should also pass through
    let output3 = output_after(&mut pot, 2050);
    assert!(
        output3 > output2,
        "Every change should update with no hysteresis"
    );
}

#[test]
fn test_pothead_with_change_threshold() {
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).change_threshold(0.05);

    let mut pot = PotHead::new(&CONFIG);

    // Initial value
    let initial = output_after(&mut pot, 2048); // ~50%
    assert!((initial - 0.5).abs() < 0.001);

    // Small change (< 5%) should be ignored
    let output = output_after(&mut pot, 2150); // ~52.5% - change of 2.5%
    assert_eq!(output, initial, "Small change should be ignored");

    // Large change (> 5%) should update
    // Need 5% of 4095 = ~205 units change
    let output = output_after(&mut pot, 2300); // ~56.2% - change of 6.2%
    assert!(output != initial, "Output should have changed");
    assert!((output - 0.562).abs() < 0.001);

    // Small change from new value should be ignored
    let prev_output = output;
    let output = output_after(&mut pot, 2400); // ~58.6% - change of 2.4%
    assert_eq!(output, prev_output, "Small change should be ignored");

    // Another large change should update
    let output = output_after(&mut pot, 2800); // ~68.4% - change of 12.2%
    assert!(output != prev_output, "Output should have changed");
    assert!((output - 0.684).abs() < 0.001);
}

#[test]
fn test_pothead_with_schmitt_trigger() {
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).schmitt_trigger(0.6, 0.4);

    let mut pot = PotHead::new(&CONFIG);

    // Start below falling threshold - should output falling value
    let output = output_after(&mut pot, 1000); // ~24%
    assert_near(output, 0.4);

    // Move between thresholds - should stay at falling value
    let output = output_after(&mut pot, 2048); // ~50%
    assert_near(output, 0.4);

    // Cross rising threshold - should switch to rising value
    let output = output_after(&mut pot, 2700); // ~66%
    assert_near(output, 0.6);

    // Move between thresholds - should stay at rising value
    let output = output_after(&mut pot, 2048); // ~50%
    assert_near(output, 0.6);

    // Cross falling threshold - should switch to falling value
    let output = output_after(&mut pot, 1500); // ~37%
    assert_near(output, 0.4);
}

#[test]
fn test_hysteresis_with_different_types() {
    // Test u8 -> i16
    static CONFIG: Config<u8, i16> =
        Config::new(Input::u8(0, 255), Output::i16(-100, 100)).change_threshold(0.1);

    let mut pot = PotHead::new(&CONFIG);

    // Initial value at center
    let output = output_after(&mut pot, 127); // ~50%
    assert_eq!(output, 0);

    // Small change should be ignored
    let output = output_after(&mut pot, 140); // ~55%
    assert_eq!(output, 0);

    // Large change should update
    let output = output_after(&mut pot, 180); // ~70%
    assert_ne!(output, 0);
    assert!((output - 40).abs() < 2); // ~40
}
