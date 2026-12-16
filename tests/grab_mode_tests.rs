mod common;
use common::{assert_near, output_after};

use pot_head::{Config, GrabMode, Input, Output, PotHead, SnapZone, SnapZoneType};

static CONFIG_NONE: Config<u16, f32> = Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0));

static CONFIG_PICKUP: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0)).grab_mode(GrabMode::Pickup);

static CONFIG_PICKUP_SNAPPED: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .snap_zones(&[SnapZone::new(0.5, 0.05, SnapZoneType::Snap)])
        .grab_mode(GrabMode::Pickup);

static CONFIG_PICKUP_BOTTOM_SNAP: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .snap_zones(&[SnapZone::new(0.0, 0.02, SnapZoneType::Snap)])
        .grab_mode(GrabMode::Pickup);

static CONFIG_PICKUP_DEAD: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .snap_zones(&[SnapZone::new(0.5, 0.05, SnapZoneType::Dead)])
        .grab_mode(GrabMode::Pickup);

fn create_test_config(grab_mode: GrabMode) -> &'static Config<u16, f32> {
    match grab_mode {
        GrabMode::None => &CONFIG_NONE,
        GrabMode::Pickup => &CONFIG_PICKUP,
    }
}

#[test]
fn test_grab_mode_none() {
    let config = create_test_config(GrabMode::None);
    let mut pot = PotHead::new(config);

    // No grab mode - output follows input immediately
    assert_near(output_after(&mut pot, 500), 0.5);
    assert_near(output_after(&mut pot, 200), 0.2);
    assert_near(output_after(&mut pot, 800), 0.8);

    // Always grabbed in None mode
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_pickup_mode_from_below() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Set virtual value to 70%
    pot.set_virtual_value(0.7);

    // Pot is at 20% (below virtual value)
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 200), 0.7); // Locked

    // Move upward but not crossing yet
    assert_near(output_after(&mut pot, 500), 0.7); // Still locked

    // Cross virtual value from below
    assert_near(output_after(&mut pot, 700), 0.7); // Grabbed!
    assert!(!pot.is_waiting_for_grab());

    // Now follows
    assert_near(output_after(&mut pot, 800), 0.8);
}

#[test]
fn test_pickup_mode_from_above() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Set virtual value to 30%
    pot.set_virtual_value(0.3);

    // Pot is at 80% (above virtual value)
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 800), 0.3); // Locked

    // Move downward but not crossing yet
    assert_near(output_after(&mut pot, 500), 0.3); // Still locked

    // Cross virtual value from above
    assert_near(output_after(&mut pot, 300), 0.3); // Grabbed!
    assert!(!pot.is_waiting_for_grab());

    // Now follows
    assert_near(output_after(&mut pot, 200), 0.2);
}

#[test]
fn test_pickup_mode_bidirectional() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Set virtual value to 50%
    pot.set_virtual_value(0.5);

    // Test crossing from below
    pot.set_virtual_value(0.5);
    assert_near(output_after(&mut pot, 200), 0.5); // Below, locked
    assert_near(output_after(&mut pot, 500), 0.5); // Grabbed from below
    assert!(!pot.is_waiting_for_grab());

    // Reset for next test
    pot.set_virtual_value(0.5);

    // Test crossing from above
    assert_near(output_after(&mut pot, 800), 0.5); // Above, locked
    assert_near(output_after(&mut pot, 500), 0.5); // Grabbed from above
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_physical_position_tracking() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Set virtual value to 70%
    pot.set_virtual_value(0.7);

    // Move pot to 30%
    pot.process(300);
    assert_near(pot.output(), 0.7); // Virtual locked at 70%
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
fn test_set_virtual_value_resets_grab() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Grab pot at its initial 0% and move it to 50%
    pot.process(0);
    pot.process(500);
    assert!(!pot.is_waiting_for_grab());

    // Simulate automation/preset change
    pot.set_virtual_value(0.8);
    assert!(pot.is_waiting_for_grab()); // Now waiting for grab again

    // Pot still at 50%, needs to move to 80%
    assert_near(output_after(&mut pot, 500), 0.8); // Locked
    assert_near(output_after(&mut pot, 600), 0.8); // Still locked
    assert_near(output_after(&mut pot, 800), 0.8); // Grabbed!
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_pickup_exact_crossing() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    pot.set_virtual_value(0.5);

    // Move from below to exactly virtual value
    pot.process(300); // Below
    assert_near(output_after(&mut pot, 500), 0.5); // Exact crossing
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_grab_mode_helpers() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    pot.set_virtual_value(0.7);
    pot.process(300);

    // Waiting for grab
    assert!(pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.7);
    assert_near(pot.physical_position(), 0.3);

    // Grab
    pot.process(700);
    assert!(!pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.7);
    assert_near(pot.physical_position(), 0.7);
}

