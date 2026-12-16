# pot-head sizeof Report

> **Note:** These are reference results for a specific target architecture. Struct sizes
> are deterministic and depend only on the target architecture and compiler version,
> not on hardware. Results should be identical across machines with the same toolchain.

**Generated:** 2026-12-16 20:27:10 UTC

**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)

**Target:** ARM Cortex-M4F/M7 (with FPU) (`thumbv7em-none-eabihf`)

## Component Sizes

| Type | Size (bytes) |
|------|--------------|
| Config<u16, f32> | 44 |
| Config<u16, u16> | 32 |
| Config<u8, f32> | 40 |
| PotHead<u16, f32> | 12 |
| PotHead<u16, u16> | 12 |
| PotHead<u8, f32> | 12 |

## Summary

- **Config storage** (flash): 32-44 bytes (depends on type parameters)
- **Runtime state** (RAM): 12 bytes per `PotHead`, a reference to its config plus its state

These measurements are for **ARM Cortex-M4F/M7 (with FPU)** and represent actual embedded target sizes.

---

*Run `tools/sizeof-calculator/generate-report.sh` to regenerate this report.*
*Optionally specify a target: `generate-report.sh thumbv6m-none-eabi`*
