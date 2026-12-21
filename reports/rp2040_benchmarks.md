# RP2040 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-21 17:26:00  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico (RP2040)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.03s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/pot-head-bench-rp2040`
     Finished in 1.57s

pot-head Hardware Benchmark
===========================

Platform: RP2040 (Cortex-M0+)
CPU: 125 MHz, FPU: None (soft-float)
Target: thumbv6m-none-eabi

PotHead::process() Performance
-----------------------------

Scenario              Cycles      µs
==================  ========  ======
Baseline                 542    4.34
With Audio Taper         559    4.48
With Exp Curve           397    3.18
Full Featured            931    7.45
Waiting for Grab         974    7.80
u16→u16                  209    1.68

```
