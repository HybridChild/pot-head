# RP2040 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-16 20:13:46  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico (RP2040)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.03s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/pot-head-bench-rp2040`
     Finished in 1.42s

pot-head Hardware Benchmark
===========================

Platform: RP2040 (Cortex-M0+)
CPU: 125 MHz, FPU: None (soft-float)
Target: thumbv6m-none-eabi

PotHead::process() Performance
-----------------------------

Scenario              Cycles      µs
==================  ========  ======
Baseline                 783    6.27
With Log Curve           802    6.42
Full Featured            875    7.00
u16→u16                  185    1.48

```
