# Interactive Example

Terminal-based demonstration of **pot-head** features.

## Overview

Simulates multiple potentiometers with different configurations, allowing you to explore all library features interactively. Demonstrates response curves, hysteresis, snap zones, and grab modes in real-time, behind one noise filter on the simulated knob.

## Running

```bash
cargo run --release
```

## Controls

| Key | Action |
|-----|--------|
| `←` / `→` | Move potentiometer left/right |
| `↑` / `↓` | Select different potentiometer |
| `+` / `-` | Increase/decrease noise level |
| `f` | Turn the knob's noise filter on/off |
| `q` / `Esc` | Quit |

## Features Demonstrated

Each potentiometer showcases different pot-head configurations:

- **Response curves** - Linear and logarithmic
- **Hysteresis** - Change threshold and Schmitt trigger
- **Snap zones** - Snap-to values and dead zones
- **Grab modes** - Pickup and PassThrough behavior

The noise filter is not part of **pot-head**. It is an exponential moving average on the knob's ADC readings (`src/ema.rs`), applied before `process()`. All pots share it, and it sees every reading whichever pot is selected, so it is never behind when you switch pots.

## Display

- **Green bar** - Output value range
- **Cyan marker** - Processed output position
- **Orange marker** - Physical input position (during grab mode)
- **Blue zones** - Snap zones
- **Gray zones** - Dead zones
- **Value display** - Shows output value with configured precision
- **Updates** - How many times `process()` reported a changed output. With noise turned up, a pot without hysteresis counts up on every frame and one with hysteresis holds still

## Implementation

The example uses a terminal UI built with `crossterm` and simulates ADC noise with configurable intensity. Source code demonstrates:

- Static ROM configuration patterns
- Multiple pots with different type parameters (`u16→f32`, `u16→u16`)
- Trait-based abstraction for rendering
- Real-time parameter updates

See `src/pot_spec.rs` for configuration examples.
