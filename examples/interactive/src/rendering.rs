use crate::app_state::{AppState, adc_reading};
use crate::color_scheme::ColorScheme;
use crate::pot_spec::DEFAULT_COLOR_SCHEME;
use crate::renderable_pot::SnapZoneRange;
use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{Clear, ClearType},
};
use std::io::{Result, Write, stdout};

// Bar properties
pub const BAR_WIDTH: usize = 64;

/// Draws one pot's bar. Both positions are normalized to 0.0–1.0. The processed indicator changes color while the pot waits for a grab.
pub fn render_bar(
    processed_position: f32,
    physical_position: f32,
    waiting_for_grab: bool,
    width: usize,
    colors: &ColorScheme,
    threshold_positions: &[f32],
    snap_zones: &[SnapZoneRange],
) -> String {
    let processed_normalized = processed_position.clamp(0.0, 1.0);
    let physical_normalized = physical_position.clamp(0.0, 1.0);

    // Total character positions inside the bar (excluding the pipe characters)
    let inner_width = width - 2;

    // Calculate positions for both indicators
    let processed_pos = (processed_normalized * (inner_width - 1) as f32).round() as usize;
    let physical_pos = (physical_normalized * (inner_width - 1) as f32).round() as usize;

    // Calculate threshold positions (already normalized 0.0-1.0)
    let threshold_positions_idx: Vec<usize> = threshold_positions
        .iter()
        .map(|&t| (t.clamp(0.0, 1.0) * (inner_width - 1) as f32).round() as usize)
        .collect();

    let mut bar = String::with_capacity(width + 200); // Extra space for ANSI codes

    // Helper to set color
    let set_color = |color: Color| -> String {
        match color {
            Color::Rgb { r, g, b } => format!("\x1b[38;2;{};{};{}m", r, g, b),
            _ => "\x1b[38;2;255;255;255m".to_string(),
        }
    };

    let processed_color = if waiting_for_grab {
        colors.held_indicator_color
    } else {
        colors.processed_indicator_color
    };

    // Start bar
    bar.push_str(&set_color(colors.bar_color));
    bar.push('|');

    // Build the bar character by character
    for i in 0..inner_width {
        // Normalize position to 0.0-1.0
        let normalized_pos = i as f32 / (inner_width - 1) as f32;

        // Check if we need to render the processed indicator "< >" at this position
        let is_processed_left = i + 1 == processed_pos;
        let is_processed_center = i == processed_pos;
        let is_processed_right = i == processed_pos + 1;

        // Check if we need to render the physical indicator "|" at this position
        let is_physical = i == physical_pos;

        // Check if we need to render a threshold marker at this position
        let is_threshold = threshold_positions_idx.contains(&i);

        // Check if this position is in a snap zone
        let in_snap_zone = snap_zones
            .iter()
            .any(|zone| normalized_pos >= zone.min && normalized_pos <= zone.max);

        // Physical indicator has priority (drawn on top)
        if is_physical {
            bar.push_str(&set_color(colors.physical_indicator_color));
            bar.push('|');
            bar.push_str(&set_color(colors.bar_color));
        } else if is_processed_left {
            bar.push_str(&set_color(processed_color));
            bar.push('<');
            bar.push_str(&set_color(colors.bar_color));
        } else if is_processed_center {
            bar.push_str(&set_color(processed_color));
            bar.push('◯');
            bar.push_str(&set_color(colors.bar_color));
        } else if is_processed_right {
            bar.push_str(&set_color(processed_color));
            bar.push('>');
            bar.push_str(&set_color(colors.bar_color));
        } else if is_threshold {
            bar.push_str(&set_color(colors.threshold_color));
            bar.push('┊');
            bar.push_str(&set_color(colors.bar_color));
        } else if in_snap_zone {
            bar.push_str(&set_color(colors.snap_zone_color));
            bar.push('-');
            bar.push_str(&set_color(colors.bar_color));
        } else {
            bar.push('-');
        }
    }

    bar.push('|');

    // Reset color
    bar.push_str("\x1b[0m");

    bar
}

