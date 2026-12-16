# RP2350 Benchmark Results

> **Note:** These are reference results from specific hardware. Performance may vary
> depending on your hardware revision, toolchain version, and environmental factors.
> Run the benchmark yourself for accurate results on your setup.

**Last Updated:** 2026-12-16 20:12:08  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Hardware:** Raspberry Pi Pico 2 (RP2350)  
**Target:** thumbv8m.main-none-eabihf (Cortex-M33F with FPU)  
**Optimization:** --release (LTO enabled)

## Results

```
    Finished `release` profile [optimized + debuginfo] target(s) in 0.03s
     Running `probe-rs run --chip RP235x --no-timestamps target/thumbv8m.main-none-eabihf/release/pot-head-bench-rp2350`
     Finished in 1.72s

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
Baseline                 147    0.98
With Log Curve           165    1.10
Full Featured            199    1.33
u16→u16                  136    0.91

```
