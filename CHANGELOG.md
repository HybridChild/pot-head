# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.0] - 2026-12-23

### Added
- `Input` and `Output` ranges, as in `Input::new(0, 4095)` and `Output::f32(0.0, 100.0)`. A reading range is given as `i32` and spans at most 65535. An output range is built by a `const fn` named after its type: `u8`, `u16`, `u32`, `i8`, `i16`, `i32` or `f32`.
- An exponential response curve, `.exponential()` on an `Output`, for a parameter judged by ratio, such as a frequency or a time: from 20 Hz to 20 kHz, half travel gives 632 Hz. The range has to start above 0. It is computed in integer arithmetic, within 0.02% of the exact value.
- `PotHead` derives `Clone` and `Debug`, and `Config` derives `Clone`, `Copy` and `Debug`.
- `PotHead::output()` returns the pot's current output.
- `PotHead::release()`, which makes the knob let go of the parameter so that it has to grab it again. Call it on the outgoing pot when a knob switches between parameters.
- `rust-version` in `Cargo.toml`: the crate needs Rust 1.85 or later.

### Changed
- `PotHead` and `Config` take only the output type, as in `PotHead<f32>` instead of `PotHead<u16, f32>`. `PotHead::process()` takes a reading of any type that converts to `i32` without loss: `u8`, `u16`, `i8`, `i16` or `i32`.
- `PotHead::process()` returns `Option<TOut>`: `Some` on a new pot's first reading and whenever the output changed, and `None` while the output is held. A call in which the slack holds the output does no floating-point arithmetic.
- A `Config` is built by `const fn`s instead of a struct literal: `Config::new(input, output)`, with every stage off until `.slack(s)` is called on the `Input`, or `.audio_taper()`, `.exponential()` or `.snap_zones(zones)` on the `Output`. Each panics on a broken setting, which in a `static` is a compile error. The fields are private.
- `PotHead::new` is a `const fn` and returns the pot rather than a `Result`, so a pot can be a `static`.
- A `PotHead` takes 12 bytes of RAM on a 32-bit target, or 8 with a `u8` or `i8` output, down from 40, or from 24 without the `grab-mode` feature.
- The pipeline runs in fixed point, with 1.0 as `0x8000`. A pot with an integer output does no floating-point arithmetic, and the slack and an `f32` output resolve to 1/32768 of the range.
- An integer output is rounded to the nearest step instead of truncated.
- A pot is reversed by its reading range, as in `Input::new(4095, 0)`, instead of by an `output_min` above `output_max`, which no longer compiles. A reversed pot with an audio taper now has the same taper as any other: 0.19 at half travel instead of 0.82.
- `ResponseCurve::Logarithmic` is always available, as `.audio_taper()`. The curve is `(x + 5x³) / 6` instead of `(e^(3x) − 1) / (e^3 − 1)`, which needs no math library and stays within 0.65 dB of the old one: half travel gives 0.1875 instead of 0.1824.
- Snap zones are in output units instead of fractions of the range, and output their target exactly: `SnapZone::new(0.0, 1.0)` on an output in dB is 0 dB ± 1 dB. `SnapZone::new` takes only the target and the margin, which was called the threshold. The type parameter of `SnapZone` is the output type, its fields are private, and `Output::snap_zones` panics on a target outside the output range or a negative margin.
- The change threshold is now the slack of the `Input`, which is how far the knob can turn back before the output follows: `HysteresisMode::ChangeThreshold { threshold: 0.01 }` becomes `.slack(0.015)`. The output trails the knob by half the slack instead of moving in steps of the threshold, so at that slack a slow turn passes through every MIDI value, and an `f32` pot reports on nearly every reading while the knob turns. The slack applies before the response curve instead of after it, so it is a fraction of knob travel rather than of the output range. With an audio taper, set it by the noise that remains in the readings, the same as for a linear pot.
- The modules `curves` and `snap_zones` are private. Import `SnapZone` from the crate root, as in `pot_head::SnapZone`.
- `PotHead::set_virtual_value()` is now `PotHead::set_output()`. The value is the pot's output at once, which `output()` returns exactly, clamped to the range.
- Grab mode is now called grabbing and needs no setting: after `release()` or `set_output()`, a pot holds its output until the knob grabs the parameter. The knob grabs the parameter when it reaches or crosses the held output from either side, or moves off it if it was on it already. A knob never grabs without moving, so automation can sweep past a knob nobody touches. Grab mode used to grab any knob at or above that value, so the output jumped when the knob started above it. A new pot follows the knob until one of those calls, so where one knob controls several parameters, call `set_output` at startup on each idle pot with its parameter's initial value.
- `PotHead::physical_position()` returns `TOut`, in the same output space as `process()` and `set_output`, instead of a normalized `f32`.

