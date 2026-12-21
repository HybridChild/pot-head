# Interactive Example

Terminal-based demonstration of **pot-head** features.

## Overview

Simulates multiple potentiometers with different configurations, allowing you to explore the library's features interactively. Demonstrates slack, response curves, snap zones, and grabbing in real-time, behind one noise filter on the simulated knob.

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

- **Response curves** - Linear, audio taper, and exponential for a cutoff from 20 Hz to 20 kHz
- **Reversed pot** - A pot with an audio taper wired backwards, which keeps its taper
- **Slack** - The output trails the knob by 5% of its travel, and holds still until the knob has turned back by 10%
- **Snap zones** - A volume from -60 dB to 6 dB that snaps to 0 dB ± 2 dB and to both ends
- **Grabbing** - Holds the output until the knob reaches it

The noise filter is not part of **pot-head**. It is an exponential moving average on the knob's ADC readings (`src/ema.rs`), applied before `process()`. All pots share it, and it sees every reading whichever pot is selected, so it is never behind when you switch pots.

## Display

- **Green bar** - Output value range
- **Cyan marker** - Processed output position
- **Magenta marker** - Held output, while the pot waits for a grab
- **Orange marker** - Physical input position
- **Dotted markers** - Where the slack can hold the output: half the slack on either side of the knob, or out to an end within the whole slack of it
- **Blue zones** - Snap zones
- **Value display** - Shows output value with configured precision
- **Waiting for grab** - The knob has yet to reach the held output. The selected pot also shows where the knob is, in output units
- **Updates** - How many times `process()` reported a changed output. With noise turned up, a pot without slack counts up on every frame and one with it holds still

## Implementation

The example uses a terminal UI built with `crossterm` and simulates ADC noise with configurable intensity. Source code demonstrates:

- Static ROM configuration patterns
- Multiple pots with different output types (`f32`, `u8`)
- Trait-based abstraction for rendering
- Real-time parameter updates

See `src/pot_spec.rs` for configuration examples.
