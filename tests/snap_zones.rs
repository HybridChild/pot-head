mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead, SnapZone};

#[test]
fn a_zone_outputs_its_target_exactly() {
    // 0 dB lies between two of the pipeline's levels on each of these ranges
    static ZERO_DB: [SnapZone<f32>; 1] = [SnapZone::new(0.0, 1.0)];
    static NARROW: Config<f32> =
        Config::new(Input::new(0, 4095), Output::f32(-60.0, 6.0)).snap_zones(&ZERO_DB);
    static WIDE: Config<f32> =
        Config::new(Input::new(0, 4095), Output::f32(-80.0, 6.0)).snap_zones(&ZERO_DB);
    static REVERSED: Config<f32> =
        Config::new(Input::new(0, 4095), Output::f32(6.0, -60.0)).snap_zones(&ZERO_DB);

    for config in [&NARROW, &WIDE, &REVERSED] {
        let mut pot = PotHead::new(config);
        let mut snapped = 0;
        for reading in 0..=4095 {
            let output = output_after(&mut pot, reading);
            if pot.physical_position().abs() <= 1.0 {
                assert_eq!(output, 0.0, "at {reading}");
                snapped += 1;
            } else {
                assert_eq!(output, pot.physical_position(), "at {reading}");
            }
        }
        assert!(snapped > 0);
    }
}

#[test]
fn an_integer_zone_covers_the_values_within_its_margin() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 127), Output::u8(0, 127))
        .snap_zones(&[SnapZone::new(64, 2), SnapZone::new(127, 3)]);
    static REVERSED: Config<i8> = Config::new(Input::new(0, 200), Output::i8(100, -100))
        .snap_zones(&[SnapZone::new(0, 5), SnapZone::new(-100, 5)]);

    let mut pot = PotHead::new(&MIDI);
    for reading in 0..=127 {
        let expected = match reading {
            62..=66 => 64,
            124..=127 => 127,
            _ => reading,
        };
        assert_eq!(output_after(&mut pot, reading), expected);
    }

    let mut pot = PotHead::new(&REVERSED);
    for reading in 0..=200 {
        let expected = match 100 - reading {
            -5..=5 => 0,
            -100..=-95 => -100,
            value => value,
        };
        assert_eq!(i32::from(output_after(&mut pot, reading)), expected);
    }
}

#[test]
fn snap_zone_basic() {
    static SNAP_ZONES: [SnapZone<f32>; 1] = [
        SnapZone::new(0.0, 0.05), // Snap to 0% within ±5%
    ];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Within snap zone - should snap to 0.0
    let result = output_after(&mut pot, 2); // 2% of range
    assert_eq!(result, 0.0, "Should snap to 0.0");

    let result = output_after(&mut pot, 5); // 5% of range
    assert_eq!(result, 0.0, "Should snap to 0.0 at boundary");

    // Outside snap zone - should pass through
    let result = output_after(&mut pot, 10); // 10% of range
    assert!(
        (result - 0.1).abs() < 0.01,
        "Should be ~0.1, got {}",
        result
    );
}

#[test]
fn multiple_snap_zones() {
    static SNAP_ZONES: [SnapZone<f32>; 3] = [
        SnapZone::new(0.0, 0.02), // 0% ±2%
        SnapZone::new(0.5, 0.03), // 50% ±3%
        SnapZone::new(1.0, 0.02), // 100% ±2%
    ];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Test each snap zone
    assert_eq!(output_after(&mut pot, 1), 0.0); // Snap to 0%
    assert_eq!(output_after(&mut pot, 50), 0.5); // Snap to 50%
    assert_eq!(output_after(&mut pot, 99), 1.0); // Snap to 100%

    // Test between zones - no snapping
    let result = output_after(&mut pot, 25);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Should be ~0.25, got {}",
        result
    );
}

#[test]
fn overlapping_zones_first_match_wins() {
    // Intentional overlap: second zone is within first zone's range
    static SNAP_ZONES: [SnapZone<f32>; 2] = [
        SnapZone::new(0.0, 0.1),   // 0% ±10% (range: -0.1 to 0.1)
        SnapZone::new(0.05, 0.03), // 5% ±3% (range: 0.02 to 0.08, overlaps!)
    ];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Input at 5% - matches both zones, but first one wins
    let result = output_after(&mut pot, 5);
    assert_eq!(
        result, 0.0,
        "First zone should win (snap to 0.0), got {}",
        result
    );
}

#[test]
fn a_zone_wider_than_the_change_threshold_is_never_missed() {
    // 2% of this range is 1.32 dB.
    static LINEAR: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(-60.0, 6.0))
        .change_threshold(0.02)
        .snap_zones(&[SnapZone::new(0.0, 1.35)]);
    // The curve is up to 3.2 times as steep as a linear pot.
    static LOGARITHMIC: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .logarithmic()
        .change_threshold(0.02)
        .snap_zones(&[SnapZone::new(0.9, 0.065)]);

    // The reading at which the pot gives the target: 0 dB is at 90.91% of travel, and 0.9 at 96.67%.
    for (config, resting, target) in [(&LINEAR, 3723, 0.0), (&LOGARITHMIC, 3959, 0.9)] {
        // Starting everywhere covers every position the threshold can hold while the knob rests.
        for start in 0..=4095 {
            let mut pot = PotHead::new(config);
            pot.process(start);
            assert_eq!(output_after(&mut pot, resting), target);
        }
    }
}

#[test]
fn empty_snap_zones() {
    static SNAP_ZONES: [SnapZone<f32>; 0] = [];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Should pass through unchanged
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert_near(output_after(&mut pot, 50), 0.5);
    assert_eq!(output_after(&mut pot, 100), 1.0);
}
