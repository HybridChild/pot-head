mod common;
use common::{assert_near, output_after};

use core::fmt::Debug;
use pot_head::{Config, Input, Output, OutputType, PotHead, SnapZone};

static CONFIG: Config<f32> = Config::new(Input::new(0, 1000), Output::f32(0.0, 1.0));

static CONFIG_SNAPPED: Config<f32> = Config::new(
    Input::new(0, 1000),
    Output::f32(0.0, 1.0).snap_zones(&[SnapZone::new(0.5, 0.05)]),
);

static CONFIG_BOTTOM_SNAP: Config<f32> = Config::new(
    Input::new(0, 1000),
    Output::f32(0.0, 1.0).snap_zones(&[SnapZone::new(0.0, 0.02)]),
);

static CONFIG_WIDE: Config<f32> = Config::new(Input::new(0, 1000), Output::f32(0.0, 200.0));

static CONFIG_SLACK: Config<f32> =
    Config::new(Input::new(0, 1000).slack(0.1), Output::f32(0.0, 1.0));

#[test]
fn new_pot_follows_the_knob_from_its_first_reading() {
    let mut pot = PotHead::new(&CONFIG);
    assert!(!pot.is_waiting_for_grab());

    // The knob starts at 70%, away from the 0.0 a new pot outputs
    assert!(pot.process(700).is_some());
    assert_near(pot.output(), 0.7);
    assert_near(output_after(&mut pot, 200), 0.2);
    assert_near(output_after(&mut pot, 800), 0.8);

    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn released_new_pot_follows_the_knob() {
    let mut pot = PotHead::new(&CONFIG);
    pot.release();
    assert!(!pot.is_waiting_for_grab());

    assert!(pot.process(700).is_some());
    assert_near(pot.output(), 0.7);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn release_keeps_a_value_set_before_the_first_reading() {
    let mut pot = PotHead::new(&CONFIG);
    pot.set_output(0.7);
    pot.release();

    assert_eq!(pot.process(300), None);
    assert!(pot.is_waiting_for_grab());
    assert_eq!(pot.output(), 0.7);
}

#[test]
fn grabs_from_below() {
    let mut pot = PotHead::new(&CONFIG);

    // Set the output to 70%
    pot.set_output(0.7);

    // Pot is at 20% (below the held output)
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 200), 0.7); // Locked

    // Move upward but not crossing yet
    assert_near(output_after(&mut pot, 500), 0.7); // Still locked

    // Cross the held output from below
    assert_near(output_after(&mut pot, 700), 0.7); // Grabbed!
    assert!(!pot.is_waiting_for_grab());

    // Now follows
    assert_near(output_after(&mut pot, 800), 0.8);
}

#[test]
fn grabs_from_above() {
    let mut pot = PotHead::new(&CONFIG);

    // Set the output to 30%
    pot.set_output(0.3);

    // Pot is at 80% (above the held output)
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 800), 0.3); // Locked

    // Move downward but not crossing yet
    assert_near(output_after(&mut pot, 500), 0.3); // Still locked

    // Cross the held output from above
    assert_near(output_after(&mut pot, 300), 0.3); // Grabbed!
    assert!(!pot.is_waiting_for_grab());

    // Now follows
    assert_near(output_after(&mut pot, 200), 0.2);
}

#[test]
fn physical_position_tracking() {
    let mut pot = PotHead::new(&CONFIG);

    // Set the output to 70%
    pot.set_output(0.7);

    // Move pot to 30%
    pot.process(300);
    assert_near(pot.output(), 0.7); // Held at 70%
    assert_near(pot.physical_position(), 0.3); // Physical at 30%

    // Move pot to 50%
    pot.process(500);
    assert_near(pot.output(), 0.7); // Still locked
    assert_near(pot.physical_position(), 0.5); // Physical at 50%

    // Grab at 70%
    pot.process(700);
    assert_near(pot.output(), 0.7); // Now matches
    assert_near(pot.physical_position(), 0.7);
}

