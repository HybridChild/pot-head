use pot_head::*;

// Scenario 1: Baseline (minimal processing)
pub static BASELINE: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

// Scenario 2: With logarithmic curve
pub static WITH_LOG_CURVE: Config<u16, f32> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).logarithmic();

// Scenario 3: Full featured (worst case)
static FULL_FEATURED_ZONES: [SnapZone; 3] = [
    SnapZone::new(0.0, 0.02, SnapZoneType::Snap),
    SnapZone::new(0.5, 0.05, SnapZoneType::Snap),
    SnapZone::new(1.0, 0.02, SnapZoneType::Snap),
];

const FULL_FEATURED_STAGES: Config<u16, f32> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
        .logarithmic()
        .change_threshold(0.01)
        .snap_zones(&FULL_FEATURED_ZONES);

#[cfg(feature = "grab-mode")]
pub static FULL_FEATURED: Config<u16, f32> = FULL_FEATURED_STAGES.grab_mode(GrabMode::Pickup);

#[cfg(not(feature = "grab-mode"))]
pub static FULL_FEATURED: Config<u16, f32> = FULL_FEATURED_STAGES;

// Scenario 4: Type comparison (u16→u16 vs u16→f32)
pub static U16_TO_U16: Config<u16, u16> = Config::new(Input::u16(0, 4095), Output::u16(0, 1000));
