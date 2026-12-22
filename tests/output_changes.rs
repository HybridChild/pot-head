use pot_head::{Config, Input, Output, PotHead, SnapZone};

static PLAIN: Config<u16> = Config::new(Input::new(0, 1000), Output::u16(0, 1000));

#[test]
fn first_call_reports_even_the_initial_output() {
    let mut pot = PotHead::new(&PLAIN);
    assert_eq!(pot.output(), 0);
    assert_eq!(pot.process(0), Some(0));
}

#[test]
fn output_before_the_first_call_is_the_range_min() {
    static RISING: Config<u16> = Config::new(Input::new(0, 1000), Output::u16(100, 900));
    static REVERSED: Config<u16> = Config::new(Input::new(1000, 0), Output::u16(100, 900));
    for config in [&RISING, &REVERSED] {
        let pot = PotHead::new(config);
        assert_eq!(pot.output(), 100);
        assert_eq!(pot.physical_position(), 100);
    }
}

#[test]
fn repeated_reading_reports_nothing() {
    let mut pot = PotHead::new(&PLAIN);
    assert_eq!(pot.process(400), Some(400));
    assert_eq!(pot.process(400), None);
    assert_eq!(pot.output(), 400);
    assert_eq!(pot.process(401), Some(401));
}

#[test]
fn a_change_within_the_slack_reports_nothing() {
    static CONFIG: Config<u16> = Config::new(Input::new(0, 1000).slack(0.1), Output::u16(0, 1000));
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(pot.process(500), Some(500));
    assert_eq!(pot.process(520), None);
    assert_eq!(pot.output(), 500);
    assert_eq!(pot.process(600), Some(550));
}

#[test]
fn snap_zone_reports_its_target_once() {
    static CONFIG: Config<u16> = Config::new(
        Input::new(0, 1000),
        Output::u16(0, 1000).snap_zones(&[SnapZone::new(500, 100)]),
    );
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(pot.process(300), Some(300));
    assert_eq!(pot.process(450), Some(500));
    assert_eq!(pot.process(550), None);
    assert_eq!(pot.output(), 500);
    assert_eq!(pot.process(700), Some(700));
}

#[test]
fn coarse_integer_output_reports_only_its_own_steps() {
    // 2048 and 2049 normalize to different levels but round to the same MIDI value.
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));
    let mut pot = PotHead::new(&MIDI);
    assert_eq!(pot.process(2048), Some(64));
    assert_eq!(pot.process(2049), None);
    assert_eq!(pot.process(2100), Some(65));
}

#[test]
fn f32_output_reports_each_change() {
    static CONFIG: Config<f32> = Config::new(Input::new(0, 1000), Output::f32(0.0, 1.0));
    let mut pot = PotHead::new(&CONFIG);
    assert!(pot.process(500).is_some());
    assert_eq!(pot.process(500), None);
    assert!(pot.process(501).is_some_and(|v| v > 0.5));
}

#[test]
fn grabbing_reports_nothing_until_the_knob_moves_the_output() {
    static CONFIG: Config<u16> = Config::new(Input::new(0, 1000), Output::u16(0, 1000));
    let mut pot = PotHead::new(&CONFIG);

    // `set_output` changes the output at once, so `process()` does not report it again.
    pot.set_output(700);
    assert_eq!(pot.output(), 700);
    assert_eq!(pot.process(300), None);
    assert_eq!(
        pot.process(400),
        None,
        "the knob moves while the value is held"
    );

    pot.set_output(800);
    assert_eq!(pot.output(), 800);
    assert_eq!(pot.process(400), None);

    // Grabbing at the held output leaves the output where it was.
    assert_eq!(pot.process(800), None);
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(pot.process(850), Some(850));
}

#[test]
fn set_output_clamps_to_the_range() {
    static INTEGER: Config<u16> = Config::new(Input::new(0, 1000), Output::u16(100, 900));
    let mut pot = PotHead::new(&INTEGER);
    pot.set_output(50);
    assert_eq!(pot.output(), 100);
    pot.set_output(1000);
    assert_eq!(pot.output(), 900);

    static FLOAT: Config<f32> = Config::new(Input::new(0, 1000), Output::f32(-1.0, 1.0));
    let mut pot = PotHead::new(&FLOAT);
    pot.set_output(2.0);
    assert_eq!(pot.output(), 1.0);
    pot.set_output(-2.0);
    assert_eq!(pot.output(), -1.0);
    pot.set_output(0.5);
    pot.set_output(f32::NAN);
    assert_eq!(pot.output(), -1.0);
}

#[test]
fn set_output_is_exact_on_every_integer_range() {
    static FULL: Config<u16> = Config::new(Input::new(0, 1000), Output::u16(0, u16::MAX));
    static SIGNED: Config<i16> = Config::new(Input::new(0, 1000), Output::i16(-10000, 10000));
    static WIDE: Config<i32> = Config::new(Input::new(0, 1000), Output::i32(i32::MIN, i32::MAX));

    let mut pot = PotHead::new(&FULL);
    for value in 0..=u16::MAX {
        pot.set_output(value);
        assert_eq!(pot.output(), value);
    }
    let mut pot = PotHead::new(&SIGNED);
    for value in -10000..=10000 {
        pot.set_output(value);
        assert_eq!(pot.output(), value);
    }
    let mut pot = PotHead::new(&WIDE);
    for value in [i32::MIN, i32::MIN + 1, -1, 0, 1, 123_456_789, i32::MAX] {
        pot.set_output(value);
        assert_eq!(pot.output(), value);
    }
}

#[test]
fn set_output_is_exact_for_an_f32() {
    static CONFIG: Config<f32> = Config::new(Input::new(0, 1000), Output::f32(0.0, 1.0));
    let mut pot = PotHead::new(&CONFIG);
    pot.set_output(0.7);
    assert_eq!(pot.output(), 0.7);

    // Held exactly while the knob moves elsewhere
    assert_eq!(pot.process(200), None);
    assert_eq!(pot.process(300), None);
    assert_eq!(pot.output(), 0.7);
}

#[test]
fn f32_output_never_reports_the_same_value_twice() {
    // Neighbouring levels are closer than neighbouring `f32`s here
    static CONFIG: Config<f32> = Config::new(Input::new(0, 32768), Output::f32(1000.0, 1001.0));
    let mut pot = PotHead::new(&CONFIG);
    let mut last = None;
    let mut reports = 0;
    for reading in 0..=32768 {
        if let Some(value) = pot.process(reading) {
            assert_ne!(Some(value), last, "at {reading}");
            last = Some(value);
            reports += 1;
        }
    }
    // An `f32` near 1000 steps by 1/16384
    assert_eq!(reports, 16385);
}

#[test]
fn first_reading_passes_the_slack() {
    static CONFIG: Config<u16> = Config::new(Input::new(0, 1000).slack(0.1), Output::u16(0, 1000));
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(pot.process(20), Some(20));
    assert_eq!(pot.process(20), None);

    // The slack measures from that reading, not from the bottom of the range.
    assert_eq!(pot.process(60), None);
    assert_eq!(pot.process(80), Some(30));
}