#[test]
fn set_output_resets_grab() {
    let mut pot = PotHead::new(&CONFIG);

    // A new pot follows the knob
    pot.process(500);
    assert!(!pot.is_waiting_for_grab());

    // Simulate automation/preset change
    pot.set_output(0.75);
    assert!(pot.is_waiting_for_grab()); // Now waiting for grab again

    // Pot still at 50%, needs to move to 75%
    assert_near(output_after(&mut pot, 500), 0.75); // Locked
    assert_near(output_after(&mut pot, 600), 0.75); // Still locked
    assert_near(output_after(&mut pot, 750), 0.75); // Grabbed!
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn release_holds_the_output() {
    let mut pot = PotHead::new(&CONFIG);

    // A new pot follows the knob
    pot.process(600);
    assert!(!pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.6);

    // Move pot to 40%
    pot.process(400);
    assert_near(pot.output(), 0.4);

    // Release - should ungrab and hold the output
    pot.release();
    assert!(pot.is_waiting_for_grab()); // Now waiting for grab
    assert_near(pot.output(), 0.4); // Held at the last position
    assert_near(pot.physical_position(), 0.4);

    // Pot still rests on 40%, and grabs when it moves
    assert_near(output_after(&mut pot, 400), 0.4);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 600), 0.6);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn release_for_mode_switching() {
    // Simulate switching between volume and backlight control
    let mut volume_pot = PotHead::new(&CONFIG);
    let mut backlight_pot = PotHead::new(&CONFIG);

    // Volume mode: the new pot follows the knob
    volume_pot.process(500);
    assert_near(volume_pot.output(), 0.5);
    assert!(!volume_pot.is_waiting_for_grab());

    // Move to 70%
    volume_pot.process(700);
    assert_near(volume_pot.output(), 0.7);

    // Switch to backlight mode - release volume
    volume_pot.release();
    assert!(volume_pot.is_waiting_for_grab());
    assert_near(volume_pot.output(), 0.7); // Held at the last position

    // The backlight is stored at 30%, so the knob at 70% does not move it
    backlight_pot.set_output(0.3);
    assert_near(output_after(&mut backlight_pot, 700), 0.3);
    assert!(backlight_pot.is_waiting_for_grab());

    // Coming down past 30% grabs the backlight, which then follows the pot
    assert_near(output_after(&mut backlight_pot, 200), 0.2);
    assert_near(output_after(&mut backlight_pot, 600), 0.6);
}

#[test]
fn release_holds_the_snapped_output() {
    // release() must hold the snapped output, not the physical position:
    // the raw position inside the snap zone would make the held value drift (e.g. 0.48
    // instead of 0.5) when the user returns to this parameter.
    let mut pot = PotHead::new(&CONFIG_SNAPPED);

    // Simulate a parameter already set to the snap target (0.5).
    pot.set_output(0.5);

    // Pot starts below the held output; the first reading has no previous one to cross from.
    pot.process(300);
    // Cross the held output from below — physical 480 is inside the snap zone,
    // so snapped = 0.5, which equals the held output → grabbed.
    pot.process(480);
    assert!(!pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.5);

    // Physical pot drifts slightly inside the snap zone (530 → snapped to 0.5).
    // physical_position ≈ 0.53, but the output is 0.5.
    pot.process(530);
    assert_near(pot.output(), 0.5);

    // Release — pot is grabbed; physical_position is ~0.53, the output is 0.5.
    pot.release();
    assert!(pot.is_waiting_for_grab());
    // The held output must be the snapped one (0.5), not the raw physical position (~0.53).
    assert_near(pot.output(), 0.5);
}

#[test]
fn getters_use_output_space() {
    let mut pot = PotHead::new(&CONFIG_WIDE);

    pot.set_output(150.0);
    pot.process(250);
    assert!(pot.is_waiting_for_grab());
    assert_near(pot.output(), 150.0);
    assert_near(pot.physical_position(), 50.0);

    // A value read back from the pot can be written back unchanged.
    pot.set_output(pot.output());
    assert_near(pot.output(), 150.0);
    assert_near(output_after(&mut pot, 250), 150.0);
}

