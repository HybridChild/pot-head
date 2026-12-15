use pot_head::{Config, Input, Output, PotHead, SnapZone, SnapZoneType};

static PLAIN: Config<u16> = Config::new(Input::u16(0, 1000), Output::u16(0, 1000));

#[test]
fn first_call_reports_even_the_initial_output() {
    let mut pot = PotHead::new(&PLAIN);
    assert_eq!(pot.output(), 0);
    assert_eq!(pot.process(0), Some(0));
}

#[test]
fn output_before_the_first_call_is_the_range_min() {
    static INVERTED: Config<u16> = Config::new(Input::u16(0, 1000), Output::u16(1000, 0));
    let pot = PotHead::new(&INVERTED);
    assert_eq!(pot.output(), 1000);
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
fn change_threshold_hold_reports_nothing() {
    static CONFIG: Config<u16> =
        Config::new(Input::u16(0, 1000), Output::u16(0, 1000)).change_threshold(0.05);
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(pot.process(500), Some(500));
    assert_eq!(pot.process(520), None);
    assert_eq!(pot.output(), 500);
    assert_eq!(pot.process(600), Some(600));
}

#[test]
fn dead_zone_hold_reports_nothing() {
    static CONFIG: Config<u16> = Config::new(Input::u16(0, 1000), Output::u16(0, 1000))
        .snap_zones(&[SnapZone::new(0.5, 0.1, SnapZoneType::Dead)]);
    let mut pot = PotHead::new(&CONFIG);
    assert_eq!(pot.process(300), Some(300));
    assert_eq!(pot.process(500), None);
    assert_eq!(pot.process(550), None);
    assert_eq!(pot.output(), 300);
    assert_eq!(pot.process(700), Some(700));
}

#[test]
fn coarse_integer_output_reports_only_its_own_steps() {
    // 2048 and 2049 normalize to different levels but round to the same MIDI value.
    static MIDI: Config<u16, u8> = Config::new(Input::u16(0, 4095), Output::u8(0, 127));
    let mut pot = PotHead::new(&MIDI);
    assert_eq!(pot.process(2048), Some(64));
    assert_eq!(pot.process(2049), None);
    assert_eq!(pot.process(2100), Some(65));
}

#[test]
fn f32_output_reports_each_change() {
    static CONFIG: Config<u16, f32> = Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0));
    let mut pot = PotHead::new(&CONFIG);
    assert!(pot.process(500).is_some());
    assert_eq!(pot.process(500), None);
    assert!(pot.process(501).is_some_and(|v| v > 0.5));
}

#[cfg(feature = "grab-mode")]
#[test]
fn grab_mode_reports_the_stored_value_once_and_then_the_knob() {
    use pot_head::GrabMode;

    static CONFIG: Config<u16> =
        Config::new(Input::u16(0, 1000), Output::u16(0, 1000)).grab_mode(GrabMode::Pickup);
    let mut pot = PotHead::new(&CONFIG);

    pot.set_virtual_value(700);
    assert_eq!(pot.process(300), Some(700));
    assert_eq!(
        pot.process(400),
        None,
        "the knob moves while the value is held"
    );

    // A new stored value is the output at once, so `process()` does not report it again.
    pot.set_virtual_value(800);
    assert_eq!(pot.output(), 800);
    assert_eq!(pot.process(400), None);

    // Grabbing at the stored value leaves the output where it was.
    assert_eq!(pot.process(800), None);
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(pot.process(850), Some(850));
}
