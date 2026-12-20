# RP2040 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-20 16:26:06  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico (RP2040)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.03s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/pot-head-bench-rp2040`
     Finished in 1.54s

pot-head Hardware Benchmark
===========================

Platform: RP2040 (Cortex-M0+)
CPU: 125 MHz, FPU: None (soft-float)
Target: thumbv6m-none-eabi

PotHead::process() Performance
-----------------------------

Scenario              Cycles      µs
==================  ========  ======
Baseline                 486    3.89
With Log Curve           503    4.03
Full Featured            918    7.35
u16→u16                  167    1.34

```
