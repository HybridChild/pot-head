# pot-head

A `no_std` Rust library for processing raw potentiometer inputs in embedded systems.

[![Platform](https://img.shields.io/badge/platform-no_std-blue)](https://github.com/HybridChild/pot-head)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](https://github.com/HybridChild/pot-head)

## Overview

**pot-head** turns a potentiometer's ADC reading into the value the knob controls, such as a volume in dB, a MIDI value or a PWM duty. It maps the reading to your output range through a response curve, holds the output still until the knob moves far enough, snaps to exact values such as 0 dB, and keeps a parameter from jumping when the knob is not where the parameter is.

A reading goes in as a number and the output comes out as a number, so the same code runs on any microcontroller and in a host test. The library does only what has to happen between the two: reading the ADC and filtering its noise come before it, and acting on the output comes after. [DESIGN.md](docs/DESIGN.md#non-goals) explains where that line is drawn.

---

## Key Features

### Core Functionality

- ✅ **Typed output** - An integer or `f32` output (`PotHead<f32>`) from a reading of any integer type that converts to `i32`
- ✅ **Slack** - Hysteresis that holds the output still against noise, without limiting its resolution
- ✅ **Response curves** - Linear, audio taper for a gain, and exponential for a frequency or a time
- ✅ **Snap zones** - Output an exact value, such as 0 dB or the center, anywhere near it
- ✅ **Grabbing** - Holds a parameter's value until the knob reaches it, so a preset change causes no output jump
- ✅ **Static ROM config** - Zero-copy configuration in flash memory, checked at compile time
- ✅ **Fixed-point pipeline** - No floating-point arithmetic at run time for an integer output, and no dependencies

### What This Library Excludes

- ❌ Hardware I/O - no ADC reads, timers, interrupts or HAL integration
- ❌ Dynamic memory allocation
- ❌ Noise filtering - one filter per ADC channel belongs before `process()`; [FEATURES.md](docs/FEATURES.md#noisy-readings) has a recipe
- ❌ Switching on a threshold - compare `output()` with two levels; [FEATURES.md](docs/FEATURES.md#slack) shows how

### Processing Pipeline

Every reading passes through the same stages in a fixed order. [DESIGN.md](docs/DESIGN.md#the-pipeline) shows the order and the reason for each position.

---

## Quick Start

### Add Dependency

```toml
[dependencies]
pot-head = "0.3"
```

### Example - Volume Control with an Audio Taper

```rust
use pot_head::{Config, Input, Output, PotHead, SnapZone};

// Define static configuration (stored in flash)
static VOLUME_CONFIG: Config<f32> = Config::new(
    Input::new(0, 4095)                // 12-bit ADC
        .slack(0.01),                  // 1% of knob travel
    Output::f32(0.0, 1.0)              // Gain, from silence to unity
        .audio_taper()
        // Each zone is a target and a margin in output units, here gain
        .snap_zones(&[
            SnapZone::new(0.0, 0.002), // 0.000-0.002 snaps to silence
            SnapZone::new(1.0, 0.02),  // 0.98-1.00 snaps to unity gain
        ]),
);

// Create potentiometer instance; `new` is const and cannot fail
let mut volume_pot = PotHead::new(&VOLUME_CONFIG);

// In your main loop:
loop {
    let adc_value: u16 = read_adc(); // Your hardware-specific ADC read
    // `Some` only when the output changed
    if let Some(gain) = volume_pot.process(adc_value) {
        set_audio_gain(gain); // Your application logic
    }
}
```

---

## Documentation

- **[FEATURES.md](docs/FEATURES.md)** - Complete feature reference with usage examples
- **[DESIGN.md](docs/DESIGN.md)** - Why the pipeline and the API are shaped as they are
- **[Interactive Example](examples/interactive/README.md)** - Full working demonstration (terminal-based)
- **`cargo doc --open`** - API documentation

---

## Memory Footprint

On a 32-bit target:

| | Size |
|---|------|
| `PotHead` in RAM, per pot | 12 bytes, or 8 with a `u8` or `i8` output |
| `Config` in flash, shared by any number of pots | 36 to 44 bytes, depending on its output type |

**Code in flash**, for a pot with an `f32` output and every stage in use:

| Target | Size |
|--------|------|
| Cortex-M0+ (no FPU) | 1.8KB |
| Cortex-M4F (with FPU) | 452B |

The difference between the targets is the soft-float routines that an `f32` output links on a target without an FPU.

*See [`reports/binary_report.md`](reports/binary_report.md) for detailed analysis of the flash size.*

---

## Performance

**Update cycle** (`process()` call):

| Platform | Configuration | Time | Cycles |
|----------|--------------|------|--------|
| **RP2040** (Cortex-M0+, 125 MHz, no FPU) | Baseline (linear) | 4.34µs | 542 |
| | With audio taper | 4.48µs | 559 |
| | With exponential curve | 3.18µs | 397 |
| | Full featured | 7.45µs | 931 |
| | Full featured, waiting for a grab | 7.80µs | 974 |
| | Baseline, integer output | 1.68µs | 209 |
| **RP2350** (Cortex-M33F, 150 MHz, with FPU) | Baseline (linear) | 1.14µs | 170 |
| | With audio taper | 1.21µs | 181 |
| | With exponential curve | 1.31µs | 196 |
| | Full featured | 1.47µs | 219 |
| | Full featured, waiting for a grab | 1.45µs | 216 |
| | Baseline, integer output | 0.94µs | 141 |

The output is `f32` unless the row says otherwise, and it changes on every call except while the pot waits for a grab. A call in which the slack holds the output costs less, because it stops before the curve.

*See [`reports/rp2040_benchmarks.md`](reports/rp2040_benchmarks.md) and [`reports/rp2350_benchmarks.md`](reports/rp2350_benchmarks.md) for complete benchmark data.*

---

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

---

## Acknowledgments

Designed for the Rust embedded ecosystem.

**Maintained by:** Esben Dueholm Nørgaard ([HybridChild](https://github.com/HybridChild))
