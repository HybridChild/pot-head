use crate::color_scheme::ColorScheme;
use crate::pot_adapter::PotAdapter;
use crate::renderable_pot::RenderablePot;
use crossterm::style::Color;
use num_traits::AsPrimitive;
use pot_head::{
    Config, GrabMode, Input, Output, OutputType, PotHead, ReadingType, SnapZone, SnapZoneType,
};
use std::fmt::Display;

// Default color scheme for all pots
const DEFAULT_COLOR_SCHEME: ColorScheme = ColorScheme {
    bar_color: Color::Rgb { r: 0, g: 255, b: 0 },
    processed_indicator_color: Color::Rgb {
        r: 0,
        g: 200,
        b: 255,
    },
    physical_indicator_color: Color::Rgb {
        r: 255,
        g: 165,
        b: 0,
    },
    threshold_color: Color::Rgb {
        r: 150,
        g: 150,
        b: 150,
    },
    snap_zone_color: Color::Rgb {
        r: 100,
        g: 200,
        b: 255,
    }, // Light blue for snap zones
    dead_zone_color: Color::Rgb {
        r: 100,
        g: 100,
        b: 100,
    }, // Gray for dead zones
};

/// How a pot's hysteresis is drawn. A `Config` keeps its settings private, so each spec repeats the constants its config is built from.
#[derive(Clone, Copy)]
pub enum HysteresisSpec {
    None,
    ChangeThreshold(f32),
    SchmittTrigger { rising: f32, falling: f32 },
}

/// A snap zone as drawn: the same `target`, `threshold` and type passed to `SnapZone::new`.
pub type ZoneSpec = (f32, f32, SnapZoneType);

/// Specification for creating a pot with all its display properties
pub struct PotSpec<TIn: 'static, TOut: 'static + OutputType> {
    pub label: &'static str,
    pub config: &'static Config<TIn, TOut>,
    pub input_range: (TIn, TIn),
    pub output_range: (TOut, TOut),
    pub hysteresis: HysteresisSpec,
    pub zones: &'static [ZoneSpec],
    pub color_scheme: ColorScheme,
    pub precision: usize,
}

impl<TIn, TOut> PotSpec<TIn, TOut>
where
    TIn: ReadingType + PartialOrd + AsPrimitive<f32> + 'static,
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display + 'static,
    f32: AsPrimitive<TIn> + AsPrimitive<TOut>,
{
    pub fn build(&self) -> Box<dyn RenderablePot> {
        Box::new(PotAdapter::new(PotHead::new(self.config), self))
    }
}

const INPUT: (u16, u16) = (0, 4095);
const UNIT: (f32, f32) = (0.0, 1.0);

static RAW_POT_CONFIG: Config<u16, f32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::f32(UNIT.0, UNIT.1));

const REVERSED: (f32, f32) = (100.0, -100.0);
static REVERSED_POT_CONFIG: Config<u16, f32> = Config::new(
    Input::u16(INPUT.0, INPUT.1),
    Output::f32(REVERSED.0, REVERSED.1),
);

const MIDI: (i32, i32) = (0, 127);
const SCHMITT: (f32, f32) = (0.6, 0.4);
static SCHMITT_POT_CONFIG: Config<u16, i32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::i32(MIDI.0, MIDI.1))
        .schmitt_trigger(SCHMITT.0, SCHMITT.1);

const DECIBELS: (f32, f32) = (-60.0, 0.0);
static LOG_POT_CONFIG: Config<u16, f32> = Config::new(
    Input::u16(INPUT.0, INPUT.1),
    Output::f32(DECIBELS.0, DECIBELS.1),
)
.logarithmic();

const THRESHOLD: f32 = 0.05;
static FILTERED_POT_CONFIG: Config<u16, f32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::f32(UNIT.0, UNIT.1))
        .ema(0.3)
        .change_threshold(THRESHOLD);

// Snap to 0% and 100%, and a dead zone at 50%, each ±10%
const SNAP_ZONES: [ZoneSpec; 3] = [
    (0.0, 0.1, SnapZoneType::Snap),
    (0.5, 0.1, SnapZoneType::Dead),
    (1.0, 0.1, SnapZoneType::Snap),
];
static SNAP_POT_ZONES: [SnapZone; 3] = [
    SnapZone::new(SNAP_ZONES[0].0, SNAP_ZONES[0].1, SNAP_ZONES[0].2),
    SnapZone::new(SNAP_ZONES[1].0, SNAP_ZONES[1].1, SNAP_ZONES[1].2),
    SnapZone::new(SNAP_ZONES[2].0, SNAP_ZONES[2].1, SNAP_ZONES[2].2),
];
static SNAP_POT_CONFIG: Config<u16, f32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::f32(UNIT.0, UNIT.1))
        .snap_zones(&SNAP_POT_ZONES)
        .disjoint_snap_zones();

static _PICKUP_POT_CONFIG: Config<u16, f32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::f32(UNIT.0, UNIT.1))
        .grab_mode(GrabMode::Pickup);

static PASSTHROUGH_POT_CONFIG: Config<u16, f32> =
    Config::new(Input::u16(INPUT.0, INPUT.1), Output::f32(UNIT.0, UNIT.1))
        .grab_mode(GrabMode::PassThrough);

// Pre-defined pot specifications
pub const RAW_POT: PotSpec<u16, f32> = PotSpec {
    label: "Raw Pot",
    config: &RAW_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    hysteresis: HysteresisSpec::None,
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const REVERSED_POT: PotSpec<u16, f32> = PotSpec {
    label: "Reversed Pot",
    config: &REVERSED_POT_CONFIG,
    input_range: INPUT,
    output_range: REVERSED,
    hysteresis: HysteresisSpec::None,
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 2,
};

pub const SCHMITT_POT: PotSpec<u16, i32> = PotSpec {
    label: "Schmitt Pot",
    config: &SCHMITT_POT_CONFIG,
    input_range: INPUT,
    output_range: MIDI,
    hysteresis: HysteresisSpec::SchmittTrigger {
        rising: SCHMITT.0,
        falling: SCHMITT.1,
    },
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 0,
};

pub const LOG_POT: PotSpec<u16, f32> = PotSpec {
    label: "Log Pot (Audio Taper)",
    config: &LOG_POT_CONFIG,
    input_range: INPUT,
    output_range: DECIBELS,
    hysteresis: HysteresisSpec::None,
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const FILTERED_POT: PotSpec<u16, f32> = PotSpec {
    label: "Filtered Pot (EMA)",
    config: &FILTERED_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    hysteresis: HysteresisSpec::ChangeThreshold(THRESHOLD),
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const SNAP_POT: PotSpec<u16, f32> = PotSpec {
    label: "Snap Zones Pot",
    config: &SNAP_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    hysteresis: HysteresisSpec::None,
    zones: &SNAP_ZONES,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const _PICKUP_POT: PotSpec<u16, f32> = PotSpec {
    label: "Pickup Mode Pot",
    config: &_PICKUP_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    hysteresis: HysteresisSpec::None,
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const PASSTHROUGH_POT: PotSpec<u16, f32> = PotSpec {
    label: "PassThrough Mode Pot",
    config: &PASSTHROUGH_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    hysteresis: HysteresisSpec::None,
    zones: &[],
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};
