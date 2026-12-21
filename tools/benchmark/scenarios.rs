use pot_head::*;

// Scenario 1: Baseline (minimal processing)
pub static BASELINE: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0));

// Scenario 2: With logarithmic curve
pub static WITH_LOG_CURVE: Config<f32> =
    Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0).logarithmic());

// Scenario 3: With exponential curve
pub static WITH_EXP_CURVE: Config<f32> = Config::new(
    Input::new(0, 4095),
    Output::f32(20.0, 20_000.0).exponential(),
);

// Scenarios 4 and 5: Every stage on, measured after the knob has grabbed the parameter and while the pot waits for a grab
static FULL_FEATURED_ZONES: [SnapZone<f32>; 3] = [
    SnapZone::new(0.0, 0.02),
    SnapZone::new(0.5, 0.05),
    SnapZone::new(1.0, 0.04),
];

pub static FULL_FEATURED: Config<f32> = Config::new(
    Input::new(0, 4095).slack(0.02),
    Output::f32(0.0, 1.0)
        .logarithmic()
        .snap_zones(&FULL_FEATURED_ZONES),
);

// Scenario 6: Type comparison (u16→u16 vs u16→f32)
pub static U16_TO_U16: Config<u16> = Config::new(Input::new(0, 4095), Output::u16(0, 1000));