#[test]
fn a_knob_resting_at_an_end_of_the_range_grabs_when_it_leaves() {
    for (value, end, off) in [(0.0, 0, 1), (1.0, 1000, 999)] {
        let mut pot = PotHead::new(&CONFIG);
        pot.set_output(value);

        for _ in 0..2 {
            assert_eq!(pot.process(end), None);
            assert!(pot.is_waiting_for_grab());
        }
        assert!(pot.process(off).is_some());
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn grabs_pot_swept_up_from_the_bottom_of_the_range() {
    let mut pot = PotHead::new(&CONFIG);
    pot.set_output(0.0);

    pot.process(0);
    assert_near(output_after(&mut pot, 300), 0.3);
    assert_near(output_after(&mut pot, 600), 0.6);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn a_knob_that_starts_on_the_value_grabs_when_it_moves_either_way() {
    for (reading, output) in [(600, 0.6), (400, 0.4)] {
        let mut pot = PotHead::new(&CONFIG);
        pot.set_output(0.5);

        assert_eq!(pot.process(500), None);
        assert!(pot.is_waiting_for_grab());
        assert_near(output_after(&mut pot, reading), output);
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn any_reading_that_shows_the_held_output_is_on_it() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));

    for reading in 0..=4095 {
        let shown = output_after(&mut PotHead::new(&MIDI), reading);
        let mut pot = PotHead::new(&MIDI);
        pot.set_output(shown);

        assert_eq!(pot.process(reading), None);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");

        // The end of the range further away shows another value
        let end = if reading < 2048 { 4095 } else { 0 };
        assert!(pot.process(end).is_some(), "not grabbed from {reading}");
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn waits_one_output_step_away_from_the_held_output() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));
    let mut pot = PotHead::new(&MIDI);
    pot.set_output(64);

    // The lowest reading that shows 65, then the highest that shows 64
    assert_eq!(output_after(&mut pot, 2080), 64);
    assert_eq!(pot.physical_position(), 65);
    assert!(pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 2079), 64);
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 2080), 65);
}

