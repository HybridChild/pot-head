mod common;
use common::output_after;

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn without_change_threshold() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Start at midpoint
    let output1 = output_after(&mut pot, 2048);
    assert!((output1 - 0.5).abs() < 0.001);

    // Small change should pass through (no threshold blocking it)
    let output2 = output_after(&mut pot, 2049);
    assert!(
        output2 > output1,
        "Small changes should pass through without a threshold"
    );

    // Another small change should also pass through
    let output3 = output_after(&mut pot, 2050);
    assert!(
        output3 > output2,
        "Every change should update without a threshold"
    );
}

#[test]
fn change_threshold_of_zero_reports_every_change() {
    static CONFIG: Config<u16> =
        Config::new(Input::u16(0, 1000), Output::u16(0, 1000)).change_threshold(0.0);

    let mut pot = PotHead::new(&CONFIG);
    for reading in [500, 501, 500, 499, 0] {
        assert_eq!(pot.process(reading), Some(reading));
        assert_eq!(pot.process(reading), None);
    }
}

#[test]
fn with_change_threshold() {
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
fn change_threshold_with_different_types() {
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

#[test]
fn a_slow_sweep_reaches_both_ends() {
    static LINEAR: Config<u16, u8> =
        Config::new(Input::u16(0, 4095), Output::u8(0, 127)).change_threshold(0.01);
    static LOGARITHMIC: Config<u16, u8> = Config::new(Input::u16(0, 4095), Output::u8(0, 127))
        .logarithmic()
        .change_threshold(0.01);

    for config in [&LINEAR, &LOGARITHMIC] {
        let mut pot = PotHead::new(config);
        for reading in 0..=4095 {
            pot.process(reading);
        }
        assert_eq!(pot.output(), 127);

        for reading in (0..=4095).rev() {
            pot.process(reading);
        }
        assert_eq!(pot.output(), 0);
    }
}

#[test]
fn noise_at_an_end_is_held() {
    static CONFIG: Config<u16> =
        Config::new(Input::u16(0, 1000), Output::u16(0, 1000)).change_threshold(0.01);

    let mut pot = PotHead::new(&CONFIG);
    pot.process(995);
    assert_eq!(pot.process(1000), Some(1000));
    for reading in [995, 1000, 992, 1000] {
        assert_eq!(pot.process(reading), None);
    }

    pot.process(5);
    assert_eq!(pot.process(0), Some(0));
    for reading in [5, 0, 8, 0] {
        assert_eq!(pot.process(reading), None);
    }
}

#[test]
fn the_threshold_measures_knob_travel_through_a_curve() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .logarithmic()
        .change_threshold(0.05);

    let mut pot = PotHead::new(&CONFIG);

    // 6% of travel near the bottom moves the output by only 1.4% of its range.
    pot.process(100);
    let before = pot.output();
    let after = pot.process(160).expect("the knob moved past the threshold");
    assert!(after - before < 0.05);

    // 4% of travel near the top would move it by 10%.
    assert!(pot.process(950).is_some());
    assert_eq!(pot.process(910), None);
}