#[test]
fn test_release_method() {
    let config = create_test_config(GrabMode::Pickup);
    let mut pot = PotHead::new(config);

    // Grab pot at its initial 0% and move it to 60%
    pot.process(0);
    pot.process(600);
    assert!(!pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.6);

    // Move pot to 40%
    pot.process(400);
    assert_near(pot.output(), 0.4);

    // Release - should ungrab and keep the output as the virtual value
    pot.release();
    assert!(pot.is_waiting_for_grab()); // Now waiting for grab
    assert_near(pot.output(), 0.4); // Virtual value set to last physical
    assert_near(pot.physical_position(), 0.4);

    // Pot still rests on 40%, which grabs it without moving the output
    assert_near(output_after(&mut pot, 400), 0.4);

    assert!(!pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 600), 0.6);
}

#[test]
fn test_release_for_mode_switching() {
    // Simulate switching between volume and backlight control
    let volume_config = create_test_config(GrabMode::Pickup);
    let backlight_config = create_test_config(GrabMode::Pickup);

    let mut volume_pot = PotHead::new(volume_config);
    let mut backlight_pot = PotHead::new(backlight_config);

    // Volume mode: pot grabbed at its initial 0% and moved to 50%
    volume_pot.process(0);
    volume_pot.process(500);
    assert_near(volume_pot.output(), 0.5);
    assert!(!volume_pot.is_waiting_for_grab());

    // Move to 70%
    volume_pot.process(700);
    assert_near(volume_pot.output(), 0.7);

    // Switch to backlight mode - release volume
    volume_pot.release();
    assert!(volume_pot.is_waiting_for_grab());
    assert_near(volume_pot.output(), 0.7); // Virtual stays at last physical

    // The backlight is stored at 30%, so the knob at 70% does not move it
    backlight_pot.set_virtual_value(0.3);
    assert_near(output_after(&mut backlight_pot, 700), 0.3);
    assert!(backlight_pot.is_waiting_for_grab());

    // Coming down past 30% grabs the backlight, which then follows the pot
    assert_near(output_after(&mut backlight_pot, 200), 0.2);
    assert_near(output_after(&mut backlight_pot, 600), 0.6);
}

#[test]
fn test_release_preserves_snapped_virtual_value() {
    // release() must keep the snapped output as the virtual value, not the physical position:
    // the raw position inside the snap zone would make the held value drift (e.g. 0.48
    // instead of 0.5) when the user returns to this parameter.
    let mut pot = PotHead::new(&CONFIG_PICKUP_SNAPPED);

    // Simulate a parameter already set to the snap target (0.5).
    pot.set_virtual_value(0.5);

    // Pot starts below virtual value; the first reading has no previous one to cross from.
    pot.process(300);
    // Cross the virtual value from below — physical 480 is inside the snap zone,
    // so snapped = 0.5, which equals the virtual value → grabbed.
    pot.process(480);
    assert!(!pot.is_waiting_for_grab());
    assert_near(pot.output(), 0.5);

    // Physical pot drifts slightly inside the snap zone (530 → snapped to 0.5).
    // physical_position ≈ 0.53, but last_output == 0.5.
    pot.process(530);
    assert_near(pot.output(), 0.5);

    // Release — pot is grabbed; physical_position is ~0.53, last_output is 0.5.
    pot.release();
    assert!(pot.is_waiting_for_grab());
    // The virtual value must be the snapped output (0.5), not the raw physical position (~0.53).
    assert_near(pot.output(), 0.5);
}

static CONFIG_PICKUP_WIDE: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 200.0)).grab_mode(GrabMode::Pickup);

#[test]
fn test_grab_mode_getters_use_output_space() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_WIDE);

    pot.set_virtual_value(150.0);
    pot.process(250);
    assert!(pot.is_waiting_for_grab());
    assert_near(pot.output(), 150.0);
    assert_near(pot.physical_position(), 50.0);

    // A value read back from the pot can be written back unchanged.
    pot.set_virtual_value(pot.output());
    assert_near(pot.output(), 150.0);
    assert_near(output_after(&mut pot, 250), 150.0);
}

#[test]
fn test_pickup_grabs_pot_resting_at_initial_virtual_value() {
    let mut pot = PotHead::new(&CONFIG_PICKUP);

    // A new pot's virtual value is 0.0, where this pot rests
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert!(!pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 0), 0.0);
}

