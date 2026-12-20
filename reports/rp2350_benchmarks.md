# RP2350 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-20 16:28:23  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico 2 (RP2350)  
**Target:** thumbv8m.main-none-eabihf (Cortex-M33F with FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.08s
     Running `probe-rs run --chip RP235x --no-timestamps target/thumbv8m.main-none-eabihf/release/pot-head-bench-rp2350`
     Finished in 1.69s

pot-head Hardware Benchmark
===========================

Platform: RP2350 (Cortex-M33F)
CPU: 150 MHz, FPU: Single-precision (hard-float)
Target: thumbv8m.main-none-eabihf
FPU Enabled: true

PotHead::process() Performance
-----------------------------

Scenario              Cycles      µs
==================  ========  ======
Baseline                 136    0.91
With Log Curve           153    1.02
Full Featured            188    1.26
u16→u16                  124    0.83

```
