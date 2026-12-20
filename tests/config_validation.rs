//! Each rule a configuration must follow panics when broken. In a `static` that panic is a compile error, which the `compile_fail` doctests cover; these tests call the same `const fn`s at run time to check each rule and its message.

mod common;
use common::output_after;

use pot_head::{Config, Input, Output, PotHead, SnapZone};

#[test]
#[should_panic(expected = "input_min must not equal input_max")]
fn equal_input_ends() {
    Input::new(100, 100);
}

#[test]
#[should_panic(expected = "input_max - input_min must fit 16 bits")]
fn input_span_above_16_bits() {
    Input::new(-1, 65535);
}

#[test]
#[should_panic(expected = "input_max - input_min must fit 16 bits")]
fn reversed_input_span_above_16_bits() {
    Input::new(65535, -1);
}

#[test]
#[should_panic(expected = "input_max - input_min must fit 16 bits")]
fn widest_input_span() {
    Input::new(i32::MIN, i32::MAX);
}

#[test]
#[should_panic(expected = "output_min must be below output_max")]
fn equal_f32_output_ends() {
    Output::f32(1.0, 1.0);
}

#[test]
#[should_panic(expected = "output_min must be below output_max")]
fn falling_f32_output_range() {
    Output::f32(1.0, 0.0);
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
#[should_panic(expected = "output_min must be below output_max")]
fn equal_integer_output_ends() {
    Output::u8(7, 7);
}

#[test]
#[should_panic(expected = "output_min must be below output_max")]
fn falling_integer_output_range() {
    Output::i16(100, -100);
}

#[test]
fn reversed_input_range_is_allowed() {
    static CONFIG: Config<i16> = Config::new(Input::new(100, 0), Output::i16(-100, 100));
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(output_after(&mut pot, 0), 100);
    assert_eq!(output_after(&mut pot, 100), -100);
}

#[test]
#[should_panic(expected = "change threshold must be in 0.0..=1.0")]
fn change_threshold_above_one() {
    Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0)).change_threshold(1.5);
}

#[test]
#[should_panic(expected = "snap zone target must be in the output range")]
fn snap_zone_target_above_the_range() {
    Config::new(Input::new(0, 4095), Output::f32(-60.0, 6.0))
        .snap_zones(const { &[SnapZone::new(0.0, 1.0), SnapZone::new(6.1, 1.0)] });
}

#[test]
#[should_panic(expected = "snap zone target must be in the output range")]
fn snap_zone_target_below_the_range() {
    Config::new(Input::new(0, 4095), Output::i16(-100, 100))
        .snap_zones(const { &[SnapZone::new(-101, 1)] });
}

#[test]
#[should_panic(expected = "snap zone target must be in the output range")]
fn snap_zone_target_nan() {
    Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .snap_zones(const { &[SnapZone::new(f32::NAN, 0.1)] });
}

#[test]
#[should_panic(expected = "snap zone margin must be 0 or more")]
fn snap_zone_margin_negative() {
    Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .snap_zones(const { &[SnapZone::new(0.5, -0.1)] });
}

#[test]
#[should_panic(expected = "snap zone margin must be 0 or more")]
fn snap_zone_margin_nan() {
    Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0))
        .snap_zones(const { &[SnapZone::new(0.5, f32::NAN)] });
}

#[test]
fn snap_zone_targets_at_both_ends_are_allowed() {
    Config::new(Input::new(0, 4095), Output::f32(-60.0, 6.0))
        .snap_zones(const { &[SnapZone::new(-60.0, 1.0), SnapZone::new(6.0, 1.0)] });
    Config::new(Input::new(0, 4095), Output::i32(i32::MIN, i32::MAX))
        .snap_zones(const { &[SnapZone::new(i32::MIN, 1), SnapZone::new(i32::MAX, 1)] });
}

#[test]
fn pot_head_lives_in_a_static() {
    static CONFIG: Config<u8> = Config::new(Input::new(0, 255), Output::u8(0, 100));
    static POT: PotHead<u8> = PotHead::new(&CONFIG);

    let mut pot = POT.clone();
    assert_eq!(output_after(&mut pot, 255), 100);
}

#[test]
fn pots_in_an_array_share_a_config_and_keep_their_own_state() {
    static CONFIG: Config<u8> = Config::new(Input::new(0, 255), Output::u8(0, 100));
    let mut pots = [const { PotHead::new(&CONFIG) }; 3];

    pots[1].process(255);
    assert_eq!(pots.each_ref().map(PotHead::output), [0, 100, 0]);
}

#[test]
fn every_reading_type_gives_the_same_output() {
    static CONFIG: Config<u8> = Config::new(Input::new(0, 100), Output::u8(0, 200));
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(output_after(&mut pot, 50u8), 100);
    assert_eq!(output_after(&mut pot, 50i8), 100);
    assert_eq!(output_after(&mut pot, 50u16), 100);
    assert_eq!(output_after(&mut pot, 50i16), 100);
    assert_eq!(output_after(&mut pot, 50i32), 100);
}
