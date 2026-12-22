# CLAUDE.md

**pot-head** is a `no_std` Rust library that turns raw potentiometer ADC readings into clean output values, with optional slack, response curve, snap zones and grabbing. It is a pure transformation with a bounded cost per call, for embedded targets with and without an FPU.

## Where Things Are Explained

Each fact has one home. Correct it there rather than restating it elsewhere, this file included.

| Source | Holds | Read it before |
|--------|-------|----------------|
| [README.md](README.md) | Getting started, headline numbers | |
| [docs/FEATURES.md](docs/FEATURES.md) | How the API is used | writing example or user-facing code |
| [docs/DESIGN.md](docs/DESIGN.md) | Why the pipeline and the API are shaped as they are, non-goals, and traps | changing the pipeline, a stage or the configuration, or assessing the crate |
| rustdoc | The reason behind a single declaration | changing that declaration |
| `reports/` | Measured flash size and `process()` cycles | making a performance claim |
| [CHANGELOG.md](CHANGELOG.md) | User-visible changes per release, in Keep a Changelog format | finishing a user-visible change |

## Invariants of `src/`

DESIGN.md gives the reasons behind the pipeline order, the normalized space, fixed point and the shared configuration.

- `no_std` with no heap, no `unsafe` and no dependencies. Every stage is always compiled in, and any new dependency gets its own feature.
- No I/O: the library reads no ADC, no clock and no hardware. The application passes a reading to `process()` and uses what it returns.
- The configuration is a `&'static Config` in flash that any number of pots can share. A `PotHead` holds only that reference and its runtime state.
- The pipeline order is fixed, as DESIGN.md draws it. The slack and the audio taper take and return a `u16` fraction in which `0x8000` is 1.0; only normalize sees the reading and only denormalize converts that fraction to a `TOut`, linearly or, for the exponential curve, exponentially. Snap zones and grabbing come after denormalize and work in output units. Only an `f32` output uses floating point, in denormalize, snap zones, grabbing and the check for a changed output.
- The slack is in that normalized space. Snap-zone targets and margins are `TOut`s, like the held output, and a target comes out exactly as configured.
- The configuration is built by `const fn`s that convert the slack to fixed point and panic on a broken rule, which in a `static` is a compile error. `PotHead::new` is `const` and infallible, and `process()` cannot fail: it clamps out-of-range input and never panics in release. Internal invariants use `debug_assert!`.
- `process()` allocates nothing, and its cost is bounded by the number of snap zones in the configuration.
- The crate does not smooth the signal, and `process()` takes no timestamp. A noise filter belongs to the ADC channel, before `process()`.

## Writing Code Against the API

FEATURES.md is the reference. The mistakes most easily made:

- `slack` is the knob travel that turning back takes up before the output follows. The output trails the knob by half of it, so with a slack of 0.1 a turn from 0.5 to 0.8 gives 0.75, and only the ends of the range, a pot's first reading and the first one after a `release()` with the knob moved come through as they are.
- `SnapZone::new(0.0, 1.0)` on a dB output is 0 dB ± 1 dB, and a target outside the output range is a broken setting. Through an audio taper on a 0.0–1.0 output, a zone 0.02 wide at the bottom is about the first 11% of knob travel and 0.02 at the top about the last 0.8%. On an exponential output the margin a zone needs grows with its target.
- A `Config` is built with `Config::new(Input::new(..), Output::f32(..))`, with `slack` chained on the `Input` and `audio_taper`, `exponential` and `snap_zones` on the `Output`, never a struct literal; every stage is off until its method is called.
- The slack and an `f32` output resolve to 1/32768 of the range, so a test comparing an `f32` output with an exact value uses `tests/common`'s `assert_near`. An exponential output is within 0.02% of its value instead. A snap target, a value from `set_output` and both ends of the range are exact.
- `process()` returns `Some` only when the output changed, so `unwrap()` on it is a bug; `output()` reads the value on any call. A test about a value rather than its reporting uses `tests/common`'s `output_after`.
- Snap zones are checked in order and the first match wins. Overlaps are allowed. A zone outputs its target.
- Filter noisy readings before `process()`, with one filter per knob and not one per pot, updated on every reading. Never filter the output.
- When one physical pot switches between parameters, always call `release()` on the outgoing pot; the incoming one needs no call. Without `release()`, a later `set_output` on the outgoing pot goes by an old knob position, and the parameter can jump to the knob. At startup, call `set_output` with the initial value on each idle pot, because a new pot follows the knob. After a preset load, `set_output` is enough by itself, on the active pot and on released idle ones.
- Automation can call `set_output` before every `process()`. It has to stop when `is_waiting_for_grab()` returns `false` after a `process()`, not when `process()` returns `Some`: a knob that arrives exactly on the value grabs it without changing the output.

