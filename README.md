# pot-head

A `no_std` Rust library for processing raw potmeter inputs in embedded systems.

[![Platform](https://img.shields.io/badge/platform-no_std-blue)](https://github.com/HybridChild/pot-head)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](https://github.com/HybridChild/pot-head)

## Overview

**pot-head** turns a potentiometer's ADC reading into the value the knob controls, such as a volume in dB, a MIDI value or a PWM duty. It maps the reading to your output range through a response curve, holds the output still until the knob moves it far enough, snaps to exact values such as 0 dB, and keeps a parameter from jumping when the knob is not where the parameter is.

A reading goes in as a number and the output comes out as a number, so the same code runs on any microcontroller and in a host test. The library does only what has to happen between the two: reading the ADC and filtering its noise come before it, and acting on the output comes after. [DESIGN.md](docs/DESIGN.md#non-goals) explains where that line is drawn.

---

## Key Features

### Core Functionality

- ✅ **Dual type parameters** - Separate input (ADC) and output types (`PotHead<u16, f32>`)
- ✅ **Response curves** - Linear and logarithmic
- ✅ **Change threshold** - Hysteresis that holds the output still until the knob moves it by more than a set amount
- ✅ **Snap zones** - Snap-to values and dead zones for flexible control configuration
- ✅ **Grab modes** - Pickup and PassThrough for avoiding output jumps
- ✅ **Static ROM config** - Zero-copy configuration in flash memory, checked at compile time
- ✅ **Fixed-point pipeline** - No floating-point arithmetic at run time for an integer output, and no dependencies

### What This Library Excludes

- ❌ Hardware I/O (ADC reads, GPIO, timers)
- ❌ HAL integration
- ❌ Interrupt handling
- ❌ Dynamic memory allocation
- ❌ Noise filtering - one filter per ADC channel belongs before `process()`; [FEATURES.md](docs/FEATURES.md#noisy-readings) has a recipe
- ❌ Switching on a threshold - compare `output()` with two levels; [FEATURES.md](docs/FEATURES.md#change-threshold) shows how

See `docs/FEATURES.md` for complete feature documentation.

### Processing Pipeline

Input processing follows a fixed order:

```
Input (TIn)
  → Normalize to a fixed-point fraction (0.0-1.0)
  → Response Curve
  → Change Threshold
  → Snap Zones
  → Grab Mode
  → Denormalize to TOut
  → Output (TOut)
```

---

## Quick Start

### Add Dependency

```toml
[dependencies]
pot-head = "0.3"

# Without grab mode
pot-head = { version = "0.3", default-features = false }
```

### Example - Logarithmic Volume Control

```rust
use pot_head::{Config, GrabMode, Input, Output, PotHead, SnapZone, SnapZoneType};

// Define static configuration (stored in flash); a broken setting is a compile error
static VOLUME_CONFIG: Config<u16, f32> = Config::new(
    Input::u16(0, 4095),       // 12-bit ADC
    Output::f32(-60.0, 0.0),   // -60dB to 0dB (silence to unity gain)
)
.logarithmic()
.change_threshold(0.01)        // 1% threshold
// Snap zones act on the normalized 0.0-1.0 curve output, not on the dB value
.snap_zones(&[
    SnapZone::new(0.0, 0.02, SnapZoneType::Snap),  // 0.00-0.02 snaps to -60dB
    SnapZone::new(1.0, 0.02, SnapZoneType::Snap),  // 0.98-1.00 snaps to 0dB
])
.grab_mode(GrabMode::PassThrough);

// Create potentiometer instance; `new` is const and cannot fail
let mut volume_pot = PotHead::new(&VOLUME_CONFIG);

// In your main loop:
loop {
    let adc_value: u16 = read_adc(); // Your hardware-specific ADC read
    // `Some` only when the output changed
    if let Some(volume_db) = volume_pot.process(adc_value) {
        set_audio_volume(volume_db); // Your application logic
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

## Feature Flags

| Feature | Description | Dependencies | Default |
|---------|-------------|--------------|---------|
| `grab-mode` | Pickup/PassThrough modes | None | ✅ |

---

## Memory Footprint

On ARM Cortex-M4F/M7 (`thumbv7em-none-eabihf`):

| | Size |
|---|------|
| `PotHead` in RAM, per pot | 16 bytes, or 12 without `grab-mode`, whatever its input and output types |
| `Config` in flash, shared by any number of pots | 32-44 bytes, depending on its input and output types |

**Code in flash**, for a pot with an `f32` output and every stage in use:

| Target | Without `grab-mode` | Default |
|--------|---------------------|---------|
| Cortex-M0+ (no FPU) | 1.8KB | 1.8KB |
| Cortex-M4F (with FPU) | 552B | 584B |

The difference between the targets is the soft-float routines that an `f32` output links on a target without an FPU.

*See [`reports/sizeof_report.md`](reports/sizeof_report.md) and [`reports/binary_report.md`](reports/binary_report.md) for detailed analysis.*

---

## Performance

**Update cycle** (`process()` call):

| Platform | Configuration | Time | Cycles |
|----------|--------------|------|--------|
| **RP2040** (Cortex-M0+, 125 MHz, no FPU) | Baseline (linear) | 6.30µs | 787 |
| | With logarithmic curve | 6.47µs | 808 |
| | Full featured | 6.96µs | 870 |
| | Baseline, integer output | 1.46µs | 182 |
| **RP2350** (Cortex-M33F, 150 MHz, with FPU) | Baseline (linear) | 0.98µs | 146 |
| | With logarithmic curve | 1.10µs | 164 |
| | Full featured | 1.29µs | 193 |
| | Baseline, integer output | 0.91µs | 136 |

The output is `f32` unless the row says otherwise, and it changes on every call. A held output costs less, because it skips the conversion to the output type.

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
