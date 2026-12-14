use crate::color_scheme::ColorScheme;
use crate::pot_spec::{HysteresisSpec, PotSpec, ZoneSpec};
use crate::renderable_pot::{RenderInfo, RenderablePot, SnapZoneKind, SnapZoneRange};
use num_traits::AsPrimitive;
use pot_head::{OutputType, PotHead, ReadingType, SnapZoneType};
use std::fmt::Display;

/// Adapts a PotHead<TIn, TOut> to the RenderablePot trait
pub struct PotAdapter<TIn: 'static, TOut: 'static + OutputType> {
    pot: PotHead<TIn, TOut>,
    label: &'static str,
    color_scheme: ColorScheme,
    precision: usize,
    last_output: TOut,
    last_input: TIn,
    input_min: TIn,
    input_max: TIn,
    output_min: TOut,
    output_max: TOut,
    hysteresis: HysteresisSpec,
    zones: &'static [ZoneSpec],
}

impl<TIn, TOut> PotAdapter<TIn, TOut>
where
    TIn: ReadingType + PartialOrd + AsPrimitive<f32>,
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display,
    f32: AsPrimitive<TIn> + AsPrimitive<TOut>,
{
    pub fn new(pot: PotHead<TIn, TOut>, spec: &PotSpec<TIn, TOut>) -> Self {
        let (input_min, input_max) = spec.input_range;
        let (output_min, output_max) = spec.output_range;
        // Shown until the first process() call
        let initial_output = if output_min.as_() < output_max.as_() {
            output_min
        } else {
            output_max
        };

        Self {
            pot,
            label: spec.label,
            color_scheme: spec.color_scheme,
            precision: spec.precision,
            last_output: initial_output,
            last_input: input_min,
            input_min,
            input_max,
            output_min,
            output_max,
            hysteresis: spec.hysteresis,
            zones: spec.zones,
        }
    }

    /// Convert normalized input (0.0-1.0) to actual input type
    fn denormalize_input(&self, normalized: f32) -> TIn {
        let min_f = self.input_min.as_();
        let max_f = self.input_max.as_();
        let value_f = min_f + normalized * (max_f - min_f);
        value_f.as_()
    }

    /// Get the output range as (min, max) in ascending order
    fn output_range(&self) -> (TOut, TOut) {
        (self.output_min, self.output_max)
    }
}

impl<TIn, TOut> RenderablePot for PotAdapter<TIn, TOut>
where
    TIn: ReadingType + PartialOrd + AsPrimitive<f32>,
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display,
    f32: AsPrimitive<TIn> + AsPrimitive<TOut>,
{
    fn process(&mut self, normalized_input: f32) {
        let input = self.denormalize_input(normalized_input);
        self.last_input = input;
        self.last_output = self.pot.process(input);
    }

    fn get_render_info(&self) -> RenderInfo {
        let (output_min, output_max) = self.output_range();

        let input_min_f = self.input_min.as_();
        let input_max_f = self.input_max.as_();
        let output_min_f = output_min.as_();
        let output_max_f = output_max.as_();
        let output_f = self.last_output.as_();

        // Format hysteresis info
        let hysteresis_info = match self.hysteresis {
            HysteresisSpec::None => "None".to_string(),
            HysteresisSpec::ChangeThreshold(threshold) => {
                format!("Threshold: {:.1}%", threshold * 100.0)
            }
            HysteresisSpec::SchmittTrigger { rising, falling } => {
                format!("Schmitt: ↑{:.0}% ↓{:.0}%", rising * 100.0, falling * 100.0)
            }
        };

        // Use the actual input value that was last provided
        let input_f = self.last_input.as_();

        // Calculate normalized input position (0.0-1.0)
        let input_normalized = if input_max_f != input_min_f {
            (input_f - input_min_f) / (input_max_f - input_min_f)
        } else {
            0.5
        };

        // Determine display range (always ascending for the bar)
        let (display_min_f, display_max_f) = if output_min_f < output_max_f {
            (output_min_f, output_max_f)
        } else {
            (output_max_f, output_min_f)
        };

        // Calculate output position in the display range (0.0 = left/min, 1.0 = right/max)
        let output_position = if display_max_f != display_min_f {
            (output_f - display_min_f) / (display_max_f - display_min_f)
        } else {
            0.5
        };

        // Format output range for display
        let (display_min, display_max) = if output_min_f < output_max_f {
            (output_min, output_max)
        } else {
            (output_max, output_min)
        };

        // Determine input precision (0 for integers, same as output for floats)
        let input_precision = if input_min_f.fract() == 0.0 && input_max_f.fract() == 0.0 {
            0
        } else {
            self.precision
        };

        // Calculate threshold positions for visualization
        let threshold_positions = match self.hysteresis {
            HysteresisSpec::None => vec![],
            HysteresisSpec::ChangeThreshold(threshold) => {
                // Show the dead zone boundaries around the current input position
                let lower_threshold = (input_normalized - threshold).max(0.0);
                let upper_threshold = (input_normalized + threshold).min(1.0);
                vec![lower_threshold, upper_threshold]
            }
            HysteresisSpec::SchmittTrigger { rising, falling } => {
                vec![falling, rising]
            }
        };

        // Convert snap zones to render ranges
        let snap_zones = self
            .zones
            .iter()
            .map(|&(target, threshold, zone_type)| {
                let min = (target - threshold).max(0.0);
                let max = (target + threshold).min(1.0);
                let kind = match zone_type {
                    SnapZoneType::Snap => SnapZoneKind::Snap,
                    SnapZoneType::Dead => SnapZoneKind::Dead,
                };
                SnapZoneRange { min, max, kind }
            })
            .collect();

        RenderInfo {
            label: self.label.to_string(),
            hysteresis_info,
            input_value: format!("{:.prec$}", input_f, prec = input_precision),
            input_range: (
                format!("{:.prec$}", input_min_f, prec = input_precision),
                format!("{:.prec$}", input_max_f, prec = input_precision),
            ),
            output_value: format!("{:.prec$}", output_f, prec = self.precision),
            output_range: (
                format!("{:.prec$}", display_min.as_(), prec = self.precision),
                format!("{:.prec$}", display_max.as_(), prec = self.precision),
            ),
            output_position,
            threshold_positions,
            snap_zones,
        }
    }

    fn active_color_scheme(&self, is_selected: bool) -> ColorScheme {
        if is_selected {
            self.color_scheme
        } else {
            self.color_scheme.dimmed()
        }
    }

    fn detach(&mut self) {
        self.pot.detach();
    }
}
