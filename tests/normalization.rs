mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn test_u16_to_u16_normalization() {
    static CONFIG: Config<u16, u16> = Config::new(Input::u16(0, 4095), Output::u16(0, 255));

    let mut pot = PotHead::new(&CONFIG);

    // Test minimum
    assert_eq!(output_after(&mut pot, 0), 0);

    // Test maximum
    assert_eq!(output_after(&mut pot, 4095), 255);

    // Test middle (should be approximately 127-128)
    let mid = output_after(&mut pot, 2047);
    assert!((127..=128).contains(&mid), "Middle value was {}", mid);

    // Test quarter point
    let quarter = output_after(&mut pot, 1023);
    assert!(
        (63..=64).contains(&quarter),
        "Quarter value was {}",
        quarter
    );
}

#[test]
fn test_u16_to_f32_normalization() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Test minimum
    assert_eq!(output_after(&mut pot, 0), 0.0);

    // Test maximum
    assert_eq!(output_after(&mut pot, 4095), 1.0);

    // Test middle
    let mid = output_after(&mut pot, 2047);
    assert!((mid - 0.5).abs() < 0.01, "Middle value was {}", mid);

    // Test quarter
    let quarter = output_after(&mut pot, 1023);
    assert!(
        (quarter - 0.25).abs() < 0.01,
        "Quarter value was {}",
        quarter
    );
}

#[test]
fn test_input_clamping() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(100, 200), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Test below minimum gets clamped
    assert_eq!(output_after(&mut pot, 50), 0.0);

    // Test above maximum gets clamped
    assert_eq!(output_after(&mut pot, 300), 1.0);

    // Test within range
    assert_near(output_after(&mut pot, 150), 0.5);
}

#[test]
fn test_inverted_output_range() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 100), Output::f32(1.0, 0.0));

    let mut pot = PotHead::new(&CONFIG);

    // When input is minimum, output should be maximum (inverted)
    assert_eq!(output_after(&mut pot, 0), 1.0);

    // When input is maximum, output should be minimum (inverted)
    assert_eq!(output_after(&mut pot, 100), 0.0);

    // Middle should be 0.5
    let mid = output_after(&mut pot, 50);
    assert!((mid - 0.5).abs() < 0.01, "Middle value was {}", mid);
}
