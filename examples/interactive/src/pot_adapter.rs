use crate::color_scheme::ColorScheme;
use crate::pot_spec::{PotSpec, ZoneSpec};
use crate::renderable_pot::{RenderInfo, RenderablePot, SnapZoneRange};
use num_traits::AsPrimitive;
use pot_head::{OutputType, PotHead};
use std::fmt::Display;

/// Adapts a PotHead<TOut> to the RenderablePot trait
pub struct PotAdapter<TOut: 'static + OutputType> {
    pot: PotHead<TOut>,
    label: &'static str,
    color_scheme: ColorScheme,
    precision: usize,
    last_input: u16,
    /// How many `process()` calls reported a changed output.
    updates: u32,
    input_min: u16,
    input_max: u16,
    output_min: TOut,
    output_max: TOut,
    change_threshold: Option<f32>,
    zones: &'static [ZoneSpec<TOut>],
    /// Whether the knob has to grab the parameter again after a switch.
    grabbing: bool,
}

impl<TOut> PotAdapter<TOut>
where
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display,
{
    pub fn new(mut pot: PotHead<TOut>, spec: &PotSpec<TOut>) -> Self {
        if let Some(value) = spec.stored_output {
            pot.set_output(value);
        }
        let (input_min, input_max) = spec.input_range;
        let (output_min, output_max) = spec.output_range;

        Self {
            pot,
            label: spec.label,
            color_scheme: spec.color_scheme,
            precision: spec.precision,
            last_input: input_min,
            updates: 0,
            input_min,
            input_max,
            output_min,
            output_max,
            change_threshold: spec.change_threshold,
            zones: spec.zones,
            grabbing: spec.stored_output.is_some(),
        }
    }
}

impl<TOut> RenderablePot for PotAdapter<TOut>
where
    TOut: OutputType + PartialOrd + AsPrimitive<f32> + Display,
{
    fn process(&mut self, reading: u16) {
        self.last_input = reading;
        if self.pot.process(reading).is_some() {
            self.updates += 1;
        }
    }

    fn get_render_info(&self) -> RenderInfo {
        let (output_min, output_max) = (self.output_min, self.output_max);

        let input_min_f = f32::from(self.input_min);
        let input_max_f = f32::from(self.input_max);
        let output_min_f = output_min.as_();
        let output_max_f = output_max.as_();
        let output_f = self.pot.output().as_();

        let threshold_info = match self.change_threshold {
            None => "None".to_string(),
            Some(threshold) => format!("{:.1}%", threshold * 100.0),
        };

        // Use the actual input value that was last provided
        let input_f = f32::from(self.last_input);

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

        // The position of an output value in the display range (0.0 = left/min, 1.0 = right/max)
        let bar_position = |value: f32| {
            if display_max_f != display_min_f {
                (value - display_min_f) / (display_max_f - display_min_f)
            } else {
                0.5
            }
        };
        let output_position = bar_position(output_f);

        // Format output range for display
        let (display_min, display_max) = if output_min_f < output_max_f {
            (output_min, output_max)
        } else {
            (output_max, output_min)
        };

        // Calculate threshold positions for visualization
        let threshold_positions = match self.change_threshold {
            None => vec![],
            Some(threshold) => {
                // Show how far from the knob the held output can be before it moves
                let lower_threshold = (input_normalized - threshold).max(0.0);
                let upper_threshold = (input_normalized + threshold).min(1.0);
                vec![lower_threshold, upper_threshold]
            }
        };

        // Convert snap zones to render ranges
        let snap_zones = self
            .zones
            .iter()
            .map(|&(target, margin)| {
                let (target, margin) = (target.as_(), margin.as_());
                SnapZoneRange {
                    min: bar_position(target - margin).max(0.0),
                    max: bar_position(target + margin).min(1.0),
                }
            })
            .collect();

        RenderInfo {
            label: self.label.to_string(),
            threshold_info,
            input_value: self.last_input.to_string(),
            input_range: (self.input_min.to_string(), self.input_max.to_string()),
            output_value: format!("{:.prec$}", output_f, prec = self.precision),
            output_range: (
                format!("{:.prec$}", display_min.as_(), prec = self.precision),
                format!("{:.prec$}", display_max.as_(), prec = self.precision),
            ),
            waiting_for_grab: self.pot.is_waiting_for_grab(),
            physical_value: format!(
                "{:.prec$}",
                self.pot.physical_position().as_(),
                prec = self.precision
            ),
            updates: self.updates,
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

    fn release(&mut self) {
        if self.grabbing {
            self.pot.release();
        }
    }
}
