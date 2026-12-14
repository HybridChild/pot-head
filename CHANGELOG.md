# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed
- The moving-average window is now the third type parameter of `Config`, and `NoiseFilter::MovingAverage` has no `window_size`: write `Config<u16, f32, 8>` with `filter: NoiseFilter::MovingAverage`. The 32-sample limit is gone.
- `PotHead::new` returns `ConfigError::InvalidFilter` for `MovingAverage` with a window of 0, and for a window above 0 with any other filter.
- A pot holds only the moving-average buffer it uses, 4 bytes per sample, instead of a 32-sample buffer in every pot once the feature is enabled.
- The moving average keeps a running sum, so a call costs the same whatever the window, apart from one call per window that re-sums it.
- `HysteresisMode` and `SnapZone` take no type parameter; their values are normalized `f32`. Write `HysteresisMode::None` for no hysteresis and `&[SnapZone]` for the zones.
- The modules `curves`, `filters`, `hysteresis`, `snap_zones` and `grab_mode` are private. Import their types from the crate root, as in `pot_head::SnapZone`.
- `PotHead::current_output()` and `PotHead::physical_position()` return `TOut`, in the same output space as `process()` and `set_virtual_value`, instead of a normalized `f32`.

### Removed
- The `heapless` dependency.
- The pipeline internals from the public API: `State`, `HysteresisState`, `SchmittState`, `FilterState`, `EmaFilter`, `MovingAvgFilter`, `HysteresisMode::apply`, `SnapZone::apply`, `SnapZone::contains` and `ResponseCurve::apply`. `PotHead::process` runs them.
- `HysteresisMode::none()`, replaced by the `HysteresisMode::None` variant.
- `HysteresisMode::validate` and `NoiseFilter::validate`. `Config::validate` and `PotHead::new` run both and report a `ConfigError`.

### Fixed
- `GrabMode::PassThrough` grabs a pot that rests on the virtual value or starts from it. A new pot whose knob sat at the bottom of its range, or in a snap zone targeting 0.0, held the output at `output_min` forever.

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

[0.2.1]: https://github.com/HybridChild/pot-head/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/HybridChild/pot-head/releases/tag/v0.2.0
[0.1.0]: https://github.com/HybridChild/pot-head/releases/tag/v0.1.0
