# Design

**pot-head** turns raw potentiometer readings into clean output values from embedded Rust. It is a `no_std` crate with no heap and no `unsafe`.

This document holds the reasons that span several declarations. A reason that governs a single declaration is in that declaration's rustdoc, and how the API is used is in [FEATURES.md](FEATURES.md).

## Contents

- [What this is](#what-this-is)
- [The pipeline](#the-pipeline)
- [Normalized space](#normalized-space)
- [Fixed point](#fixed-point)
- [Time](#time)
- [Configuration](#configuration)
- [Grab mode](#grab-mode)
- [Non-goals](#non-goals)

## What this is

The application reads its ADC and passes the reading to `process()`, which returns the value the pot should produce when that value changed. The library reads no ADC, no clock and no hardware: a reading goes in as a number and the output comes out as a number, so a host test runs exactly the code the device runs.

A `PotHead` is one pot. It holds a reference to its configuration and its runtime state, and nothing else.

**`process()` reports a change.** What a pot drives, such as a MIDI message, a parameter update or a redraw, acts when the value changes, and hysteresis, dead zones and grab mode exist to hold the value still. The pot already keeps its last output for dead zones, so it returns `None` for a held output rather than make every application keep and compare a copy of its own; `output()` reads the value whenever it is needed.

- The comparison is in `TOut`, because neighbouring fixed-point levels can round to the same integer output, and a MIDI pot should not report a change its value does not show.
- The first call always reports, so the application learns the starting value even when it equals the initial state.
- A held call stops before the denormalize, so an `f32` pot that holds still costs no soft-float. A changed call denormalizes the previous output as well, which costs a second conversion but stores no `TOut` in the pot.

## The pipeline

Every reading passes through the same stages in the same order:

```text
  TIn ──► normalize ──► filter ──► curve ──► hysteresis ──► snap zones ──► grab mode ──► denormalize ──► TOut
                  └───────────────────── u16, 0 to 0x8000 (0.0 to 1.0) ─────────────────────┘
```

A stage that is not configured passes its value through unchanged. The order is fixed, and each position has a reason.

**Normalize first, denormalize last.** Normalizing clamps the reading to `input_min..=input_max` and maps it to 0.0–1.0. Only these two stages know `TIn` and `TOut`.

**The filter comes before the curve.** ADC noise is roughly a fixed number of counts wherever the knob is, so before the curve it is the same size across the whole travel and one `alpha` or window suits all of it. The logarithmic curve's slope at the top is e³ ≈ 20 times its slope at the bottom, so after the curve the same noise would be twenty times larger at the top, and a filter tuned for one end would be wrong for the other.

**Hysteresis comes after the curve.** Hysteresis decides when the output may move, so its thresholds measure change in the output: a `ChangeThreshold` of 0.01 means the output never moves by less than 1% of its range, at either end of the knob. A Schmitt trigger outputs its thresholds themselves, so they must be values the output takes.

**Hysteresis comes after the filter.** The filter reduces the noise to a small residue and hysteresis holds the output still against what remains.

**Never filter after hysteresis.** The filter would turn each held step back into a ramp, and the output would move on every call again.

**Snap zones come after hysteresis.** A snap zone's target is the exact value the output takes, such as 0 dB at the top of a volume control, so the only stage after it is grab mode, which holds or passes the value but never changes it.

**Never apply hysteresis after snap zones.** A `ChangeThreshold` would hold the output short of a target closer than the threshold, so a snap to 1.0 could stop at 0.99.

**Grab mode comes last.** Grab mode compares the knob with the parameter's stored value, which is an output value, so it compares what the pot would output, snap zones included: a knob that enters a snap zone whose target is the stored value grabs it there.

**A dead zone never stands in for the knob.** A dead zone outputs the last output, and while grab mode waits that is the stored value, so comparing it would grab a value the knob never reached. Inside a dead zone, grab mode compares the knob's own value instead. A knob that reaches the stored value inside a dead zone still grabs it, and the zone then holds it.

**Never add a stage after grab mode.** While the pot waits for a grab, its output is the stored parameter value, and a later stage would change a value the knob does not yet control.

## Normalized space

Every stage between normalize and denormalize works on a fraction of the range: 0.0 at the bottom, 1.0 at the top. The settings those stages take are fractions too: snap-zone targets and widths, and hysteresis thresholds.

**A setting means the same whatever the ranges.** A snap zone 0.02 wide is 2% of the range for a 12-bit ADC feeding a dB value and for a 10-bit ADC feeding a MIDI value, and changing either range does not retune a zone or a threshold.

**No stage sees `TIn` or `TOut`.** The generic types meet the pipeline only at its two ends, so each stage is written once, for the fixed-point fraction described next. An inverted output range, with `output_min` above `output_max`, reverses the pot without any stage knowing.

The cost is that settings are fractions of the output, not output units, and through a non-linear curve a fraction of the output is not the same fraction of knob travel.

## Fixed point

The normalized value is a `u16` in which `0x8000` is 1.0.

**Integer arithmetic costs the same with and without an FPU.** On a Cortex-M0+ every `f32` operation is a soft-float call of tens of cycles. In fixed point every stage is a few integer instructions on both, and a pot with an integer output links no soft-float code at all. An `f32` output pays for the conversion at the end, and only when the output changed.

**1.0 is a power of two.** A snap target of 1.0 is exact, the product of two fractions fits a `u32`, and scaling by a fraction is a multiply and a shift rather than a division. The 32769 levels are finer than any pot reading: a 16-bit ADC loses only its lowest bit, which is below a pot's noise.

**Settings are converted once, when the configuration is built.** The application writes `f32` fractions, and the `const fn`s that build the `static` turn them into fixed point, so `process()` never sees an `f32` setting.

**Readings round to the nearest level.** A knob at 70% of its travel then normalizes to the same level as `set_virtual_value` of 70% of the output, so grab mode sees the two as equal.

**The logarithmic curve is a table.** A 129-entry table of the curve, computed by a `const fn` and interpolated linearly, replaces a run-time `expf`. It costs 258 bytes of flash, is within 3/32768 of the exact curve, and needs no math library.

## Time

**Filters count samples, not time.** The EMA's `alpha` weights each call, the moving average's window is a number of calls, and `process()` takes no timestamp.

- A pot is normally read at a fixed rate, from a timer or a fixed-period loop, and at a fixed rate a per-sample filter has a fixed time constant.
- A time-based EMA needs `alpha = 1 − e^(−Δt/τ)` on every call: an `expf` per call, where a fixed `alpha` is converted to fixed point once, at compile time.
- A time-based moving-average window would hold a varying number of samples, so its buffer could not be sized in advance.
- Every call site would need a clock reading, and every test a made-up one.

The application therefore chooses `alpha` or the window for its own sample rate, and calling `process()` at a different rate changes the smoothing time.

## Configuration

**The configuration is a `&'static Config`.** It sits in flash and any number of pots share it, so a pot holds only the reference and its runtime state.

**A broken configuration does not compile.** The configuration is built by `const fn`s in a `static`, and each one panics on a broken rule, which the compiler reports as an error. `PotHead::new` is therefore `const` and infallible, and a pot can itself be a `static`. A configuration built at run time panics instead, once, before any pot uses it.

**`process()` cannot fail.** The configuration is immutable and borrowed for `'static`, so once it is built it stays valid, and `process()` has no error to return on any sample. A reading outside the input range is clamped rather than reported, since a pot reading slightly past its configured ends is normal.

**A builder, not a struct literal.** Generic `const fn`s cannot yet compare or convert a `TIn` or `TOut`, so each range is checked by a constructor named after its concrete type, `Input::u16(0, 4095)`, and `Config::new` only stores the two. Every stage starts off and one method turns each on, so a minimal configuration names nothing a feature gates, and `moving_average` reads the window from the `static`'s type, so a window that disagrees with the filter cannot be written.

**A feature that is off costs nothing.** Grab mode's state and the `grab_mode` method exist only with the `grab-mode` feature, so a pot built without it carries none of that state.

## Grab mode

**A pot belongs to a parameter, not to a knob.** A knob that switches between N parameters gets N pots, each holding its parameter's stored value and whether the knob has grabbed it, and only the active pot is processed. Switching is `detach()` on one pot and `attach()` on the other, with nothing to look up. Which parameter is active belongs to the application.

**The filter state belongs to the pot too.** An idle pot's filter still holds the knob position from when it was last active, which is why `attach()` reseeds it: otherwise the filter's ramp from the old position to the new one would look like the knob moving, and could grab in `PassThrough` mode.

## Non-goals

- **Reading hardware.** The application reads the ADC and passes the reading in.
- **Time-based smoothing.** See [Time](#time).
- **Parameter management.** Which parameter a knob controls, presets and their storage belong to the application. A pot holds one parameter's grab state.
