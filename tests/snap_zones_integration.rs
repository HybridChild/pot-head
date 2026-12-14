mod common;
use common::assert_near;

use pot_head::{Config, Input, Output, PotHead, SnapZone, SnapZoneType};

#[test]
fn test_snap_zone_basic() {
    static SNAP_ZONES: [SnapZone; 1] = [
        SnapZone::new(0.0, 0.05, SnapZoneType::Snap), // Snap to 0% within ±5%
    ];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Within snap zone - should snap to 0.0
    let result = pot.process(2); // 2% of range
    assert_eq!(result, 0.0, "Should snap to 0.0");

    let result = pot.process(5); // 5% of range
    assert_eq!(result, 0.0, "Should snap to 0.0 at boundary");

    // Outside snap zone - should pass through
    let result = pot.process(10); // 10% of range
    assert!(
        (result - 0.1).abs() < 0.01,
        "Should be ~0.1, got {}",
        result
    );
}

#[test]
fn test_multiple_snap_zones() {
    static SNAP_ZONES: [SnapZone; 3] = [
        SnapZone::new(0.0, 0.02, SnapZoneType::Snap), // 0% ±2%
        SnapZone::new(0.5, 0.03, SnapZoneType::Snap), // 50% ±3%
        SnapZone::new(1.0, 0.02, SnapZoneType::Snap), // 100% ±2%
    ];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Test each snap zone
    assert_eq!(pot.process(1), 0.0); // Snap to 0%
    assert_near(pot.process(50), 0.5); // Snap to 50%
    assert_eq!(pot.process(99), 1.0); // Snap to 100%

    // Test between zones - no snapping
    let result = pot.process(25);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Should be ~0.25, got {}",
        result
    );
}

#[test]
fn test_dead_zone_basic() {
    static SNAP_ZONES: [SnapZone; 1] = [
        SnapZone::new(0.5, 0.05, SnapZoneType::Dead), // Dead zone at 50% ±5%
    ];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Move to 25% (outside dead zone)
    let result = pot.process(25);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Should be ~0.25, got {}",
        result
    );

    // Enter dead zone - output should freeze at last value (0.25)
    let result = pot.process(50);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Dead zone should hold last output (0.25), got {}",
        result
    );

    // Still in dead zone - should still be frozen
    let result = pot.process(52);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Dead zone should hold last output (0.25), got {}",
        result
    );

    // Exit dead zone - should update again
    let result = pot.process(60);
    assert!(
        (result - 0.6).abs() < 0.01,
        "Should be ~0.6 after exiting dead zone, got {}",
        result
    );
}

#[test]
fn test_mixed_snap_and_dead_zones() {
    static SNAP_ZONES: [SnapZone; 2] = [
        SnapZone::new(0.0, 0.05, SnapZoneType::Snap), // Snap to 0%
        SnapZone::new(0.5, 0.05, SnapZoneType::Dead), // Dead zone at 50%
    ];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Snap zone behavior
    assert_eq!(pot.process(3), 0.0, "Should snap to 0.0");

    // Move outside snap zone
    let result = pot.process(25);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Should be ~0.25, got {}",
        result
    );

    // Enter dead zone - should freeze at 0.25
    let result = pot.process(50);
    assert!(
        (result - 0.25).abs() < 0.01,
        "Dead zone should hold 0.25, got {}",
        result
    );
}

#[test]
fn test_overlapping_zones_first_match_wins() {
    // Intentional overlap: second zone is within first zone's range
    static SNAP_ZONES: [SnapZone; 2] = [
        SnapZone::new(0.0, 0.1, SnapZoneType::Snap), // 0% ±10% (range: -0.1 to 0.1)
        SnapZone::new(0.05, 0.03, SnapZoneType::Snap), // 5% ±3% (range: 0.02 to 0.08, overlaps!)
    ];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Input at 5% - matches both zones, but first one wins
    let result = pot.process(5);
    assert_eq!(
        result, 0.0,
        "First zone should win (snap to 0.0), got {}",
        result
    );
}

#[test]
fn test_empty_snap_zones() {
    static SNAP_ZONES: [SnapZone; 0] = [];

    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&SNAP_ZONES);

    let mut pot = PotHead::new(&CONFIG);

    // Should pass through unchanged
    assert_eq!(pot.process(0), 0.0);
    assert_near(pot.process(50), 0.5);
    assert_eq!(pot.process(100), 1.0);
}
