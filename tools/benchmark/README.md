# pot-head Hardware Benchmarks

Hardware performance benchmarks for **pot-head** using real RP2040 and RP2350 microcontrollers.

## Overview

This tool measures the cycle-accurate performance of `PotHead::process()` on real ARM Cortex-M hardware:

- **RP2040** - Cortex-M0+ @ 125 MHz, soft-float (no FPU)
- **RP2350** - Cortex-M33F @ 150 MHz, hard-float (FPU)

## Hardware Requirements

You need at least one of:

- Raspberry Pi Pico (RP2040)
- Raspberry Pi Pico 2 (RP2350)

## Software Requirements

Install probe-rs for flashing and RTT output:

```bash
cargo install probe-rs-tools
```

## Running Benchmarks

### RP2040

```bash
cd tools/benchmark/rp2040
./run_benchmark.sh
```

Generates: `reports/rp2040_benchmarks.md`

### RP2350

```bash
cd tools/benchmark/rp2350
./run_benchmark.sh
```

Generates: `reports/rp2350_benchmarks.md`

## Benchmark Scenarios

The scenarios, shared by both platforms in `scenarios.rs`:

1. **Baseline** - Linear curve, every stage off (minimal processing)
2. **With Audio Taper** - Audio taper
3. **With Exp Curve** - Exponential curve, 20 to 20000
4. **Full Featured** - Audio taper + slack + snap zones, after the knob has grabbed the parameter
5. **Waiting for Grab** - The full-featured pot while it waits for a grab, which adds the comparisons with the held output
6. **u16→u16** - Integer-only path (u16→u16 vs u16→f32)

## Measurement Details

- **Warmup:** 100 iterations to stabilize CPU state
- **Measurement:** 1000 iterations for statistical accuracy
- **Optimization:** `-O3` with LTO enabled
- **Input:** u16 cycling through 1024, 2048 and 3072, so every call moves the knob past the slack and runs the whole of `process()`. The output changes on every call, except while the pot waits for a grab. A call in which the slack holds the output stops before the curve and costs less.
- **Duration:** 8 seconds per benchmark run

## How It Works

Both platforms run the same measurement, in `harness.rs`. Each crate sets up its chip and passes the harness its timer address and CPU clock.

### Timer-Based Measurement

Both platforms use hardware timers for precise cycle counting:

- **RP2040:** 1 MHz timer at `0x40054000`
- **RP2350:** 1 MHz timer at `0x400B0000`

Microseconds are converted to CPU cycles at the appropriate frequency (125 MHz or 150 MHz).

### Measurement Protocol

```rust
// Warmup (100 iterations)
for _ in 0..100 { f(); asm::dmb(); }

// Measure (1000 iterations)
let start = read_timer();
for _ in 0..1000 { f(); asm::dmb(); }
let end = read_timer();
```

Memory barriers (`asm::dmb()`) prevent instruction reordering that would skew results.

### FPU Validation (RP2350)

The RP2350 benchmark verifies FPU is enabled by reading the `CPACR` register:

```
FPU Enabled: true
```

This confirms hardware floating-point is active.
