use crate::color_scheme::ColorScheme;
use crate::pot_adapter::PotAdapter;
use crate::renderable_pot::RenderablePot;
use crossterm::style::Color;
use num_traits::AsPrimitive;
use pot_head::{Config, Input, Output, OutputType, PotHead, SnapZone};
use std::fmt::Display;

/// The color scheme of every pot and the legend
pub const DEFAULT_COLOR_SCHEME: ColorScheme = ColorScheme {
    bar_color: Color::Rgb { r: 0, g: 255, b: 0 },
    processed_indicator_color: Color::Rgb {
        r: 0,
        g: 200,
        b: 255,
    },
    held_indicator_color: Color::Rgb {
        r: 255,
        g: 80,
        b: 255,
    },
    physical_indicator_color: Color::Rgb {
        r: 255,
        g: 165,
        b: 0,
    },
    slack_color: Color::Rgb {
        r: 150,
        g: 150,
        b: 150,
    },
    snap_zone_color: Color::Rgb {
        r: 100,
        g: 200,
        b: 255,
    }, // Light blue for snap zones
};

/// A snap zone as drawn: the same `target` and `margin` passed to `SnapZone::new`, in output units.
pub type ZoneSpec<TOut> = (TOut, TOut);

/// Specification for creating a pot with all its display properties. A `Config` keeps its settings private, so each spec repeats the constants its config is built from.
pub struct PotSpec<TOut: 'static + OutputType> {
    pub label: &'static str,
    pub config: &'static Config<TOut>,
    /// The reading at the bottom of the knob's travel and the one at the top, which is the lower of the two on a reversed pot.
    pub input_range: (u16, u16),
    pub output_range: (TOut, TOut),
    pub slack: Option<f32>,
    pub zones: &'static [ZoneSpec<TOut>],
    /// The parameter's value at startup, for a pot that holds its output until the knob grabs it. `None` for a pot that follows the knob whenever it is selected.
    pub stored_output: Option<TOut>,
    pub color_scheme: ColorScheme,
    pub precision: usize,
}

impl<TOut> PotSpec<TOut>
where
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display + 'static,
{
    pub fn build(&self) -> Box<dyn RenderablePot> {
        Box::new(PotAdapter::new(PotHead::new(self.config), self))
    }
}

pub const INPUT: (u16, u16) = (0, 4095);
const UNIT: (f32, f32) = (0.0, 1.0);

static RAW_POT_CONFIG: Config<f32> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32),
    Output::f32(UNIT.0, UNIT.1),
);

// A pot with an audio taper wired backwards, whose readings fall as the knob turns up
const REVERSED: (u16, u16) = (INPUT.1, INPUT.0);
static REVERSED_POT_CONFIG: Config<f32> = Config::new(
    Input::new(REVERSED.0 as i32, REVERSED.1 as i32),
    Output::f32(UNIT.0, UNIT.1).audio_taper(),
);

static AUDIO_TAPER_POT_CONFIG: Config<f32> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32),
    Output::f32(UNIT.0, UNIT.1).audio_taper(),
);

// A filter cutoff in Hz, which rises by the same musical interval over every equal part of the travel
const CUTOFF_HZ: (f32, f32) = (20.0, 20_000.0);
static EXP_POT_CONFIG: Config<f32> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32),
    Output::f32(CUTOFF_HZ.0, CUTOFF_HZ.1).exponential(),
);

const SLACK: f32 = 0.1;
static SLACK_POT_CONFIG: Config<f32> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32).slack(SLACK),
    Output::f32(UNIT.0, UNIT.1),
);

// A volume in dB that snaps to 0 dB, and to both ends of the range
const VOLUME_DB: (f32, f32) = (-60.0, 6.0);
const SNAP_ZONES: [ZoneSpec<f32>; 3] = [(-60.0, 3.0), (0.0, 2.0), (6.0, 1.0)];
static SNAP_POT_ZONES: [SnapZone<f32>; 3] = [
    SnapZone::new(SNAP_ZONES[0].0, SNAP_ZONES[0].1),
    SnapZone::new(SNAP_ZONES[1].0, SNAP_ZONES[1].1),
    SnapZone::new(SNAP_ZONES[2].0, SNAP_ZONES[2].1),
];
static SNAP_POT_CONFIG: Config<f32> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32),
    Output::f32(VOLUME_DB.0, VOLUME_DB.1).snap_zones(&SNAP_POT_ZONES),
);

const MIDI: (u8, u8) = (0, 127);
static GRABBING_POT_CONFIG: Config<u8> = Config::new(
    Input::new(INPUT.0 as i32, INPUT.1 as i32),
    Output::u8(MIDI.0, MIDI.1),
);

// Pre-defined pot specifications
pub const RAW_POT: PotSpec<f32> = PotSpec {
    label: "Raw Pot",
    config: &RAW_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    slack: None,
    zones: &[],
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const REVERSED_POT: PotSpec<f32> = PotSpec {
    label: "Reversed Audio Taper Pot",
    config: &REVERSED_POT_CONFIG,
    input_range: REVERSED,
    output_range: UNIT,
    slack: None,
    zones: &[],
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const AUDIO_TAPER_POT: PotSpec<f32> = PotSpec {
    label: "Audio Taper Pot",
    config: &AUDIO_TAPER_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    slack: None,
    zones: &[],
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const EXP_POT: PotSpec<f32> = PotSpec {
    label: "Exponential Pot (Hz)",
    config: &EXP_POT_CONFIG,
    input_range: INPUT,
    output_range: CUTOFF_HZ,
    slack: None,
    zones: &[],
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 1,
};

pub const SLACK_POT: PotSpec<f32> = PotSpec {
    label: "Slack Pot",
    config: &SLACK_POT_CONFIG,
    input_range: INPUT,
    output_range: UNIT,
    slack: Some(SLACK),
    zones: &[],
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 3,
};

pub const SNAP_POT: PotSpec<f32> = PotSpec {
    label: "Snap Zones Pot (dB)",
    config: &SNAP_POT_CONFIG,
    input_range: INPUT,
    output_range: VOLUME_DB,
    slack: None,
    zones: &SNAP_ZONES,
    stored_output: None,
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 2,
};

pub const GRABBING_POT: PotSpec<u8> = PotSpec {
    label: "Grabbing Pot",
    config: &GRABBING_POT_CONFIG,
    input_range: INPUT,
    output_range: MIDI,
    slack: None,
    zones: &[],
    stored_output: Some(MIDI.0),
    color_scheme: DEFAULT_COLOR_SCHEME,
    precision: 0,
};
