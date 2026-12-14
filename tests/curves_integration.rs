mod common;
use common::assert_near;

use pot_head::{Config, Input, Output, PotHead};

#[test]
fn test_linear_curve_integration() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0));

    let mut pot = PotHead::new(&CONFIG);

    // Linear curve should map directly
    assert_eq!(pot.process(0), 0.0);
    assert_near(pot.process(50), 0.5);
    assert_eq!(pot.process(100), 1.0);
}

#[test]
fn test_logarithmic_curve_integration() {
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).logarithmic();

    let mut pot = PotHead::new(&CONFIG);

    // Logarithmic curve boundaries
    let min_output = pot.process(0);
    let max_output = pot.process(100);

    assert!(
        (min_output - 0.0).abs() < 0.001,
        "Min should be ~0.0, got {}",
        min_output
    );
    assert!(
        (max_output - 1.0).abs() < 0.001,
        "Max should be ~1.0, got {}",
        max_output
    );

    // Logarithmic curve should compress lower values
    let quarter_output = pot.process(25);
    assert!(
        quarter_output < 0.15,
        "Quarter should be <0.2 with log curve, got {}",
        quarter_output
    );

    // Middle should be less than 0.5 (shifted down)
    let mid_output = pot.process(50);
    assert!(
        mid_output < 0.5,
        "Middle should be <0.5 with log curve, got {}",
        mid_output
    );

    // Should be monotonically increasing
    assert!(min_output < quarter_output);
    assert!(quarter_output < mid_output);
    assert!(mid_output < max_output);
}