pub fn render(state: &mut AppState) -> Result<()> {
    let mut stdout = stdout();

    // Start with header
    queue!(
        stdout,
        Clear(ClearType::All),
        MoveTo(0, 0),
        Print(""),
        MoveTo(0, 1),
        SetForegroundColor(Color::Blue),
        Print("╔════════════════════════════════════════════════════════════════════════╗"),
        MoveTo(0, 2),
        Print("║                      pot-head Interactive Demo                         ║"),
        MoveTo(0, 3),
        Print("╠════════════════════════════════════════════════════════════════════════╣"),
        ResetColor,
        MoveTo(0, 4),
        Print(""),
    )?;

    let mut line = 5;

    // Render noise control section
    queue!(stdout, MoveTo(0, line), Print(""),)?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        SetForegroundColor(Color::Yellow),
        Print("   Noise Level:"),
        ResetColor,
    )?;
    line += 1;

    // Render noise level bar (simple bar without indicators)
    let noise_bar_width = BAR_WIDTH;
    let noise_filled = (state.noise_level * (noise_bar_width - 2) as f32).round() as usize;
    let mut noise_bar = String::with_capacity(noise_bar_width + 50);
    noise_bar.push_str("\x1b[38;2;255;255;0m"); // Yellow
    noise_bar.push('|');
    for i in 0..(noise_bar_width - 2) {
        if i < noise_filled {
            noise_bar.push('█');
        } else {
            noise_bar.push('-');
        }
    }
    noise_bar.push('|');
    noise_bar.push_str("\x1b[0m");

    queue!(
        stdout,
        MoveTo(0, line),
        Print(format!(
            "     {} {:.0}%",
            noise_bar,
            state.noise_level * 100.0
        )),
    )?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        SetForegroundColor(Color::Yellow),
        Print(format!(
            "   Knob filter: {}",
            if state.filter_enabled { "on" } else { "off" }
        )),
        ResetColor,
    )?;
    line += 1;

    // Read and filter the knob once per frame, ahead of the pots
    let noisy_input = state.get_noisy_input();
    let reading = state.filter_reading(adc_reading(noisy_input));

    // Render each pot
    for (index, pot) in state.pots.iter_mut().enumerate() {
        let is_selected = index == state.selected_pot_index;

        // Only the selected pot gets the knob's reading
        if is_selected {
            pot.process(reading);
        }

        let info = pot.get_render_info();
        let colors = pot.active_color_scheme(is_selected);

        // Add empty line
        queue!(stdout, MoveTo(0, line), Print(""),)?;
        line += 1;

        // Add selection indicator to the label
        let selection_marker = if is_selected { "► " } else { "  " };

        queue!(
            stdout,
            MoveTo(0, line),
            SetForegroundColor(colors.bar_color),
            Print(format!("   {} {}", selection_marker, info.label,)),
            ResetColor,
        )?;
        line += 1;

        queue!(
            stdout,
            MoveTo(0, line),
            Print(format!(
                "     Input  [{} - {}]: {}  (Change threshold: {})",
                info.input_range.0, info.input_range.1, info.input_value, info.threshold_info,
            )),
        )?;
        line += 1;

        // An idle pot gets no readings, so its physical position is not where the knob is now
        let grab_info = match (info.waiting_for_grab, is_selected) {
            (false, _) => String::new(),
            (true, true) => format!("  Waiting for grab, knob at {}", info.physical_value),
            (true, false) => "  Waiting for grab".to_string(),
        };

        queue!(
            stdout,
            MoveTo(0, line),
            Print(format!(
                "     Output [{} - {}]: {}  (Updates: {}){}",
                info.output_range.0,
                info.output_range.1,
                info.output_value,
                info.updates,
                grab_info,
            )),
        )?;
        line += 1;

        // Physical position shows the noisy input for the selected pot, clean input for others
        let physical_position = if is_selected {
            noisy_input
        } else {
            state.normalized_input
        };

        queue!(
            stdout,
            MoveTo(0, line),
            Print(format!(
                "     {}",
                render_bar(
                    info.output_position, // Processed position (normalized output)
                    physical_position,    // Physical position (normalized input with noise)
                    info.waiting_for_grab,
                    BAR_WIDTH,
                    &colors,
                    &info.threshold_positions,
                    &info.snap_zones
                )
            )),
        )?;
        line += 1;
    }

    // Legend
    queue!(stdout, MoveTo(0, line), Print(""),)?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        SetForegroundColor(Color::Blue),
        Print("╠════════════════════════════════════════════════════════════════════════╣"),
    )?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        Print("║  Legend:  "),
        SetForegroundColor(DEFAULT_COLOR_SCHEME.physical_indicator_color),
        Print("|"),
        SetForegroundColor(Color::Blue),
        Print(" Physical  "),
        SetForegroundColor(DEFAULT_COLOR_SCHEME.processed_indicator_color),
        Print("<◯>"),
        SetForegroundColor(Color::Blue),
        Print(" Processed  "),
        SetForegroundColor(DEFAULT_COLOR_SCHEME.threshold_color),
        Print("┊"),
        SetForegroundColor(Color::Blue),
        Print(" Threshold  "),
        SetForegroundColor(DEFAULT_COLOR_SCHEME.snap_zone_color),
        Print("-"),
        SetForegroundColor(Color::Blue),
        Print(" Snap  "),
        SetForegroundColor(DEFAULT_COLOR_SCHEME.held_indicator_color),
        Print("<◯>"),
        SetForegroundColor(Color::Blue),
        Print(" Held     ║"),
    )?;
    line += 1;

    // Footer
    queue!(
        stdout,
        MoveTo(0, line),
        Print("╠════════════════════════════════════════════════════════════════════════╣"),
    )?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        Print("║ ← → input  |  + - noise  |  f filter  |  ↑ ↓ select pot  |  q/Esc quit ║"),
    )?;
    line += 1;

    queue!(
        stdout,
        MoveTo(0, line),
        Print("╚════════════════════════════════════════════════════════════════════════╝"),
        ResetColor,
    )?;

    stdout.flush()?;
    Ok(())
}
