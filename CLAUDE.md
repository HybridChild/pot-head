# CLAUDE.md

**pot-head** is a `no_std` Rust library that turns raw potentiometer ADC readings into clean output values: it normalizes, shapes, applies a change threshold, snap zones and grab modes, and returns the result. It is a pure transformation with a bounded cost per call, for embedded targets with and without an FPU.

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

DESIGN.md gives the reasons behind the pipeline order, the normalized space, fixed point and the shared configuration.

- `no_std` with no heap, no `unsafe` and no dependencies. Feature-gate only grab mode, which grows every pot's state, and give any new dependency its own feature.
- No I/O: the library reads no ADC, no clock and no hardware. The application passes a reading to `process()` and uses what it returns.
- The configuration is a `&'static Config` in flash that any number of pots can share. A `PotHead` holds only that reference and its runtime `State`.
- The pipeline order is fixed: normalize → curve → change threshold → snap zones → grab mode → denormalize. Every stage between normalize and denormalize takes and returns a `u16` fraction in which `0x8000` is 1.0; only those two touch `TIn` and `TOut`, and only denormalize to an `f32` output uses floating point.
- Configured values inside the pipeline (snap-zone targets and widths, the change threshold, the grab-mode virtual value) are in that normalized space. The change threshold and snap zones see the value after the curve.
- The configuration is built by `const fn`s that convert its `f32` settings to fixed point and panic on a broken rule, which in a `static` is a compile error. `PotHead::new` is `const` and infallible, and `process()` cannot fail: it clamps out-of-range input and never panics in release. Internal invariants use `debug_assert!`.
- `process()` allocates nothing, and its cost is bounded by the number of snap zones in the configuration.
- The crate does not smooth the signal, and `process()` takes no timestamp. A noise filter belongs to the ADC channel, before `process()`.

## Writing Code Against the API

FEATURES.md is the reference. The mistakes most easily made:

- Snap zones and the change threshold are normalized, not in output units. `SnapZone::new(1.0, 0.02, …)` is the top of the range whatever `output_max` is. Through a logarithmic curve, 0.02 at the bottom is about the first 10% of knob travel and 0.02 at the top about the last 0.3%.
- A `Config` is built with `Config::new(Input::u16(..), Output::f32(..))` and chained methods, never a struct literal; every stage is off until its method is called. Built outside a `static`, a broken setting panics at run time instead of failing to compile.
- Settings and an `f32` output resolve to 1/32768 of the range, so a test comparing an `f32` output with an exact fraction uses `tests/common`'s `assert_near`.
- `process()` returns `Some` only when the output changed, so `unwrap()` on it is a bug; `output()` reads the value on any call. A test about a value rather than its reporting uses `tests/common`'s `output_after`.
- Snap zones are checked in order and the first match wins. Overlaps are allowed unless the config calls `disjoint_snap_zones()`. A `Snap` zone outputs its target; a `Dead` zone holds the last output.
- Filter noisy readings before `process()`, with one filter per knob and not one per pot, updated on every reading. Never filter the output.
- When one physical pot switches between parameters, call `release()` on the outgoing pot; the incoming one needs no call. After a preset load, `set_virtual_value` is enough by itself, because it releases the pot too.
- `.grab_mode(..)` exists only with the `grab-mode` feature.

## Performance Guidance

Quote numbers from `reports/` rather than estimating, and measure on a non-FPU target (thumbv6m, RP2040) as well as an FPU one (RP2350). When advising users:

- Every stage is integer arithmetic. Without an FPU only an `f32` output costs soft-float: two conversions, two multiplies and two adds on a call whose output changed, and none on a held one. An integer output links no soft-float code. On RP2040 a linear pot takes 787 cycles with an `f32` output and 182 with a `u16` one; on RP2350, 146 and 136.
- The logarithmic curve is a table lookup and a linear interpolation, about 20 cycles on either chip. Every stage together adds 83 cycles to the linear pot on RP2040 and 47 on RP2350.

## Testing

- Unit tests sit in `#[cfg(test)]` modules beside the code in `src/`. `tests/` exercises the library through its public API, one file per area.
- Gate a test on the features it needs with `#[cfg(feature = "...")]`, so the suite passes both with `--no-default-features` and with `--all-features`. Run both.
- New behavior needs tests.

## Commands

`scripts/ci-local` checks formatting for the library, examples and tools; runs clippy with no and with all features, the tests with no and all features, and the docs; and builds `no_std` for thumbv6m and thumbv7em with each feature, and the examples. It skips the binary analyzer, which CI runs as its own workflow. Run it before committing.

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
- "grab" for the moment grab mode starts tracking the knob; "release" for making the knob let go of a parameter, so it has to grab it again
- "pot-head" for the project
