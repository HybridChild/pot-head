//! Each rule a configuration must follow panics when broken. In a `static` that panic is a compile error, which the `compile_fail` doctests cover; these tests call the same `const fn`s at run time to check each rule and its message.

mod common;
use common::{assert_near, output_after};

use pot_head::{Config, Input, Output, SnapZone, SnapZoneType};

#[test]
#[should_panic(expected = "input_min must be below input_max")]
fn equal_input_ends() {
    Input::u16(100, 100);
}

#[test]
#[should_panic(expected = "input_min must be below input_max")]
fn inverted_input_range() {
    Input::i16(200, 100);
}

#[test]
#[should_panic(expected = "output_min must not equal output_max")]
fn equal_f32_output_ends() {
    Output::f32(1.0, 1.0);
}

#[test]
#[should_panic(expected = "output_min and output_max must be finite")]
fn infinite_output_end() {
    Output::f32(0.0, f32::INFINITY);
}

#[test]
#[should_panic(expected = "output_max - output_min must be finite")]
fn output_span_overflows() {
    Output::f32(-f32::MAX, f32::MAX);
}

#[test]
#[should_panic(expected = "output_min must not equal output_max")]
fn equal_integer_output_ends() {
    Output::u8(7, 7);
}

#[test]
fn reversed_output_range_is_allowed() {
    static CONFIG: Config<u16, i16> = Config::new(Input::u16(0, 100), Output::i16(100, -100));
    let mut pot = pot_head::PotHead::new(&CONFIG);
    assert_eq!(output_after(&mut pot, 0), 100);
    assert_eq!(output_after(&mut pot, 100), -100);
}

#[test]
#[should_panic(expected = "EMA alpha must be in (0.0, 1.0]")]
fn ema_alpha_above_one() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(1.5);
}

#[test]
#[should_panic(expected = "EMA alpha must be in (0.0, 1.0]")]
fn ema_alpha_zero() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(0.0);
}

#[test]
#[should_panic(expected = "EMA alpha must be at least 1/32768")]
fn ema_alpha_below_fixed_point_step() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(1.0e-6);
}

#[test]
#[should_panic(expected = "EMA alpha must be in (0.0, 1.0]")]
fn ema_alpha_nan() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(f32::NAN);
}

#[test]
#[should_panic]
fn change_threshold_above_one() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).change_threshold(1.5);
}

#[test]
#[should_panic]
fn schmitt_falling_above_rising() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).schmitt_trigger(0.4, 0.6);
}

#[test]
#[should_panic]
fn schmitt_falling_equal_to_rising() {
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).schmitt_trigger(0.5, 0.5);
}

#[test]
#[should_panic(expected = "snap zone target must be in 0.0..=1.0")]
fn snap_zone_target_out_of_range() {
    SnapZone::new(1.5, 0.1, SnapZoneType::Snap);
}

#[test]
#[should_panic(expected = "snap zone threshold must be in 0.0..=1.0")]
fn snap_zone_threshold_negative() {
    SnapZone::new(0.5, -0.1, SnapZoneType::Snap);
}

#[test]
fn overlapping_snap_zones_are_allowed() {
    static ZONES: [SnapZone; 2] = [
        SnapZone::new(0.0, 0.1, SnapZoneType::Snap),
        SnapZone::new(0.05, 0.1, SnapZoneType::Snap),
    ];
    static CONFIG: Config<u16, f32> =
        Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0)).snap_zones(&ZONES);

    // The first zone that matches wins.
    let mut pot = pot_head::PotHead::new(&CONFIG);
    assert_eq!(output_after(&mut pot, 10), 0.0);
}

#[test]
#[should_panic]
fn disjoint_snap_zones_rejects_overlap() {
    static ZONES: [SnapZone; 2] = [
        SnapZone::new(0.0, 0.1, SnapZoneType::Snap),
        SnapZone::new(0.05, 0.1, SnapZoneType::Snap),
    ];
    Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0))
        .snap_zones(&ZONES)
        .disjoint_snap_zones();
}

#[test]
fn disjoint_snap_zones_accepts_separate_zones() {
    static ZONES: [SnapZone; 3] = [
        SnapZone::new(0.0, 0.02, SnapZoneType::Snap),
        SnapZone::new(0.5, 0.03, SnapZoneType::Snap),
        SnapZone::new(1.0, 0.02, SnapZoneType::Snap),
    ];
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 100), Output::f32(0.0, 1.0))
        .snap_zones(&ZONES)
        .disjoint_snap_zones();

    let mut pot = pot_head::PotHead::new(&CONFIG);
    assert_near(output_after(&mut pot, 50), 0.5);
}

#[test]
fn pot_head_lives_in_a_static() {
    static CONFIG: Config<u8, u8> = Config::new(Input::u8(0, 255), Output::u8(0, 100));
    static POT: pot_head::PotHead<u8, u8> = pot_head::PotHead::new(&CONFIG);

    let mut pot = POT;
    assert_eq!(output_after(&mut pot, 255), 100);
}

#[test]
fn output_type_defaults_to_the_reading_type() {
    static PWM: Config<u16> = Config::new(Input::u16(0, 4095), Output::u16(0, 1000));
    let mut pot: pot_head::PotHead<u16> = pot_head::PotHead::new(&PWM);
    assert_eq!(output_after(&mut pot, 4095), 1000);
}
