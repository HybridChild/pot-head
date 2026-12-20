# RP2040 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-20 17:08:56  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico (RP2040)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.02s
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
Baseline                 482    3.86
With Log Curve           497    3.98
Full Featured            920    7.36
Waiting for Grab        1008    8.07
u16→u16                  170    1.37

```