## Performance Guidance

Quote numbers from `reports/` rather than estimating, and measure on a non-FPU target (thumbv6m, RP2040) as well as an FPU one (RP2350). When advising users:

- Without an FPU only an `f32` output costs soft-float; [FEATURES.md](docs/FEATURES.md#floating-point-cost) lists the operations and the calls that pay for them. The `Baseline` and `u16→u16` scenarios in [`reports/`](reports/) measure the difference on each chip.
- The audio taper is a few integer multiplies and shifts, cheap on either chip. `With Audio Taper` measures it, `With Exp Curve` the exponential curve, `Full Featured` every stage together, and `Waiting for Grab` what a pot that waits for a grab costs.

## Assessing the Crate

An assessment proposes only changes that earn their place, and [DESIGN.md's priorities](docs/DESIGN.md#priorities) decide between two that conflict. When nothing qualifies, the crate is done and the answer is to say so.

| | Changes |
|---|---|
| Worth making | A bug, or behaviour that breaks an invariant above or a priority. A stage, setting, type or public item that can go. A document that is wrong, or that states a fact a second time. Prose that can say the same in fewer words or more clearly. Behaviour without a test. A performance claim that `reports/` does not back. |
| Not worth making on their own | Rewording that is only different, neither shorter nor clearer. Renaming what already has a defensible name. Restructuring code that already meets the rules. A feature that fails the scope rule. |
| Ask first | Reversing a decision that `git log` or DESIGN.md records. A new stage or public item. A change to the priorities, the invariants or the scope rule. |

## Testing

- Unit tests sit in `#[cfg(test)]` modules beside the code in `src/`. `tests/` exercises the library through its public API, one file per area.
- New behavior needs tests.

## Commands

`scripts/ci-local` checks formatting and runs clippy for the library, examples and tools; runs the tests, and builds the docs, the library as `no_std` for thumbv6m and thumbv7em, and the examples. It skips the binary analyzer, which CI runs as its own workflow, and any embedded build or clippy run whose target is not installed. Run it before committing. `scripts/ci-local clippy` runs only that step, which is how the CI jobs call it.

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

The examples under `examples/` and the tools under `tools/` are separate crates. `tools/benchmark` measures `process()` cycles on RP2040 and RP2350, and `tools/binary-analyzer` measures flash size; each has a README.

## Documentation Standards

- Every public item needs a doc comment.
- Concise, clear and technical, to spare the reader's time: brief doc comments, tables and lists over prose, and the performance implications for embedded users.
- Document what exists, not what might or what used to.
- A guide such as FEATURES.md reads from top to bottom. Introduce a concept before relying on it, and explain how two features interact in the section of the later one. A link can point ahead, but the text has to make sense without following it.
- A user-facing change updates FEATURES.md, and a new feature is demonstrated in `examples/interactive`.
- Write each markdown paragraph as one line and let editors soft-wrap it. Hard wrapping makes every one-word edit reflow the rest of the paragraph.

## Terminology

- "pot" for one potentiometer and the `PotHead` processing it
- "normalized" for the 0.0–1.0 value inside the pipeline
- "slack" for the setting, as the full travel when the knob turns back, and for the stage; "half the slack" for the distance the position trails the knob by
- "physical position" for where the knob is, before snap zones and grabbing; "held output" for the value a pot keeps while it waits for a grab
- "grabbing" for the feature; "grab" for the moment the knob takes control of the parameter; "release" for making the knob let go of a parameter, so it has to grab it again
- "pot-head" for the project