#[test]
fn grabs_pot_whose_readings_stop_short_of_the_end() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));
    let mut pot = PotHead::new(&MIDI);
    pot.set_output(0);

    // This ADC never reads below 8
    assert_eq!(output_after(&mut pot, 8), 0);
    assert!(pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 2048), 64);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn a_knob_resting_in_a_snap_zone_at_the_held_output_grabs_when_it_leaves() {
    let mut pot = PotHead::new(&CONFIG_BOTTOM_SNAP);
    pot.set_output(0.0);

    // 1% and 1.5% snap to 0.0, the held output
    for reading in [10, 15] {
        assert_eq!(output_after(&mut pot, reading), 0.0);
        assert!(pot.is_waiting_for_grab());
    }
    assert_near(output_after(&mut pot, 500), 0.5);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn a_snap_zone_between_two_levels_puts_the_knob_on_the_held_output() {
    // No level gives 0 dB exactly on these ranges, and the zone does
    static ZONES: [SnapZone<f32>; 1] = [SnapZone::new(0.0, 1.0)];
    static RISING: Config<f32> = Config::new(
        Input::new(0, 4095),
        Output::f32(-60.0, 6.0).snap_zones(&ZONES),
    );
    static REVERSED: Config<f32> = Config::new(
        Input::new(4095, 0),
        Output::f32(-6.0, 60.0).snap_zones(&ZONES),
    );

    for config in [&RISING, &REVERSED] {
        let mut pot = PotHead::new(config);
        pot.set_output(0.0);

        assert_eq!(pot.process(3700), None, "the held output is the target");
        assert_ne!(pot.physical_position(), 0.0);
        assert!(pot.is_waiting_for_grab());
        assert_eq!(pot.output(), 0.0);

        assert!(pot.process(2048).is_some());
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn a_knob_that_has_not_moved_since_the_release_grabs_when_it_moves() {
    for (config, output) in [(&CONFIG, 0.6), (&CONFIG_SLACK, 0.55)] {
        let mut pot = PotHead::new(config);
        pot.process(500);
        pot.release();

        assert_eq!(pot.process(500), None);
        assert!(pot.is_waiting_for_grab());
        assert_near(output_after(&mut pot, 600), output);
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn noise_after_a_release_does_not_grab() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.process(500);
    pot.release();

    for reading in [530, 470, 540, 460] {
        assert_eq!(pot.process(reading), None);
        assert_near(pot.physical_position(), 0.5);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
}

/// The two examples in FEATURES.md, under "Noise Before the Position Settles".
#[test]
fn noise_can_grab_before_the_position_settles() {
    // Right after a turn, the position trails the knob by half the slack
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.process(0);
    assert_near(output_after(&mut pot, 500), 0.45);
    pot.release();
    assert_eq!(pot.process(500), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 540), 0.49);
    assert!(!pot.is_waiting_for_grab());

    // The first reading of a new pot can lie at the edge of the noise
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.set_output(0.49);
    assert_eq!(pot.process(450), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 550), 0.5);
    assert!(!pot.is_waiting_for_grab());

    // Once noise has moved the position as far as it reaches, the slack holds it
    pot.release();
    for reading in [450, 550, 450] {
        assert_eq!(pot.process(reading), None);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
}

#[test]
fn a_knob_moved_since_the_release_is_taken_where_it_is() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.process(300);
    pot.set_output(0.5);
    pot.release();

    // The knob is above the held output, and half the slack behind it is below
    assert_eq!(pot.process(540), None);
    assert_near(pot.physical_position(), 0.54);

    // Moving away from the held output does not cross it
    assert_eq!(pot.process(600), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 440), 0.49);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn set_output_grabs_on_the_first_crossing_after_a_held_reading() {
    // A knob that has not moved since `set_output` stays on the side it was on
    let mut pot = PotHead::new(&CONFIG);
    pot.process(200);
    pot.set_output(0.5);
    assert_eq!(pot.process(200), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 800), 0.8);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn set_output_on_a_grabbed_pot_grabs_on_the_next_reading_that_crosses() {
    for (knob, value, crossing) in [(500, 0.8, 900), (500, 0.2, 100)] {
        let mut pot = PotHead::new(&CONFIG);
        pot.process(knob);
        assert!(!pot.is_waiting_for_grab());

        pot.set_output(value);
        assert!(pot.is_waiting_for_grab());
        assert_near(output_after(&mut pot, crossing), crossing as f32 / 1000.0);
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn set_output_where_the_knob_rests_lets_it_grab_when_it_moves() {
    let mut pot = PotHead::new(&CONFIG);
    pot.process(700);

    // The value the knob gave, as an application stores it in a preset
    pot.set_output(pot.output());
    assert!(pot.is_waiting_for_grab());
    assert_eq!(pot.process(700), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 710), 0.71);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn a_value_that_sweeps_past_an_untouched_knob_is_not_grabbed() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));

    let up: [u8; 31] = core::array::from_fn(|i| 50 + i as u8);
    let down: [u8; 31] = core::array::from_fn(|i| 80 - i as u8);
    for sweep in [up, down] {
        let mut pot = PotHead::new(&MIDI);
        pot.process(2060);
        assert_eq!(pot.output(), 64);

        for value in sweep {
            pot.set_output(value);
            assert_eq!(pot.process(2060), None);
            assert!(pot.is_waiting_for_grab(), "grabbed at {value}");
            assert_eq!(pot.output(), value);
        }
    }
}

#[test]
fn set_output_where_the_knob_rests_keeps_its_side_of_the_next_value() {
    for (value, crossing) in [(0.7, 800), (0.3, 200)] {
        let mut pot = PotHead::new(&CONFIG);
        pot.process(500);
        pot.set_output(0.5);
        pot.set_output(value);

        assert_near(output_after(&mut pot, crossing), crossing as f32 / 1000.0);
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn writing_the_output_back_after_each_reading_keeps_the_knob_in_control() {
    for config in [&CONFIG, &CONFIG_SNAPPED, &CONFIG_SLACK] {
        let mut pot = PotHead::new(config);
        let mut follower = PotHead::new(config);
        for reading in (0..=1000).chain((0..1000).rev()).step_by(7) {
            assert_eq!(pot.process(reading), follower.process(reading));
            assert_eq!(pot.output(), follower.output(), "at {reading}");
            pot.set_output(pot.output());
        }
    }
}

#[test]
fn a_value_between_two_levels_is_grabbed_by_the_next_reading_past_it() {
    // 700 gives the level just above 0.7, and 300 the one just below 0.3
    for (value, nearest, past) in [(0.7, 700, 699), (0.3, 300, 301)] {
        let mut pot = PotHead::new(&CONFIG);
        pot.set_output(value);

        assert_eq!(pot.process(nearest), None);
        assert_near(pot.physical_position(), value);
        assert!(pot.is_waiting_for_grab(), "grabbed at {nearest}");
        assert!(pot.process(past).is_some(), "not grabbed at {past}");
        assert!(!pot.is_waiting_for_grab());
    }
}

/// Call `set_output(value)` before every reading, as automation does, and check that the pot grabs only at the last one.
#[track_caller]
fn assert_grabs_at_the_last<TOut: OutputType + PartialEq + Debug>(
    config: &'static Config<TOut>,
    steps: &[(TOut, u16)],
) {
    let (&(value, crossing), waiting) = steps.split_last().unwrap();
    let mut pot = PotHead::new(config);
    for &(value, reading) in waiting {
        pot.set_output(value);
        assert_eq!(pot.process(reading), None, "at {reading}");
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
    pot.set_output(value);
    assert!(pot.process(crossing).is_some(), "not grabbed at {crossing}");
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(pot.output(), pot.physical_position());
}

#[test]
fn grabs_on_a_crossing_when_set_output_comes_before_every_reading() {
    static MIDI: Config<u8> = Config::new(Input::new(0, 4095), Output::u8(0, 127));

    let up = [100, 230, 360, 490, 620].map(|reading| (0.5, reading));
    let down = [900, 770, 640, 510, 380].map(|reading| (0.5, reading));
    for config in [&CONFIG, &CONFIG_SLACK] {
        assert_grabs_at_the_last(config, &up);
        assert_grabs_at_the_last(config, &down);
    }

    // Readings 2048 to 2079 show 64, and these steps pass over them
    assert_grabs_at_the_last(&MIDI, &[1940, 1990, 2040, 2090].map(|r| (64, r)));
    assert_grabs_at_the_last(&MIDI, &[2190, 2140, 2090, 2040].map(|r| (64, r)));
}

#[test]
fn grabs_on_a_crossing_when_the_value_moves_between_readings() {
    // Towards each other
    assert_grabs_at_the_last(
        &CONFIG,
        &[(0.8, 200), (0.75, 300), (0.7, 400), (0.65, 500), (0.6, 650)],
    );
    // The knob catches up with a value that moves away
    assert_grabs_at_the_last(
        &CONFIG,
        &[(0.3, 100), (0.35, 200), (0.4, 300), (0.45, 420), (0.5, 560)],
    );
}

#[test]
fn a_value_that_passes_the_knob_is_not_a_crossing() {
    // The value passes the knob between the first two steps, which leaves the knob below it
    assert_grabs_at_the_last(&CONFIG, &[(0.4, 500), (0.6, 500), (0.6, 550), (0.6, 650)]);
    assert_grabs_at_the_last(&CONFIG, &[(0.6, 500), (0.4, 500), (0.4, 450), (0.4, 350)]);
}

#[test]
fn set_output_takes_the_side_of_the_snapped_output() {
    let mut pot = PotHead::new(&CONFIG_SNAPPED);
    // The knob is below 0.49, and the 0.5 it snaps to is above
    pot.process(480);
    pot.set_output(0.49);

    assert_eq!(pot.process(470), None);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 400), 0.4);
    assert!(!pot.is_waiting_for_grab());
}

/// Leave a pot at `stored` per mille, resume it with the knob at the first of `waiting`, and check that it grabs only at `grabbing`, where it gives `output`.
#[track_caller]
fn assert_resumed_pot_waits(
    config: &'static Config<f32>,
    stored: u16,
    waiting: &[u16],
    grabbing: u16,
    output: f32,
) {
    let value = stored as f32 / 1000.0;
    let mut pot = PotHead::new(config);
    pot.process(stored);
    assert!(!pot.is_waiting_for_grab());
    pot.release();

    for &reading in waiting {
        assert_near(output_after(&mut pot, reading), value);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
    assert_near(output_after(&mut pot, grabbing), output);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn resumed_pot_waits_below_its_value() {
    for (config, output) in [(&CONFIG, 0.76), (&CONFIG_SLACK, 0.71)] {
        assert_resumed_pot_waits(config, 700, &[200, 200, 400, 640], 760, output);
    }
}

#[test]
fn resumed_pot_waits_above_its_value() {
    for (config, output) in [(&CONFIG, 0.24), (&CONFIG_SLACK, 0.29)] {
        assert_resumed_pot_waits(config, 300, &[800, 800, 600, 360], 240, output);
    }
}

#[test]
fn set_output_on_an_idle_pot_is_enough_to_resume_it() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.process(300);
    assert!(!pot.is_waiting_for_grab());
    pot.release();

    // A preset load while the knob, now at 80%, controls another parameter
    pot.set_output(0.5);
    assert_near(output_after(&mut pot, 800), 0.5);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 400), 0.45);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn first_reading_after_set_output_passes_the_slack() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.set_output(0.02);

    // 4% is within half the slack of the bottom of the range, and above the held output
    assert_eq!(pot.process(40), None);
    assert_near(pot.physical_position(), 0.04);
    assert!(pot.is_waiting_for_grab());

    // Moving away from the held output does not cross it
    assert_eq!(pot.process(500), None);
    assert!(pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn calls_before_the_first_reading_leave_it_the_first() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.set_output(0.5);
    pot.release();
    pot.set_output(0.02);
    pot.release();

    assert_eq!(pot.process(40), None);
    assert_near(pot.physical_position(), 0.04);
    assert!(pot.is_waiting_for_grab());
}

#[test]
fn a_knob_just_short_of_either_end_waits_for_a_value_stored_there() {
    for (stored, short, end) in [(0.0, 5, 0), (1.0, 995, 1000)] {
        let mut pot = PotHead::new(&CONFIG_SLACK);
        pot.set_output(stored);

        assert_eq!(pot.process(short), None);
        assert!(pot.is_waiting_for_grab(), "grabbed {stored} at {short}");
        assert_eq!(pot.process(end), None);
        assert!(!pot.is_waiting_for_grab());
    }
}

#[test]
fn set_output_after_a_reading_keeps_the_slack() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.process(500);
    pot.set_output(0.52);

    // Noise past the held output is not a crossing
    for reading in [530, 480, 540] {
        assert_eq!(pot.process(reading), None);
        assert_near(pot.physical_position(), 0.5);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
    assert_near(output_after(&mut pot, 580), 0.53);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn physical_position_trails_the_knob_by_half_the_slack() {
    let mut pot = PotHead::new(&CONFIG_SLACK);
    pot.set_output(0.7);

    pot.process(300);
    assert_near(pot.physical_position(), 0.3);
    pot.process(330);
    assert_near(pot.physical_position(), 0.3);
    pot.process(400);
    assert_near(pot.physical_position(), 0.35);
    assert_near(pot.output(), 0.7);

    // Grabbed, it still follows the same rule.
    pot.process(800);
    assert!(!pot.is_waiting_for_grab());
    for reading in [830, 740] {
        pot.process(reading);
        assert_near(pot.physical_position(), 0.78);
        assert_near(pot.output(), 0.78);
    }
}

#[test]
fn physical_position_is_after_the_curve() {
    static CONFIG: Config<f32> = Config::new(
        Input::new(0, 1000).slack(0.1),
        Output::f32(0.0, 1.0).audio_taper(),
    );
    let mut pot = PotHead::new(&CONFIG);
    pot.set_output(0.7);

    pot.process(500);
    assert!(pot.is_waiting_for_grab());
    // (0.5 + 5 · 0.5³) / 6
    assert_near(pot.physical_position(), 0.1875);

    // Grabbed, the knob is where the output is.
    pot.process(950);
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(pot.physical_position(), pot.output());
}

#[test]
fn physical_position_ignores_snap_zones() {
    let mut pot = PotHead::new(&CONFIG_SNAPPED);
    pot.process(400);
    assert!(!pot.is_waiting_for_grab());

    pot.process(480);
    assert_near(pot.physical_position(), 0.48);
    assert_near(pot.output(), 0.5);
}
