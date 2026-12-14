use pot_head::*;

// Scenario 1: Baseline (minimal processing)
pub static BASELINE: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

// Scenario 2: With EMA filter
pub static WITH_EMA: Config<u16, f32> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).ema(0.3);

// Scenario 3: With logarithmic curve
pub static WITH_LOG_CURVE: Config<u16, f32> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).logarithmic();

// Scenario 4: Full featured (worst case)
static FULL_FEATURED_ZONES: [SnapZone; 3] = [
    SnapZone::new(0.0, 0.02, SnapZoneType::Snap),
    SnapZone::new(0.5, 0.05, SnapZoneType::Snap),
    SnapZone::new(1.0, 0.02, SnapZoneType::Snap),
];

const FULL_FEATURED_STAGES: Config<u16, f32> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
        .ema(0.3)
        .logarithmic()
        .change_threshold(0.01)
        .snap_zones(&FULL_FEATURED_ZONES);

#[cfg(feature = "grab-mode")]
pub static FULL_FEATURED: Config<u16, f32> = FULL_FEATURED_STAGES.grab_mode(GrabMode::Pickup);

#[cfg(not(feature = "grab-mode"))]
pub static FULL_FEATURED: Config<u16, f32> = FULL_FEATURED_STAGES;

// Scenario 5: MovingAverage filter (window=4)
#[cfg(feature = "moving-average")]
pub static MA_WINDOW_4: Config<u16, f32, 4> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).moving_average();

// Scenario 6: MovingAverage filter (window=16)
#[cfg(feature = "moving-average")]
pub static MA_WINDOW_16: Config<u16, f32, 16> =
    Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0)).moving_average();

// Scenario 7: Type comparison (u16→u16 vs u16→f32)
pub static U16_TO_U16: Config<u16, u16> =
    Config::new(Input::u16(0, 4095), Output::u16(0, 1000)).ema(0.3);
