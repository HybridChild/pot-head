//! An `Output` applies its curve. The curve's shape and accuracy are unit-tested in `src/curves.rs` and `src/output.rs`.

mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead, SnapZone};

#[test]
fn a_new_config_is_linear() {
    static CONFIG: Config<f32> = Config::new(Input::new(0, 100), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    assert_near(output_after(&mut pot, 50), 0.5);
}

#[test]
fn logarithmic_applies_the_audio_taper() {
    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0).logarithmic());

    let mut pot = PotHead::new(&CONFIG);

    // (0.5 + 5 · 0.5³) / 6
    assert_near(output_after(&mut pot, 50), 0.1875);
}

/// Assert that an exponential `f32` output is within 0.02% of `expected`.
#[track_caller]
fn assert_ratio_near(actual: f32, expected: f32) {
    assert!(
        (actual / expected - 1.0).abs() <= 0.0002,
        "expected {expected} within 0.02%, got {actual}"
    );
}

static CUTOFF: Config<f32> = Config::new(
    Input::new(0, 1000),
    Output::f32(20.0, 20_000.0).exponential(),
);

#[test]
fn exponential_multiplies_by_the_same_factor_over_equal_travel() {
    let mut pot = PotHead::new(&CUTOFF);

    assert_eq!(output_after(&mut pot, 0), 20.0);
    assert_ratio_near(output_after(&mut pot, 250), 112.468);
    assert_ratio_near(output_after(&mut pot, 500), 632.456);
    assert_ratio_near(output_after(&mut pot, 750), 3556.56);
    assert_eq!(output_after(&mut pot, 1000), 20_000.0);
}

#[test]
fn exponential_shows_every_step_of_the_knob_at_the_bottom() {
    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 4095),
        Output::f32(20.0, 20_000.0).exponential(),
    );

    let mut pot = PotHead::new(&CONFIG);
    for reading in 0..=100 {
        assert!(pot.process(reading).is_some(), "no change at {reading}");
    }
}

#[test]
fn exponential_integer_output_is_rounded() {
    static CONFIG: Config<u16> =
        Config::new(Input::new(0, 1000), Output::u16(20, 20_000).exponential());

    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(output_after(&mut pot, 0), 20);
    assert_eq!(output_after(&mut pot, 500), 632);
    assert_eq!(output_after(&mut pot, 1000), 20_000);
}

#[test]
fn an_exponential_output_snaps_to_its_exact_target() {
    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 1000),
        Output::f32(20.0, 20_000.0)
            .exponential()
            .snap_zones(&[SnapZone::new(1000.0, 50.0)]),
    );

    let mut pot = PotHead::new(&CONFIG);
    // 1 kHz is at 56.6% of the travel
    assert_eq!(output_after(&mut pot, 566), 1000.0);
    assert_ratio_near(output_after(&mut pot, 500), 632.456);
}

#[test]
fn a_knob_grabs_an_exponential_output_by_crossing_it() {
    let mut pot = PotHead::new(&CUTOFF);
    pot.set_output(440.0);

    assert_eq!(pot.process(400), None);
    assert_eq!(pot.output(), 440.0);
    assert!(pot.process(500).is_some());
    assert_ratio_near(pot.output(), 632.456);
}

/// The margin that FEATURES.md gives for a zone that always snaps a knob resting on its target.
#[test]
fn a_zone_as_wide_as_the_slack_needs_always_snaps() {
    // 1000 · (1000^0.01 − 1) is 71.5
    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 10_000).slack(0.02),
        Output::f32(20.0, 20_000.0)
            .exponential()
            .snap_zones(&[SnapZone::new(1000.0, 71.8)]),
    );

    // 1 kHz is at 56.632% of the travel. The knob arrives on it from either side.
    for start in [2000, 8000] {
        let mut pot = PotHead::new(&CONFIG);
        pot.process(start);
        assert_eq!(output_after(&mut pot, 5663), 1000.0, "from {start}");
    }
}

#[test]
fn a_reversed_pot_keeps_the_taper() {
    static RISING: Config<f32> =
        Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0).logarithmic());
    static REVERSED: Config<f32> =
        Config::new(Input::new(4095, 0), Output::f32(0.0, 1.0).logarithmic());

    let mut rising = PotHead::new(&RISING);
    let mut reversed = PotHead::new(&REVERSED);
    for reading in 0..=4095 {
        let expected = output_after(&mut rising, reading);
        assert_eq!(output_after(&mut reversed, 4095 - reading), expected);
    }
}
