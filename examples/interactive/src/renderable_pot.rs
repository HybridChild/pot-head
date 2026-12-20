use crate::color_scheme::ColorScheme;

/// Snap zone range for rendering, as positions on the bar (0.0-1.0)
pub struct SnapZoneRange {
    pub min: f32,
    pub max: f32,
}

/// Information needed to render a pot in the UI
pub struct RenderInfo {
    pub label: String,
    pub threshold_info: String,         // Formatted change threshold
    pub input_value: String,            // Formatted input value
    pub input_range: (String, String),  // (min, max) formatted for display
    pub output_value: String,           // Formatted output value
    pub output_range: (String, String), // (min, max) formatted for display
    pub waiting_for_grab: bool,         // Whether the output is held until the knob reaches it
    pub physical_value: String,         // Knob position at the last process(), in output units
    pub updates: u32,                   // process() calls that reported a changed output
    pub output_position: f32,           // Normalized 0.0-1.0 for bar rendering
    pub threshold_positions: Vec<f32>,  // Normalized threshold positions for visual indicators
    pub snap_zones: Vec<SnapZoneRange>, // Snap zone ranges for bar coloring
}

/// Trait for pots that can be rendered in the interactive demo.
/// This abstracts over specific input/output types.
pub trait RenderablePot {
    /// Update the pot with an ADC reading
    fn process(&mut self, reading: u16);

    /// Get rendering information for this pot
    fn get_render_info(&self) -> RenderInfo;

    /// Get the color scheme, accounting for selection state
    fn active_color_scheme(&self, is_selected: bool) -> ColorScheme;

    /// Release the parameter from the knob when switching away, on a pot that demonstrates grabbing. Any other pot follows the knob again as soon as it is selected.
    fn release(&mut self);
}
