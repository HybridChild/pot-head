mod common;
use common::output_after;

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn without_slack() {
    static CONFIG: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Start at midpoint
    let output1 = output_after(&mut pot, 2048);
    assert!((output1 - 0.5).abs() < 0.001);

    // Small change should pass through (no slack blocking it)
    let output2 = output_after(&mut pot, 2049);
    assert!(
        output2 > output1,
        "Small changes should pass through without slack"
    );

    // Another small change should also pass through
    let output3 = output_after(&mut pot, 2050);
    assert!(
        output3 > output2,
        "Every change should update without slack"
    );
}

#[test]
fn slack_of_zero_reports_every_change() {
    static CONFIG: Config<u16> = Config::new(Input::new(0, 1000).slack(0.0), Output::u16(0, 1000));

    let mut pot = PotHead::new(&CONFIG);
    for reading in [500, 501, 500, 499, 0] {
        assert_eq!(pot.process(reading), Some(reading));
        assert_eq!(pot.process(reading), None);
    }
}

#[test]
fn slack_with_different_types() {
    // Test u8 -> i16
    static CONFIG: Config<i16> = Config::new(Input::new(0, 255).slack(0.2), Output::i16(-100, 100));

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
    static LINEAR: Config<u8> = Config::new(Input::new(0, 4095).slack(0.02), Output::u8(0, 127));
    static LOGARITHMIC: Config<u8> = Config::new(
        Input::new(0, 4095).slack(0.02),
        Output::u8(0, 127).logarithmic(),
    );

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
    static CONFIG: Config<u16> = Config::new(Input::new(0, 1000).slack(0.02), Output::u16(0, 1000));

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
fn the_slack_measures_knob_travel_through_a_curve() {
    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 1000).slack(0.1),
        Output::f32(0.0, 1.0).logarithmic(),
    );

    let mut pot = PotHead::new(&CONFIG);

    // 6% of travel near the bottom moves the output by only 1.4% of its range.
    pot.process(100);
    let before = pot.output();
    let after = pot.process(160).expect("the knob moved past the slack");
    assert!(after - before < 0.05);

    // 4% of travel near the top would move it by 10%.
    assert!(pot.process(950).is_some());
    assert_eq!(pot.process(910), None);
}