#[test]
fn test_pickup_grabs_pot_swept_up_from_initial_virtual_value() {
    let mut pot = PotHead::new(&CONFIG_PICKUP);

    pot.process(0);
    assert_near(output_after(&mut pot, 300), 0.3);
    assert_near(output_after(&mut pot, 600), 0.6);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_pickup_holds_initial_virtual_value_below_the_knob() {
    let mut pot = PotHead::new(&CONFIG_PICKUP);

    // A new pot's virtual value is 0.0, so a knob that starts at 70% has to come down to it
    assert_eq!(output_after(&mut pot, 700), 0.0);
    assert_eq!(output_after(&mut pot, 800), 0.0);
    assert!(pot.is_waiting_for_grab());
    assert_eq!(output_after(&mut pot, 0), 0.0);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_pickup_grabs_pot_resting_at_set_virtual_value() {
    let mut pot = PotHead::new(&CONFIG_PICKUP);

    pot.set_virtual_value(0.5);
    assert_near(output_after(&mut pot, 500), 0.5);
    assert!(!pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 600), 0.6);
}

#[test]
fn test_pickup_grabs_pot_resting_in_snap_zone_at_initial_virtual_value() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_BOTTOM_SNAP);

    // 1% snaps to 0.0, the initial virtual value
    assert_eq!(output_after(&mut pot, 10), 0.0);
    assert!(!pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 500), 0.5);
}

#[test]
fn test_pickup_dead_zone_does_not_grab_value_knob_never_reached() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_DEAD);
    pot.set_virtual_value(0.9);

    assert_near(output_after(&mut pot, 500), 0.9);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 560), 0.9);
    assert!(pot.is_waiting_for_grab());
}

#[test]
fn test_pickup_grabs_virtual_value_inside_dead_zone() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_DEAD);
    pot.set_virtual_value(0.5);

    assert_near(output_after(&mut pot, 600), 0.5);
    assert!(pot.is_waiting_for_grab());

    // Crossing 50% downward inside the dead zone grabs without a jump
    assert_near(output_after(&mut pot, 480), 0.5);
    assert!(!pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 300), 0.3);
}

static CONFIG_PICKUP_THRESHOLD: Config<u16, f32> =
    Config::new(Input::u16(0, 1000), Output::f32(0.0, 1.0))
        .change_threshold(0.05)
        .grab_mode(GrabMode::Pickup);

/// Leave a pot at `stored` per mille, resume it with the knob at the first of `waiting`, and check that it grabs only at `grabbing`.
#[track_caller]
fn assert_resumed_pot_waits(
    config: &'static Config<u16, f32>,
    stored: u16,
    waiting: &[u16],
    grabbing: u16,
) {
    let value = stored as f32 / 1000.0;
    let mut pot = PotHead::new(config);
    pot.set_virtual_value(value);
    pot.process(stored);
    assert!(!pot.is_waiting_for_grab());
    pot.release();

    for &reading in waiting {
        assert_near(output_after(&mut pot, reading), value);
        assert!(pot.is_waiting_for_grab(), "grabbed at {reading}");
    }
    assert_near(output_after(&mut pot, grabbing), grabbing as f32 / 1000.0);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_resumed_pot_waits_below_its_value() {
    for config in [&CONFIG_PICKUP, &CONFIG_PICKUP_THRESHOLD] {
        assert_resumed_pot_waits(config, 700, &[200, 200, 400, 640], 760);
    }
}

#[test]
fn test_resumed_pot_waits_above_its_value() {
    for config in [&CONFIG_PICKUP, &CONFIG_PICKUP_THRESHOLD] {
        assert_resumed_pot_waits(config, 300, &[800, 800, 600, 360], 240);
    }
}

#[test]
fn test_set_virtual_value_on_an_idle_pot_is_enough_to_resume_it() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_THRESHOLD);
    pot.process(0);
    pot.process(300);
    assert!(!pot.is_waiting_for_grab());

    // A preset load while the knob, now at 80%, controls another parameter
    pot.set_virtual_value(0.5);
    assert_near(output_after(&mut pot, 800), 0.5);
    assert!(pot.is_waiting_for_grab());
    assert_near(output_after(&mut pot, 400), 0.4);
    assert!(!pot.is_waiting_for_grab());
}

#[test]
fn test_physical_position_moves_only_past_the_change_threshold() {
    let mut pot = PotHead::new(&CONFIG_PICKUP_THRESHOLD);
    pot.set_virtual_value(0.7);

    pot.process(300);
    assert_near(pot.physical_position(), 0.3);
    pot.process(330);
    assert_near(pot.physical_position(), 0.3);
    pot.process(400);
    assert_near(pot.physical_position(), 0.4);
    assert_near(pot.output(), 0.7);

    // Grabbed, it still follows the same rule.
    pot.process(800);
    assert!(!pot.is_waiting_for_grab());
    pot.process(830);
    assert_near(pot.physical_position(), 0.8);
    assert_near(pot.output(), 0.8);
}

#[test]
fn test_physical_position_ignores_snap_and_dead_zones() {
    for config in [&CONFIG_PICKUP_SNAPPED, &CONFIG_PICKUP_DEAD] {
        let mut pot = PotHead::new(config);
        pot.process(0);
        pot.process(400);
        assert!(!pot.is_waiting_for_grab());

        pot.process(480);
        assert_near(pot.physical_position(), 0.48);
        assert!((pot.output() - 0.48).abs() > 0.01);
    }
}
