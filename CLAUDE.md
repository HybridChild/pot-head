# CLAUDE.md

**pot-head** is a `no_std` Rust library that turns raw potentiometer ADC readings into clean output values: it normalizes, filters, shapes, applies hysteresis, snap zones and grab modes, and returns the result. It is a pure transformation with a bounded cost per call, for embedded targets with and without an FPU.

## Where Things Are Explained

Each fact has one home. Correct it there rather than restating it elsewhere, this file included.

| Source | Holds | Read it before |
|--------|-------|----------------|
| [README.md](README.md) | Getting started, headline numbers | |
| [docs/FEATURES.md](docs/FEATURES.md) | How the API is used | writing example or user-facing code |
| [docs/DESIGN.md](docs/DESIGN.md) | Why the pipeline and the API are shaped as they are, non-goals, and traps | changing the pipeline, a stage or the configuration |
| rustdoc | The reason behind a single declaration | changing that declaration |
| `reports/` | Measured struct sizes, flash size and `process()` cycles | making a performance claim |
| [CHANGELOG.md](CHANGELOG.md) | User-visible changes per release, in Keep a Changelog format | finishing a user-visible change |

## Invariants of `src/`

DESIGN.md gives the reasons behind the pipeline order, the normalized space, the sample-counted filters and the shared configuration.

- `no_std` with no heap and no `unsafe`. `num-traits` (for `AsPrimitive`) is the only unconditional dependency; `libm` sits behind `std-math`. Feature-gate only dependency-driven code, grab mode and the moving average, which grow every pot's state, and give any new dependency its own feature.
- No I/O: the library reads no ADC, no clock and no hardware. The application passes a reading to `process()` and uses what it returns.
- The configuration is a `&'static Config` in flash that any number of pots can share. A `PotHead` holds only that reference and its runtime `State`.
- The pipeline order is fixed: normalize → filter → curve → hysteresis → snap zones → grab mode → denormalize. Every stage between normalize and denormalize takes and returns an `f32` in 0.0–1.0; only those two touch `TIn` and `TOut`.
- Configured values inside the pipeline (snap-zone targets and widths, hysteresis thresholds, the grab-mode virtual value) are in that normalized space. Snap zones and hysteresis see the value after the curve.
- `PotHead::new` validates the configuration and returns `Err(ConfigError)`. After that, `process()` cannot fail: it clamps out-of-range input and never panics in release. Internal invariants use `debug_assert!`.
- `process()` allocates nothing, and its cost is bounded by the configuration: the number of snap zones and the moving-average window.
- Filters count samples, not time: `process()` takes no timestamp.

## Writing Code Against the API

FEATURES.md is the reference. The mistakes most easily made:

- Snap zones and hysteresis thresholds are normalized, not in output units. `SnapZone::new(1.0, 0.02, …)` is the top of the range whatever `output_max` is. Through a logarithmic curve, 0.02 at the bottom is about the first 10% of knob travel and 0.02 at the top about the last 0.3%.
- `PotHead::new` returns a `Result`; nothing validates a `Config` at compile time.
- Snap zones are checked in order and the first match wins. Overlaps are allowed unless the application calls `validate_snap_zones()`. A `Snap` zone outputs its target; a `Dead` zone holds the last output.
- `HysteresisMode::SchmittTrigger` outputs only `rising` or `falling`, turning the pot into a two-level switch. For a continuous value with less jitter, use `ChangeThreshold`.
- EMA `alpha` and the moving-average window act per call, so calling `process()` at a different rate changes the smoothing time.
- `set_virtual_value` takes `TOut`, but `current_output()` and `physical_position()` return normalized `f32`.
- When one physical pot switches between parameters, call `detach()` on the outgoing pot and `attach(current_input)` on the incoming one. `set_virtual_value` alone leaves the EMA state stale, and its ramp toward the new position can fake a `PassThrough` grab.
- The `grab_mode` field exists only with the `grab-mode` feature, and `ResponseCurve::Logarithmic` only with `std-math`. A `Config` literal naming either does not compile without that feature.
- The moving-average window is `Config`'s third type parameter, `W`, so a moving-average config is `Config<u16, f32, 8>` with `filter: NoiseFilter::MovingAverage`. `W` must be 0 for any other filter, or `new` returns `InvalidFilter`.

## Performance Guidance

Quote numbers from `reports/` rather than estimating, and measure on a non-FPU target (thumbv6m, RP2040) as well as an FPU one (RP2350). When advising users:

- Without an FPU every stage is soft-float. A linear map with no filter costs about 1100 cycles on RP2040 against 128 on RP2350.
- The logarithmic curve is the most expensive stage: about 2900 cycles on RP2040 (140 on RP2350). EMA adds about 470 (22 on RP2350).
- The moving average costs the same per call whatever its window, except one call in `W`, which sums the whole window.

## Testing

- Unit tests sit in `#[cfg(test)]` modules beside the code in `src/`. `tests/` exercises the library through its public API, one file per area.
- Gate a test on the features it needs with `#[cfg(feature = "...")]`, so the suite passes both with `--no-default-features` and with `--all-features`. Run both.
- New behavior needs tests.

## Commands

`scripts/ci-local` checks formatting for the library, examples and tools; runs clippy with no and with all features, the tests with no, default and all features, and the docs; and builds `no_std` for thumbv6m and thumbv7em with each feature, and the examples. It skips the binary analyzer, which CI runs as its own workflow. Run it before committing.

```bash
cargo test --all-features
cargo test --no-default-features
cargo clippy --lib --all-features -- -D warnings
cargo fmt
```

The examples under `examples/` and the tools under `tools/` are separate crates. `tools/benchmark` measures `process()` cycles on RP2040 and RP2350, `tools/binary-analyzer` measures flash size and `tools/sizeof-calculator` measures struct sizes; each has a README.

## Documentation Standards

- Every public item needs a doc comment, and a feature-gated item names its feature.
- Concise and technical: brief doc comments, tables and lists over prose, and the performance implications for embedded users.
- Document what exists, not what might.
- A user-facing change updates FEATURES.md, and a new feature is demonstrated in `examples/interactive`.
- Write each markdown paragraph as one line and let editors soft-wrap it. Hard wrapping makes every one-word edit reflow the rest of the paragraph.

## Terminology

- "pot" for one potentiometer and the `PotHead` processing it
- "normalized" for the 0.0–1.0 value inside the pipeline
- "physical position" for where the knob is, before snap zones and grab mode; "virtual value" for the parameter value grab mode holds
- "grab" for the moment grab mode starts tracking the knob; "attach" and "detach" for switching which parameter a pot controls
- "pot-head" for the project
