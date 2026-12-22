# Design

This document holds the reasons behind **pot-head** that span several declarations. A reason that governs a single declaration is in that declaration's rustdoc, and how the API is used is in [FEATURES.md](FEATURES.md).

## Contents

- [What this is](#what-this-is)
- [Priorities](#priorities)
- [The pipeline](#the-pipeline)
- [Normalized space](#normalized-space)
- [Fixed point](#fixed-point)
- [Configuration](#configuration)
- [Grabbing](#grabbing)
- [Non-goals](#non-goals)

## What this is

The application reads its ADC and passes the reading to `process()`, which returns the value the pot should produce when that value changed. The library touches no hardware and no clock, so a host test runs exactly the code the device runs. The output depends on the order of the readings and not on their rate, so `process()` takes no timestamp.

**`process()` reports a change.** What a pot drives, such as a MIDI message or a redraw, acts when the value changes. The pot already keeps its last output, which it holds while it waits for a grab, so returning `None` for a held output saves every application a copy and a comparison of its own.

- Outputs are compared as `TOut`, because neighbouring fixed-point levels can round to the same value, and a MIDI pot should not report a change its value does not show.
- A new pot's first reading always reports, so the application learns the starting value even when it equals the initial state. After `set_output` there is nothing to learn.
- A call in which the slack holds the position stops there, because the same position gives the same output. An `f32` pot that holds still therefore costs no soft-float. The first call after a release goes on, because the pot has to record where the knob is relative to the held output.

## Priorities

When two good properties pull against each other, the higher one wins. Each entry names a price the design pays for it.

1. **The knob does what the person turning it expects.** The parameter never jumps, a knob never grabs without moving, a snap target and both ends of the range come out exactly, and a slow turn of a MIDI pot passes through all 128 values. The price is, for one, that a waiting `f32` pot does floating-point work, because grabbing works in output units.
2. **The crate has as few concepts as a knob needs.** A stage stays only if it passes the [scope rule](#non-goals), grabbing has no setting, and one build serves every pot. The price is that the compiler does not check the reading type against the `Input` range, because the reading type is not a type parameter.
3. **A broken setting fails to compile, and nothing after it can fail.** The configuration is checked where it is built, and `process()` clamps rather than reports. Each setting sits on the range whose units it has, so its unit shows where it is written.
4. **The cost of `process()` is bounded, and as low without an FPU as with one.** Every stage is a few integer instructions, and a pot whose slack holds the position returns before any `f32` work. A cost is measured on both chips in [`reports/`](../reports/), never estimated.
5. **Flash and RAM are spent on the properties above.** Every stage compiled in, an `i32` input range and the exponential curve each cost flash in every configuration, and a pot that is never released still carries its grab state.

## The pipeline

Every reading passes through the same stages in the same order, and a stage that is off passes its value through unchanged. The exponential curve takes the place of both the curve and denormalize:

```text
  i32 ──► normalize ──► slack ──► curve ──► denormalize ──► snap zones ──► grabbing ──► TOut
                  └──── u16, 0x8000 is 1.0 ────┘      └─────────── TOut ───────────┘
```

**Normalize first, denormalize after the curve.** The slack and the curve work on where the knob is, which is a fraction of its travel. Snap zones and grabbing work on the value of the parameter, which has the units of the output. Only normalize knows the units of the reading, and only denormalize and what follows it know `TOut`.

**The slack comes before the curve.** The noise in the readings is the same size in knob travel wherever the knob is, so one slack fits the whole range.

**Never apply the slack after the curve.** The audio taper multiplies noise by 2.7 at the top of the range and by 0.17 at the bottom. A slack that covers the noise at the top would make a knob at the bottom turn back by some 16 times the noise before the output moved.

**The position trails the knob.** It follows half the slack behind, like a gear with play, so the slack does not limit the resolution: with a slack of 0.02, a slow turn passes through all 128 MIDI values, and a grab on the way moves the parameter by about 0.01% of the range. The price is that the output rests half the slack behind the knob after a turn, and that a turning `f32` pot reports on nearly every reading.

**Never let the position jump to the reading when the knob leaves the band.** The output would then move in steps of half the slack: the same turn would reach 99 of the 128 MIDI values, and a grab would move the parameter by 0.5% of the range on average.

**The ends of the range always pass the slack.** The position would otherwise stop half the slack short of them: a MIDI pot with a slack of 0.02 would stick at 126. The price is that noise can carry a knob that rests just short of an end onto it, which can [grab a parameter](FEATURES.md#noise-near-the-ends-of-the-range).

**Leaving an end takes the whole slack.** A reading at an end puts the position on it, at the edge of the noise rather than inside it. Leaving at half the slack would hold only noise half as wide as the slack there: with a slack of 0.02 and noise as wide, an `f32` pot resting 0.6% short of an end would report on 30% of its readings. The price is that a knob turned back from an end leaves the output there for the whole slack rather than half of it, and that the output then moves by half the slack in one step, as it does on arriving. A snap zone within the slack of an end therefore has to cover the end.

**A pot's first reading always passes the slack.** There is no earlier position to measure from. Measuring from the bottom of the range would place a knob at 4% at 0 under a slack of 10%: a new pot would report 0, and a knob turning up from 4% would grab a stored 2% without crossing it.

**The first reading after a release passes the slack if the knob has moved.** Where the slack holds the position the knob counts as unmoved, because otherwise noise alone could let it grab the parameter again. Beyond that it has been elsewhere, and trailing it could record the wrong side of the held output: with a slack of 10%, a knob that has moved from 30% to 54% would be placed at 49%, and turning it up would grab a held 50% without crossing it.

**Snap zones come after denormalize.** A snap zone's target is the exact value the output takes, such as 0 dB, so nothing after it computes a new value: grabbing holds it or passes it.

**Never convert a snap target from a level.** On a range of -60 to 6 dB, 0 dB lies between two levels, and the nearest one gives -0.0002 dB.

**Never apply the slack after snap zones.** The output would trail the target by up to half the slack, so a snap to 0.5 could stop at 0.49.

**Never add a zone that holds the last output.** The output inside it would depend on how fast the knob turns: with such a zone at 50% ±5%, a knob that jumps from 90% to 50% would leave the output at 90%. A snap zone gives a center detent whose output depends only on where the knob is.

**Grabbing comes last.** It compares the held output with what the pot would output, snap zones included, so a knob that enters a snap zone whose target is the held output grabs it there.

**Grabbing works in output units.** The held output is a `TOut`, so `output()` returns exactly the value `set_output` was given, clamped to the range, and no conversion from `TOut` back to a level exists. The price is that a waiting `f32` pot does floating-point work whenever the slack lets the position move.

**Never add a stage after grabbing.** It would change a held value that the knob does not yet control.

## Normalized space

The slack and the curve work on a fraction of the range, 0.0 at the bottom and 1.0 at the top, so each is written once for every reading and output type. The exponential curve is the exception, because it [has to know the output range](#fixed-point).

**A pot is reversed on its `Input`.** Which way the readings run is a matter of wiring, so normalize undoes it, and 0.0 is the bottom of the knob's travel for every later stage. An `Output` always rises.

**Never reverse a pot after the curve.** The taper would be mirrored with it: a gain with an audio taper would be 0.81 at half travel instead of 0.19. The price is that an output that falls along a mirrored taper cannot be configured.

**The slack is a fraction of knob travel.** It covers the noise in the readings, which belongs to the knob and not to what the knob controls, so changing either range does not retune it.

**A snap zone is in output units.** It names a value of the parameter, as in 0 dB ± 1 dB, so the target comes out exactly as written. Widening the output range from -60..6 dB to -80..6 dB leaves the zone at 0 dB, where a fraction of the range would move to -1.8 dB. The price is that a zone belongs to one output type, that its share of the knob's travel changes with the output range, that its margin and the slack it has to cover are in different units, and that an `f32` zone costs soft-float work without an FPU.

## Fixed point

The normalized value is a `u16` in which `0x8000` is 1.0.

**Integer arithmetic costs the same with and without an FPU.** On a Cortex-M0+ every `f32` operation is a soft-float call of tens of cycles. In fixed point every stage is a few integer instructions on both, and the slack is converted when the configuration is built, so a pot with an integer output links no soft-float code at all. [FEATURES.md](FEATURES.md#input-and-output-types) lists what an `f32` output pays for.

**1.0 is a power of two.** The top of the range is exact, the product of two fractions fits a `u32`, and scaling by a fraction is a multiply and a shift rather than a division. The 32769 levels are finer than any pot reading: a 16-bit ADC loses only its lowest bit, which is below a pot's noise.

**Readings round to the nearest level.** The reciprocal of the reading range is itself rounded, which can put a reading one level off. On a full-scale range of 8, 10, 12 or 14 bits it never does.

**A reading range spans at most 16 bits.** Normalizing is then one `u32` multiply and a shift. A wider span would need 64-bit arithmetic, for precision that the 32769 levels cannot hold.

**The audio taper is a cubic.** `(x + 5x³) / 6` needs no table and no math library. It has no exact shape to match, only a bottom that is spread out and a rise without a flat spot, and the cubic has both. It stays within 0.65 dB of the exponential `(e^(3x) − 1) / (e^3 − 1)`.

**The exponential curve goes straight to the output.** It computes `min · 2^(x · octaves)` from the knob's position, where `octaves` is `log2(max / min)`, found when the configuration is built. The steps then have the same ratio over the whole range: from 20 Hz to 20 kHz each is about 0.02% of the value. The integer part of the exponent is a shift and the fraction a cubic, so it needs no table and no math library, and an `f32` output takes one floating-point multiply. The price is a second conversion to `TOut`, written once for `f32` and once for the integers, that an exponential range has to start above 0, and 4 to 8 bytes of flash in every configuration.

**Never compute the exponential as a fraction of the range.** Rounding it to one of the 32769 levels loses what the position knows about the bottom: from 20 Hz to 20 kHz one level is 0.6 Hz, which is 3% at 20 Hz, and some 18 steps of a 12-bit knob would give the same output. A finer fraction would need 64-bit arithmetic for the integer outputs.

## Configuration

**The configuration is a `&'static Config`.** It sits in flash and any number of pots share it, so a pot holds only the reference and its runtime state.

**Each setting is on the range whose units it has.** The slack is on the `Input`, and the curve and the snap zones are on the `Output`. Where a setting is written then shows its unit, the settings read in pipeline order, and parameters on the same knob can share one `Input`.

**Only building a configuration can fail.** It is checked where it is built, which in a `static` is at compile time, and then stays valid, because it is immutable and borrowed for `'static`. `PotHead::new` is therefore `const` and infallible, a pot can itself be a `static`, and `process()` has no error to return on any sample. A reading outside the input range is clamped rather than reported, since a pot reading slightly past its configured ends is normal.

**A builder, not a struct literal.** Generic `const fn`s cannot yet compare or convert a `TOut`, so an output range is checked by a constructor named after its concrete type, `Output::f32(0.0, 1.0)`, and `Output::exponential` and `Output::snap_zones` are written once per output type. Every stage starts off and one method turns each on, so a minimal configuration names only its two ranges.

**The reading type is not part of the configuration.** `Input` holds its range as `i32`, and `process()` takes any type that converts to `i32` without loss, so the output type is the only type parameter. The price is 4 bytes of flash per configuration over a range held as `u16`, and that the compiler does not check that the readings have the type the range was written for.

**Every stage is always compiled in.** One build of the crate then serves every pot, and the API, the tests and the measurements have a single variant. The price is paid for stages no pot uses. In RAM, a pot that is never released still carries its grab state, 1 of the pot's 12 bytes. In flash, the compiler drops an unused stage only where it can work out the configuration of each `process()` call. It often can for a single pot, but not for several pots at `opt-level = "s"` or `"z"`, even when they share one configuration.

## Grabbing

**A pot belongs to a parameter, not to a knob.** A knob that switches between N parameters gets N pots, each holding its parameter's value and whether the knob has grabbed it, and only the active pot is processed. Switching is `release()` on the outgoing pot, with nothing to look up.

**A new pot follows the knob.** A lone knob then works from its first reading, wherever it starts. Only `release()` and `set_output()` make a pot wait, because they are the two moments when the knob and the parameter can part, so grabbing needs no setting. A pot with neither a reading nor a `set_output` value has nothing to part from, so `release()` leaves it new rather than pin it to the bottom of the range. The price is that the library cannot tell an idle pot from an active one: the application calls `set_output` on each idle pot at startup, or its parameter jumps to the knob when the pot first becomes active.

**The knob grabs when it changes sides.** It is below the held output, on it or above it, and it grabs when a reading puts it on another side than the last one did. Being on the value is a side of its own, so a knob that starts there grabs by moving off it in either direction, also at an end of the range, where there is nothing beyond the value to cross from.

**Never let a knob grab without moving.** Automation that sweeps past a knob nobody touches would stop where the two meet. The price is that a pot still waits while the knob rests on its value, such as after switching to another parameter and back without touching the knob. Moving means moving the position, and noise can do that until the position settles in it. Right after a turn the position trails the knob, and noise can push it on in the direction of the turn by as much as the noise is wide, up to the whole slack. A reading the pot takes as it is can lie at the edge of the noise, and noise can then move the position by at most half the slack. Either can [grab a held output](FEATURES.md#noise-before-the-position-settles) within that reach. Telling that noise from a turn would take more state or a tolerance.

**Being on the held output means showing the same output.** Comparing levels would leave a MIDI pot waiting after the knob has turned to where both show 64, because some 256 levels round to 64 and the held output is only one of them. At an end of the range the pot could wait forever, since a knob whose readings stop just short of the end could neither reach the value nor cross it. An `f32` output shows every level, so there the knob has to reach the end itself, which takes a snap zone or a narrower `Input` range.

**An `f32` output is compared exactly too.** The values a knob can rest on come out exactly: a snap target, an end of the range and a value the knob itself gave. Any other value, such as a typed 0.7, usually lies between two levels, and the knob grabs it by crossing it, at most one reading later when every reading moves the position. A tolerance would save that one reading and cost every waiting `f32` pot more soft-float.

## Non-goals

**A stage belongs in pot-head only if it cannot move outside `process()` without losing something.** Outside means on the reading before the call or on the output after it. Each stage stays inside because of what it would lose there:

- **Grabbing** comes closest to failing the rule, since it is the last stage and works in output units. Outside, the pot would report every move of a knob that has not grabbed the parameter, and the application would have to keep the parameter's value and compare again to learn whether that changed. Inside, `process()` reports one combined change, that of the parameter itself.
- **Snap zones** work in output units too, but grabbing depends on them. The pot would compare the knob with the held output unsnapped, so a knob that enters a zone whose target is the held output would not grab it, and the pot would report every move inside a zone.
- **The slack** before the pot would not know the ends of the `Input` range, so unless the application repeated them, the output would stop half the slack short. After the pot it would measure change in the output, curve included, and hold the output short of a snap target.
- **The curve** after the pot would come after snap zones and grabbing, whose targets and held outputs are values of the parameter and need the curved value. Before the pot it would come before the slack, which would then have to cover the noise the curve multiplies.

What the rule leaves out belongs to the application:

- **Reading hardware.** The application reads the ADC and passes the reading in.
- **Filtering noise.** Noise belongs to the knob, while a pot belongs to a parameter: a filter inside the pot would give a knob shared by N parameters N filters, all but the active one stale. Normalizing is linear, so a filter works as well on the raw readings, and better at the two ends, where clamping the noise first would pull the average inward. [FEATURES.md](FEATURES.md#noisy-readings) has a recipe.
- **Switching on a threshold.** An application that needs a switch compares `output()` with two levels, one to turn on and a lower one to turn off. A stage that did it would reduce the pot to two values, and the curve, snap zones and grabbing mean nothing for those.
- **Parameter management.** Which parameter a knob controls, presets and their storage belong to the application. A pot holds one parameter's grab state.
