# Interactive Example

Terminal-based demonstration of **pot-head** features.

## Overview

Simulates multiple potentiometers with different configurations, allowing you to explore the library's features interactively. Demonstrates response curves, the change threshold, snap zones, and grabbing in real-time, behind one noise filter on the simulated knob.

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
- **Reversed pot** - A logarithmic pot wired backwards, which keeps its taper
- **Change threshold** - Holds the output still until the knob moves by more than 5% of its travel
- **Snap zones** - A volume from -60 dB to 6 dB that snaps to 0 dB ± 2 dB and to both ends
- **Grabbing** - Holds the output until the knob reaches it

The noise filter is not part of **pot-head**. It is an exponential moving average on the knob's ADC readings (`src/ema.rs`), applied before `process()`. All pots share it, and it sees every reading whichever pot is selected, so it is never behind when you switch pots.

## Display

- **Green bar** - Output value range
- **Cyan marker** - Processed output position
- **Magenta marker** - Held output, while the pot waits for a grab
- **Orange marker** - Physical input position
- **Dotted markers** - The change threshold on either side of the knob
- **Blue zones** - Snap zones
- **Value display** - Shows output value with configured precision
- **Waiting for grab** - The knob has yet to reach the held output. The selected pot also shows where the knob is, in output units
- **Updates** - How many times `process()` reported a changed output. With noise turned up, a pot without a change threshold counts up on every frame and one with it holds still

## Implementation

The example uses a terminal UI built with `crossterm` and simulates ADC noise with configurable intensity. Source code demonstrates:

- Static ROM configuration patterns
- Multiple pots with different output types (`f32`, `u8`)
- Trait-based abstraction for rendering
- Real-time parameter updates

See `src/pot_spec.rs` for configuration examples.
