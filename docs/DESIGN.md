# Design

**pot-head** turns raw potentiometer readings into clean output values from embedded Rust. It is a `no_std` crate with no heap and no `unsafe`.

This document holds the reasons that span several declarations. A reason that governs a single declaration is in that declaration's rustdoc, and how the API is used is in [FEATURES.md](FEATURES.md).

## Contents

- [What this is](#what-this-is)
- [The pipeline](#the-pipeline)
- [Normalized space](#normalized-space)
- [Fixed point](#fixed-point)
- [Configuration](#configuration)
- [Grabbing](#grabbing)
- [Non-goals](#non-goals)

## What this is

The application reads its ADC and passes the reading to `process()`, which returns the value the pot should produce when that value changed. The library reads no ADC, no clock and no hardware: a reading goes in as a number and the output comes out as a number, so a host test runs exactly the code the device runs. The output depends on the order of the readings and not on their rate, so `process()` takes no timestamp.

A `PotHead` is one pot. It holds a reference to its configuration and its runtime state, and nothing else.

**`process()` reports a change.** What a pot drives, such as a MIDI message, a parameter update or a redraw, acts when the value changes, and the slack and grabbing exist to hold the value still. The pot already keeps its last output, which is what it holds while it waits for a grab, so it returns `None` for a held output rather than make every application keep and compare a copy of its own; `output()` reads the value whenever it is needed.

- Outputs are compared as `TOut`, because neighbouring fixed-point levels can round to the same value, and a MIDI pot should not report a change its value does not show.
- A new pot's first reading always reports, so the application learns the starting value even when it equals the initial state. After `set_output` there is nothing to learn, so a pot that starts from a stored value reports only a change from it.
- A call in which the slack holds the knob's position stops there, because the same position gives the same output. An `f32` pot that holds still therefore costs no soft-float. The exceptions are a pot's first reading, which has no position to compare with, and the first call after a release, in which the pot records where the knob is relative to the held output.

## The pipeline

Every reading passes through the same stages in the same order:

```text
  i32 ──► normalize ──► slack ──► curve ──► denormalize ──► snap zones ──► grabbing ──► TOut
                  └──── u16, 0x8000 is 1.0 ────┘      └─────────── TOut ───────────┘
```

A stage that is not configured passes its value through unchanged. The order is fixed, and each position has a reason.

**Normalize first, denormalize after the curve.** Normalizing clamps the reading to the `Input` range and maps it to 0.0–1.0. The slack and the curve work on where the knob is, which is a fraction of its travel. Snap zones and grabbing work on the value of the parameter, which has the units of the output. Only normalize knows the units of the reading, and only denormalize and what follows it know `TOut`.

**The slack comes before the curve.** It holds the output still against the noise in the readings, and that noise is the same size in knob travel wherever the knob is, so one slack fits the whole range.

**Never apply the slack after the curve.** The logarithmic curve multiplies noise by 3.2 at the top of the range and by 0.16 at the bottom. A slack there would have to cover the noise at the top, and at the bottom the knob would then have to turn back by some 20 times the noise before the output moved.

**The position trails the knob.** It follows half the slack behind, like a gear with play, and turning back takes up the whole slack before it moves again. The slack therefore does not limit the resolution: with a slack of 0.02, a slow turn passes through all 128 MIDI values, and a knob that grabs a parameter on the way moves it by about 0.01% of the range. The price is that the output rests half the slack behind the knob after a turn, and that a turning `f32` pot reports on nearly every reading, with the soft-float calls that go with it.

**Never let the position jump to the reading when the knob leaves the band.** The output would then move in steps of half the slack: with a slack of 0.02, a slow turn would reach 99 of the 128 MIDI values, and a grab would move the parameter by 0.5% of the range on average.

**The ends of the range always pass the slack.** The position trails half the slack behind the knob, so without the exception it would always stop that far short of them: a MIDI pot with a slack of 0.02 would stick at 126. The exception does not let noise through, because leaving the end still takes a change above half the slack.

**A pot's first reading always passes the slack.** There is no earlier position to measure from, and measuring from the bottom of the range would place a knob at 4% at 0 under a slack of 10%. A new pot would then report 0, and a pot given a stored value of 2% would take the knob to be below it, so that turning the knob up from 4% would grab the parameter without crossing its value.

**The first reading after a release passes the slack if the knob has moved.** Within half the slack of the position the knob counts as unmoved, because otherwise noise alone could let it grab the parameter again. Further away it has been elsewhere, and trailing it could record the wrong side of the held output: with a slack of 10%, a knob that has moved from 30% to 54% would be placed at 49%, below a held 50%, and turning it up would grab the parameter without crossing its value.

**Snap zones come after denormalize.** A snap zone's target is the exact value the output takes, such as 0 dB, so nothing after it computes a new value: grabbing holds it or passes it.

**Never convert a snap target from a level.** On a range of -60 to 6 dB, 0 dB lies between two levels, and the nearest one gives -0.0002 dB.

**Never apply the slack after snap zones.** The output would trail the target by up to half the slack, so a snap to 0.5 could stop at 0.49.

**Never add a zone that holds the last output.** The output inside it would be whatever the last reading before the zone gave, so it would depend on how fast the knob turns: with such a zone at 50% ±5%, a knob that jumps from 90% to 50% would leave the output at 90%. A snap zone gives a center detent whose output depends only on where the knob is.

**Grabbing comes last.** It compares the knob with the held output, so it compares what the pot would output, snap zones included: a knob that enters a snap zone whose target is the held output grabs it there.

**Grabbing works in output units.** The held output is the parameter's own value, which the application sets and reads back, so it is kept as a `TOut`: `output()` then returns exactly the value `set_output` was given, clamped to the range, and no conversion from `TOut` back to a level exists. The price is that a waiting `f32` pot does floating-point work whenever the slack lets the position move.

**Never add a stage after grabbing.** While the pot waits for a grab it holds its output, and a later stage would change a value the knob does not yet control.

## Normalized space

The slack and the curve, the two stages between normalize and denormalize, work on a fraction of the range: 0.0 at the bottom, 1.0 at the top.

**Neither stage works in reading or output units.** Each is therefore written once, for the fixed-point fraction described next.

**A pot is reversed on its `Input`.** Which way the readings run is a matter of wiring, so normalize undoes it, and 0.0 is the bottom of the knob's travel for every later stage. An `Output` always rises.

**Never reverse a pot after the curve.** The taper would be mirrored with it: a logarithmic gain would be 0.82 at half travel instead of 0.18. The price is that an output that falls along a mirrored taper cannot be configured. On a linear pot the two ways of reversing are the same.

**The slack is a fraction of knob travel.** It covers the noise in the readings, which belongs to the knob and not to what the knob controls. A slack of 0.02 is 2% of the travel for a 12-bit ADC feeding a dB value and for a 10-bit ADC feeding a MIDI value, and changing either range does not retune it.

**A snap zone is in output units.** It names a value of the parameter, as in 0 dB ± 1 dB, so the target is written as the value it stands for and comes out exactly. Widening the output range from -60..6 dB to -80..6 dB leaves the zone at 0 dB, where a fraction of the range would move to -1.8 dB.

The cost is that a zone belongs to one output type, that its share of the knob's travel changes with the output range, and that a zone's margin and the slack it has to cover are in different units. Without an FPU, an `f32` zone also costs soft-float work.

## Fixed point

The normalized value is a `u16` in which `0x8000` is 1.0.

**Integer arithmetic costs the same with and without an FPU.** On a Cortex-M0+ every `f32` operation is a soft-float call of tens of cycles. In fixed point every stage is a few integer instructions on both, and a pot with an integer output links no soft-float code at all. [FEATURES.md](FEATURES.md#input-and-output-types) lists what an `f32` output pays for.

**1.0 is a power of two.** The top of the range is exact, the product of two fractions fits a `u32`, and scaling by a fraction is a multiply and a shift rather than a division. The 32769 levels are finer than any pot reading: a 16-bit ADC loses only its lowest bit, which is below a pot's noise.

**The slack is converted once, when the configuration is built.** The application writes an `f32` fraction, and the `const fn` that takes it turns it into fixed point, so a pot with an integer output never sees an `f32` setting.

**Readings round to the nearest level.** A knob at 70% of its travel then gives an output within half a level of 70%. The reciprocal of the reading range is itself rounded, which can put a reading one level off. On a full-scale range of 8, 10, 12 or 14 bits it never does.

**A reading range spans at most 16 bits.** Normalizing is then one `u32` multiply and a shift. A wider span would need 64-bit arithmetic, for precision that the 32769 levels cannot hold.

**The logarithmic curve is a table.** A 129-entry table of the curve, computed by a `const fn` and interpolated linearly, replaces a run-time `expf`. It costs 258 bytes of flash, is within 3/32768 of the exact curve, and needs no math library.

## Configuration

**The configuration is a `&'static Config`.** It sits in flash and any number of pots share it, so a pot holds only the reference and its runtime state.

**Each setting is on the range whose units it has.** The slack is on the `Input`, as a fraction of knob travel, and the curve and the snap zones are on the `Output`, the zones in output units. Where a setting is written then shows its unit, the settings read in pipeline order, and parameters on the same knob can share one `Input`.

**A broken configuration does not compile.** It is checked where it is built, as [FEATURES.md](FEATURES.md#validation) shows, and not when a pot borrows it. `PotHead::new` is therefore `const` and infallible, and a pot can itself be a `static`.

**`process()` cannot fail.** The configuration is immutable and borrowed for `'static`, so once it is built it stays valid, and `process()` has no error to return on any sample. A reading outside the input range is clamped rather than reported, since a pot reading slightly past its configured ends is normal.

**A builder, not a struct literal.** Generic `const fn`s cannot yet compare or convert a `TOut`, so an output range is checked by a constructor named after its concrete type, `Output::f32(0.0, 1.0)`, and `Config::new` only stores the two ranges. `Output::snap_zones` is written once per output type for the same reason. Every stage starts off and one method turns each on, so a minimal configuration names only its two ranges.

**The reading type is not part of the configuration.** `Input` holds its range as `i32`, and `process()` takes any type that converts to `i32` without loss, so the output type is the only type parameter. The price is 4 bytes of flash per configuration over a range held as `u16`, and that the compiler does not check that the readings have the type the range was written for.

**Every stage is always compiled in.** The configuration, and for grabbing the calls on the pot, decide which stages run, so one build of the crate serves every pot, and the API, the tests and the measurements have a single variant. The price is paid for stages no pot uses. In RAM, a pot that is never released still carries its grab state, 1 of the pot's 12 bytes. In flash, a build can link the code of unused stages: the compiler drops it only where it can work out the configuration of each `process()` call. It often can for a single pot, but not for several pots at `opt-level = "s"` or `"z"`, even when they share one configuration. The 258-byte curve table is the exception: a logarithmic configuration refers to it and nothing else does, so the linker drops it from a build without one. That reference is 4 bytes of every configuration.

## Grabbing

**A pot belongs to a parameter, not to a knob.** A knob that switches between N parameters gets N pots, each holding its parameter's value and whether the knob has grabbed it, and only the active pot is processed. Switching is `release()` on the outgoing pot, with nothing to look up. Which parameter is active belongs to the application.

**A new pot follows the knob.** A lone knob then works from its first reading, wherever it starts. Only `release()` and `set_output()` make a pot wait, because they are the two moments when the knob and the parameter can part, so grabbing needs no setting. On a pot with neither a reading nor a `set_output` value there is nothing to part from, so `release()` leaves it new rather than pin it to the bottom of the range. The price is that the library cannot tell an idle pot from an active one: the application calls `set_output` on each idle pot at startup, or its parameter jumps to the knob when the pot first becomes active.

**The knob grabs when it changes sides.** It is below the held output, on it or above it, and it grabs when a reading puts it on another side than the last one did. Being on the value is a side of its own, so a knob that starts there grabs by moving off it in either direction, also at an end of the range, where there is nothing beyond the value to cross from.

**Never let a knob grab without moving.** Automation that sweeps past a knob nobody touches would stop where the two meet. The price is that a pot still waits while the knob rests on its value, such as after switching to another parameter and back without touching the knob.

**Being on the held output means showing the same output.** Comparing levels would leave a MIDI pot waiting after the knob has turned to where both show 64, because some 256 levels round to 64 and the held output is only one of them. At an end of the range the pot could wait forever, since a knob whose readings stop just short of the end could neither reach the value nor cross it. An `f32` output shows every level, so there the knob has to reach the end itself, which takes a snap zone or a narrower `Input` range.

**An `f32` output is compared exactly too.** The values a knob can rest on come out exactly: a snap target, an end of the range and a value the knob itself gave. Any other value, such as a typed 0.7, usually lies between two levels, and the knob grabs it by crossing it, one reading further at most when every reading moves the position. A tolerance would save that one reading and cost every waiting `f32` pot more soft-float.

## Non-goals

**A stage belongs in pot-head only if it cannot move outside `process()` without losing something.** Outside means on the reading before the call or on the output after it, and [the pipeline](#the-pipeline) gives each stage's reason for its position.

Grabbing comes closest to failing the rule. It is the last stage and works in output units, so an application could run it on the pot's output. What it would lose is the single report of a change: the pot would report every move of a knob that has not grabbed the parameter, and the application would have to keep the parameter's value and compare again to learn whether that changed. Inside, `process()` reports one combined change, that of the parameter itself. So it stays inside.

Snap zones work in output units too, but grabbing depends on them. An application that snapped the pot's output would leave the pot comparing the knob with the held output unsnapped, so a knob that enters a zone whose target is the held output would not grab it. The pot would also report every move inside a zone. So they stay inside.

The slack comes next, since an application could easily write such a stage. Before the pot it would measure the same knob travel, but it would not know the ends of the `Input` range, so unless the application repeated that range and the exception for its ends, the output would stop half the slack short of them. After the pot it would measure change in the output, curve included, and hold the output short of a snap target. So it stays inside.

The curve depends only on where the knob is, so an application could apply it on either side of the call. On the output it would come after snap zones and grabbing, which need the curved value: a zone's target and the held output are values of the parameter, and the pot would compare them with a position the curve had yet to turn into one. On the reading it would come before the slack, which would then have to cover the noise the curve multiplies. So it stays inside.

What the rule leaves out belongs to the application:

- **Reading hardware.** The application reads the ADC and passes the reading in.
- **Filtering noise.** Noise belongs to the knob, while a pot belongs to a parameter: a filter inside the pot would give a knob shared by N parameters N filters, all but the active one stale. Normalizing is linear, so a filter works as well on the raw readings, and better at the two ends, where clamping the noise first would pull the average inward. [FEATURES.md](FEATURES.md#noisy-readings) has a recipe.
- **Switching on a threshold.** An application that needs a switch compares `output()` with two levels, one to turn on and a lower one to turn off. A stage that did it would reduce the pot to two values, and the curve, snap zones and grabbing mean nothing for those.
- **Parameter management.** Which parameter a knob controls, presets and their storage belong to the application. A pot holds one parameter's grab state.
