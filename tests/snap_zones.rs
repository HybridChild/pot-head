mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead, SnapZone};

#[test]
fn snap_zone_basic() {
    static SNAP_ZONES: [SnapZone; 1] = [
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
    static SNAP_ZONES: [SnapZone; 3] = [
        SnapZone::new(0.0, 0.02), // 0% ±2%
        SnapZone::new(0.5, 0.03), // 50% ±3%
        SnapZone::new(1.0, 0.02), // 100% ±2%
    ];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Test each snap zone
    assert_eq!(output_after(&mut pot, 1), 0.0); // Snap to 0%
    assert_near(output_after(&mut pot, 50), 0.5); // Snap to 50%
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
    static SNAP_ZONES: [SnapZone; 2] = [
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
fn a_zone_as_wide_as_the_change_threshold_is_never_missed() {
    static LINEAR: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .change_threshold(0.02)
        .snap_zones(&[SnapZone::new(0.5, 0.02)]);
    // The curve is up to 3.2 times as steep as a linear pot.
    static LOGARITHMIC: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .logarithmic()
        .change_threshold(0.02)
        .snap_zones(&[SnapZone::new(0.9, 0.064)]);

    // The reading at which the curve gives the target: 0.9 is at 96.67% of travel.
    for (config, resting, target) in [(&LINEAR, 2048, 0.5), (&LOGARITHMIC, 3959, 0.9)] {
        // Starting everywhere covers every position the threshold can hold while the knob rests.
        for start in 0..=4095 {
            let mut pot = PotHead::new(config);
            pot.process(start);
            assert_near(output_after(&mut pot, resting), target);
        }
    }
}

#[test]
fn empty_snap_zones() {
    static SNAP_ZONES: [SnapZone; 0] = [];

    static CONFIG: Config<f32> =
        Config::new(Input::new(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Should pass through unchanged
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert_near(output_after(&mut pot, 50), 0.5);
    assert_eq!(output_after(&mut pot, 100), 1.0);
}