### Removed
- Dead zones, `SnapZoneType::Dead`, and with them `SnapZoneType`. Every zone snaps to its target; for a center detent, use a snap zone there.
- Noise filtering: `NoiseFilter`, `EmaFilter`, `MovingAvgFilter` and the `moving-average` feature. Filter each ADC channel before `process()`, with one filter per knob; [FEATURES.md](docs/FEATURES.md#noisy-readings) has a recipe.
- The Schmitt trigger, `HysteresisMode::SchmittTrigger`. To use a pot as a switch, compare `output()` with two levels; [FEATURES.md](docs/FEATURES.md#reading-the-output) shows how.
- `PotHead::attach()` and `PotHead::detach()`, replaced by `PotHead::release()`. The incoming pot needs no call.
- `GrabMode` and the `grab_mode` module, replaced by `release()` and `set_output()`, after which a pot waits for a grab as with `GrabMode::PassThrough`. For `GrabMode::None`, call neither.
- The `grab-mode` feature. Grabbing is always available; drop `grab-mode` from `features` in your `Cargo.toml`.
- The `std-math` feature and the `libm`, `num-traits` and `heapless` dependencies. The crate has no dependencies.
- Readings and outputs of any other primitive number type, such as `f32` or `u32` readings. Cast a `u32` ADC reading with `as i32`.
- `PotHead::current_output()`. `output()` returns the same value in output units.
- `PotHead::config()`. The fields of `Config` are now private, which leaves nothing to read through it.
- `ConfigError`, `Config::validate` and `Config::validate_snap_zones`. A broken configuration does not compile. Snap zones may overlap, and the first match wins.
- `ResponseCurve` and `HysteresisMode` from the public API, replaced by the builder methods.
- The pipeline internals from the public API: `State`, `HysteresisState`, `SchmittState`, `HysteresisMode::apply`, `SnapZone::apply`, `SnapZone::contains`, `SnapZone::overlaps` and `ResponseCurve::apply`. `PotHead::process` runs them.
- `PartialEq` on `SnapZone`.

### Fixed
- A knob that crosses the value between one reading and the next grabs the parameter also when `set_output()` was called between them. `set_virtual_value()` forgot which side of the value the knob was on, so with automation that called it before every reading, the knob could pass the value without grabbing it. This makes `release()` mandatory on the outgoing pot when a knob switches between parameters, also when `set_output()` is called on that pot later.
- A pot's first reading passes the slack. A knob that started within the change threshold of the bottom of its range used to be taken to be at the bottom.
- The slack lets the output reach both ends of its range. A slow turn used to stop up to the change threshold short, such as at 126 of a 0–127 range, unless a snap zone covered the end. Leaving an end takes the whole slack, so a slack as wide as the noise also holds a knob that rests just short of an end.
- A knob that starts on the held output grabs the parameter when it moves. With `GrabMode::PassThrough`, a new pot whose knob sat at the bottom of its range, or in a snap zone targeting 0.0, held the output at `output_min` forever.
- An `f32` output at the top of its range is exactly `max`. Rounding used to leave some ranges just short of it or just past it, such as -3.8000002 for -10.0 to -3.8.

## [0.2.1] - 2026-03-13

### Fixed
- `detach()` now preserves the snapped output value as the virtual value instead of the raw pre-snap physical position.

## [0.2.0] - 2026-03-10

### Added
- `PotHead::attach(current_input: TIn)` — attaches the physical pot to this parameter; seeds the EMA filter to the current physical position to prevent false grabs (requires `grab-mode` feature)
- `PotHead::detach()` — detaches the physical pot from this parameter; if the pot was grabbed, snaps virtual value to current physical position so re-attaching requires passing through it again; if not yet grabbed, leaves virtual value unchanged to preserve the stored parameter value (requires `grab-mode` feature)

### Fixed
- PassThrough mode could falsely trigger a grab when a `PotHead` instance was reactivated after being idle: the stale EMA filter would ramp toward the true physical position over several `process()` calls, which the crossing detector misread as physical pot movement

### Changed
- `PotHead::update()` renamed to `PotHead::process()` — better reflects its role as a signal processing pipeline
- `PotHead::set_virtual_value(value: f32)` now takes `TOut` instead of normalized `f32` — value is in the same output space as `process()` returns
- `EmaFilter::reset` now takes a seed value `reset(value: f32)` and initializes the filter to that value, rather than cold-resetting to uninitialized state

## [0.1.0] - 2025-12-28

### Added
- Core `PotHead<TIn, TOut>` implementation with dual type parameters
- Response curves: Linear and Logarithmic (requires `std-math` feature)
- Noise filters: Exponential Moving Average and Moving Average (requires `moving-average` feature)
- Hysteresis modes: Schmitt Trigger and Change Threshold
- Snap zones and dead zones for flexible control configuration
- Grab modes: Pickup and PassThrough (requires `grab-mode` feature)
- Static ROM configuration pattern, validated by `PotHead::new`
- Feature flags: `std-math` (default), `moving-average`, `grab-mode` (default)
- Comprehensive test suite with unit and integration tests
- Interactive terminal example demonstrating all features
- Complete documentation in `docs/FEATURES.md`
- Performance benchmarks for RP2040 and RP2350
- Binary size analysis and reports
- CI workflows for testing, documentation, and binary analysis
- MIT and Apache-2.0 dual licensing

[0.3.0]: https://github.com/HybridChild/pot-head/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/HybridChild/pot-head/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/HybridChild/pot-head/releases/tag/v0.2.0
[0.1.0]: https://github.com/HybridChild/pot-head/releases/tag/v0.1.0
