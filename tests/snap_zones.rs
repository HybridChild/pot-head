mod common;
use common::output_after;

use pot_head::{Config, Input, Output, PotHead, SnapZone};

#[test]
fn a_zone_outputs_its_target_exactly() {
    // 0 dB lies between two of the pipeline's levels on each of these ranges
    static ZERO_DB: [SnapZone<f32>; 1] = [SnapZone::new(0.0, 1.0)];
    static NARROW: Config<f32> = Config::new(
        Input::new(0, 4095),
        Output::f32(-60.0, 6.0).snap_zones(&ZERO_DB),
    );
    static WIDE: Config<f32> = Config::new(
        Input::new(0, 4095),
        Output::f32(-80.0, 6.0).snap_zones(&ZERO_DB),
    );
    static REVERSED: Config<f32> = Config::new(
        Input::new(4095, 0),
        Output::f32(-60.0, 6.0).snap_zones(&ZERO_DB),
    );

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
    static MIDI: Config<u8> = Config::new(
        Input::new(0, 127),
        Output::u8(0, 127).snap_zones(&[SnapZone::new(64, 2), SnapZone::new(127, 3)]),
    );
    static REVERSED: Config<i8> = Config::new(
        Input::new(200, 0),
        Output::i8(-100, 100).snap_zones(&[SnapZone::new(0, 5), SnapZone::new(-100, 5)]),
    );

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
fn overlapping_zones_first_match_wins() {
    // Intentional overlap: second zone is within first zone's range
    static SNAP_ZONES: [SnapZone<f32>; 2] = [
        SnapZone::new(0.0, 0.1),   // 0% ±10% (range: -0.1 to 0.1)
        SnapZone::new(0.05, 0.03), // 5% ±3% (range: 0.02 to 0.08, overlaps!)
    ];

    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 100),
        Output::f32(0.0, 1.0).snap_zones(&SNAP_ZONES),
    );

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
fn a_zone_wider_than_half_the_slack_is_never_missed() {
    // Half the slack, 2% of this range, is 1.32 dB.
    static LINEAR: Config<f32> = Config::new(
        Input::new(0, 4095).slack(0.04),
        Output::f32(-60.0, 6.0).snap_zones(&[SnapZone::new(0.0, 1.35)]),
    );
    // The curve is up to 2.7 times as steep as a linear pot.
    static AUDIO_TAPER: Config<f32> = Config::new(
        Input::new(0, 4095).slack(0.04),
        Output::f32(0.0, 1.0)
            .audio_taper()
            .snap_zones(&[SnapZone::new(0.89, 0.055)]),
    );

    // The reading at which the pot gives the target: 0 dB is at 90.91% of travel, and 0.89 at 95.70%, just beyond the slack of the top.
    for (config, resting, target) in [(&LINEAR, 3723, 0.0), (&AUDIO_TAPER, 3919, 0.89)] {
        // Starting everywhere covers every position the slack can hold while the knob rests.
        for start in 0..=4095 {
            let mut pot = PotHead::new(config);
            pot.process(start);
            assert_eq!(output_after(&mut pot, resting), target);
        }
    }
}

#[test]
fn a_zone_within_the_slack_of_an_end_has_to_cover_it() {
    static SHORT: Config<f32> = Config::new(
        Input::new(0, 4095).slack(0.04),
        Output::f32(0.0, 1.0)
            .audio_taper()
            .snap_zones(&[SnapZone::new(0.9, 0.055)]),
    );
    static COVERING: Config<f32> = Config::new(
        Input::new(0, 4095).slack(0.04),
        Output::f32(0.0, 1.0)
            .audio_taper()
            .snap_zones(&[SnapZone::new(0.9, 0.11)]),
    );

    // 0.9 is at 96.11% of travel, within the slack of the top, so a knob turned back from the top leaves the output there.
    let mut pot = PotHead::new(&SHORT);
    pot.process(4095);
    assert_eq!(output_after(&mut pot, 3936), 1.0);

    for start in 0..=4095 {
        let mut pot = PotHead::new(&COVERING);
        pot.process(start);
        assert_eq!(output_after(&mut pot, 3936), 0.9);
    }
}
