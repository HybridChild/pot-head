# Design

**pot-head** turns the readings of a potentiometer into the value of the parameter it controls. It is a `no_std` crate with no heap, no dependencies and no `unsafe`.

[FEATURES.md](FEATURES.md) explains what the crate does and how to use it. This document explains why it works that way, for anyone who wants to change it or judge whether it fits. A reason that concerns a single declaration is in that declaration's rustdoc.

Part 1 starts from the problem and works out the mechanism that solves it. Part 2 gives the decisions involved in building that mechanism as a Rust crate for small microcontrollers.

## Contents

- [Part 1: The mechanism](#part-1-the-mechanism)
  - [The problem](#the-problem)
  - [The pipeline](#the-pipeline)
  - [How the slack works](#how-the-slack-works)
  - [How grabbing works](#how-grabbing-works)
  - [Non-goals](#non-goals)
- [Part 2: The decisions](#part-2-the-decisions)
  - [Priorities](#priorities)
  - [Arithmetic](#arithmetic)
  - [Response curves](#response-curves)
  - [Snap zones and held outputs](#snap-zones-and-held-outputs)
  - [Configuration](#configuration)
  - [Reporting changes](#reporting-changes)

## Part 1: The mechanism

### The problem

Reading a pot looks like one line of code: scale the ADC reading to the range of the parameter. On a real device that line falls short in four ways:

- **The output flickers.** The readings are noisy, so the value keeps changing while nobody touches the knob.
- **The knob feels uneven.** Loudness and pitch are not heard in proportion to the number that sets them, so most of the audible change is squeezed into one end of the travel.
- **Exact values are hard to hit.** Nobody can turn a knob to precisely 0 dB.
- **The parameter jumps.** A preset changes the value while the knob stays where it was, and the next touch of the knob throws the parameter back.

Each has a well-known fix of a few lines: a slack, a response curve, snap zones and grabbing. The difficulty is that the fixes interfere. A slack can stop the output just short of a snap target, a curve can magnify the noise the slack was set for, and a knob that has snapped to the parameter's value does not grab it if grabbing looks at the value before the snap. An application that combines four separate helpers has to discover this for itself.

**pot-head** is the four fixes made to work together. Most of its design is about where each one acts and what it has to know about the others.

### The pipeline

Every reading passes through the four fixes in the same order, as stages of a pipeline. Two conversions complete it: normalize turns the reading into a fraction of the knob's travel, and denormalize turns that fraction into a value in the output range.

Here is one reading of a 12-bit ADC on its way through. The pot goes from -60 to 6 dB, with a slack of 0.02 and a snap zone of 0 dB ± 1 dB, and the knob is turning up:

```text
  reading          3750

  normalize   ──►  0.916    ┐
  slack       ──►  0.906    │  the knob's position
  curve       ──►  0.906    ┘  (no curve is configured)

  denormalize ──►  -0.2 dB  ┐
  snap zones  ──►  0 dB     │  the parameter's value
  grabbing    ──►  0 dB     ┘  (the knob is in control)
```

In the first half the number says where the knob is, and in the second what the parameter is. The [exponential curve](#response-curves) crosses from one to the other in a single step, so it takes the place of both the curve and denormalize.

Which half a fix has to work in, and what it would do to the others, settles the order:

1. **The slack comes first, because noise comes from the knob.** Noise is equally wide all along the travel, so one slack fits everywhere. After an audio taper the same noise is 2.7 times wider at the top and 6 times narrower at the bottom. A slack wide enough for the top would then be 2.7 × 6 = 16 times as wide as the noise at the bottom, and a knob there would have to turn back that far before the output moved.
2. **The curve comes next, because it decides which value each position stands for.** It has to act before there is a value to snap or hold, or it would bend those values too.
3. **Snap zones come after the conversion, because 0 dB is a value and not a position.** On this range no position gives exactly 0 dB; the nearest gives -0.0002 dB. They also have to come after the slack, which would otherwise trail the target too, and a snap to 0.5 could stop at 0.49.
4. **Grabbing comes last, because it protects the parameter's final value.** It compares that value with what the pot would output, snap zones included, so a knob that enters the zone around the value grabs it there. Any stage after it would change a value the knob does not control yet.

### How the slack works

The simplest way to ignore noise is to hold the output until the knob has moved some distance, and then jump to where the knob is. The output then moves in steps of that distance, and a wide enough hold makes a fine knob coarse.

The slack works like the play between two gears instead. The position stays still until the play is taken up, and then moves along with the knob, half the slack behind it. With a slack of 0.10:

```text
                 turning up             turning back
  knob       0.40  0.45  0.50  0.60  │  0.55  0.50  0.45  0.40
  position   0.40  0.40  0.45  0.55  │  0.55  0.55  0.50  0.45
                   held              │  held  held
```

This keeps the full resolution of the knob: with a slack of 0.02, a slow turn passes through all 128 MIDI values, where jumping after half that distance reaches only about 100. In return, the output rests half the slack behind the knob.

That distance does no harm in the middle of the travel, but there are three places where trailing would give a wrong result, and there the position takes the reading as it is:

- **At the ends of the range.** Trailing would stop half the slack short, and a MIDI pot with a slack of 0.02 would never get past 126. The position therefore goes all the way when a reading reaches an end, and leaving the end takes the whole slack rather than half. With only half, noise from a knob resting near an end would keep touching the end and leaving it again.
- **On a pot's first reading.** There is no earlier position to trail from. Trailing from the bottom would make a new pot with a slack of 0.10 report 0 for a knob at 4%.
- **When the knob comes back from another parameter**, as the next section explains.

### How grabbing works

**A pot belongs to a parameter, not to a knob.** One knob can control several parameters in turn, so a `PotHead` holds the state of one parameter: its value, and whether the knob controls it. A knob shared by N parameters gets N pots, and switching between them needs nothing looked up or copied.

The knob and the parameter can part in two ways. The knob leaves for another parameter, which the application tells the pot with `release()`, or the parameter gets its value from elsewhere, through `set_output()`. Either call makes the pot hold its output and wait. At all other times the output follows the knob, so grabbing needs no setting.

While it waits, the pot remembers one thing: whether the knob was below the held output, on it or above it. The knob grabs the parameter when a reading puts it on another side:

```text
  held output 64

  the knob gives   20   50   63         stays below       waits
                   20   50   64         below to on       grabs by reaching it
                   20   50   71         below to above    grabs by crossing it
                   64   64   65         on to above       grabs by moving off it
```

No tolerance is needed, because a fast turn that skips the value still changes sides. "On" has to be a side of its own for a value at an end of the range: a knob resting there has nothing beyond the value to cross from, and could otherwise never grab it.

**A knob nobody touches must not grab.** Two rules follow from this:

- `set_output` records the knob's side anew. Otherwise automation sweeping past a resting knob would change its side, and stop where the two meet.
- The first reading after a release only finds the knob. The knob may have been anywhere since, so that reading records its side and cannot grab. What it does to the position depends on how far the knob is from the old one:
  - **Within half the slack**, or the whole slack at an end of the range, the knob counts as unmoved and the position stays. Otherwise noise alone could grab the parameter.
  - **Further away**, the position takes the reading as it is, because trailing could record the wrong side. With a slack of 0.10, a knob that has moved from 30% to 54% would be placed at 49%, and turning it up would grab a held 50% without having crossed it.

As a result, a pot still waits when the knob rests exactly on its value, such as after switching to another parameter and back. Noise can also look like a small turn, and the pot cannot tell the two apart; [FEATURES.md](FEATURES.md#noise-while-waiting-for-a-grab) describes when that matters.

### Non-goals

The interference between the fixes also decides what the crate leaves out. **A stage belongs in pot-head only if it cannot move outside `process()` without losing something**, whether to the reading before the call or to the output after it.

The four stages pass. Outside, the curve and the snap zones would end up on the wrong side of another stage, and so would the slack after the call, as [the pipeline](#the-pipeline) explains. The pot would also report every move inside a snap zone. Two cases have a reason of their own:

- **The slack**, before the call, would not know the ends of the `Input` range, and the output would stop short of them.
- **Grabbing** comes closest to failing, since it is the last stage. After the call, the pot would report every move of a knob that is not in control, and the application would have to keep the parameter's value and compare again to learn whether that changed.

These do not pass, and belong to the application:

- **Reading the ADC and keeping time.** A reading goes in as a number, so a host test runs exactly the code the device runs. The output depends on the order of the readings and not on when they arrive, so `process()` takes no timestamp.
- **Filtering noise.** A filter on the raw readings loses nothing, and works better at the two ends, where clamping the noise first would pull the average inward. Inside the pot it would be in the wrong place: noise belongs to the knob, so a knob shared by N parameters would have N filters, all but the active one stale. [FEATURES.md](FEATURES.md#noisy-readings) has a recipe.
- **Switching on a threshold.** A switch is a comparison of `output()` with two levels, for [hysteresis](FEATURES.md#reading-the-output). As a stage it would reduce the pot to two values, for which the curve, snap zones and grabbing mean nothing.
- **Managing parameters.** Which parameter a knob controls, and how presets are stored, is different in every application.

## Part 2: The decisions

### Priorities

When two good properties pull against each other, the higher one wins. Where that has a price, the entry names it.

1. **The knob does what the person turning it expects.** The parameter never jumps, a knob never grabs without moving, a snap target and both ends of the range come out exactly, and a slow turn of a MIDI pot passes through all 128 values. The price is, for one, [floating-point work](#snap-zones-and-held-outputs) in an `f32` pot that waits for a grab.
2. **The crate has as few concepts as a knob needs.** A stage stays only if it passes the [scope rule](#non-goals), grabbing has no setting, and one build serves every pot. The price is that the compiler cannot check the readings against the [`Input` range](#configuration).
3. **A broken setting fails to compile, and nothing after it can fail.** The configuration is checked where it is built, and `process()` clamps rather than reports.
4. **The cost of `process()` is bounded, and kept low without an FPU.** A pot with an integer output runs on integer instructions alone, and an `f32` pot whose slack holds the position returns before any floating-point work, except on the first reading after a release. A cost is measured on both chips in [`reports/`](../reports/), never estimated.
5. **Flash and RAM are spent on the properties above.** The price is that a pot also pays for [stages it does not use](#configuration).

### Arithmetic

**The normalized position is a `u16` in which `0x8000` is 1.0.** On a Cortex-M0+ every floating-point operation is a call into a software routine that takes tens of cycles, while in integers a stage is a few instructions on any chip. A pot with an integer output links no floating-point code at all.

- The 32769 levels are finer than any knob: even the one bit they drop from a 16-bit ADC is below the noise of a pot.
- Because 1.0 is a power of two, the top of the range is exact, the product of two fractions fits a `u32`, and scaling is a multiply and a shift rather than a division.
- A reading range spans at most 16 bits, so normalizing is one `u32` multiply and a shift. A wider span would need 64-bit arithmetic for detail the levels cannot hold.

**The slack and the audio taper do not depend on a type.** Normalize has already removed the units of the reading, and the position becomes a `TOut` only after them, so each is written once for every reading and output type.

**A pot is reversed on its `Input`.** Which way the readings run is a matter of wiring, so normalize undoes it and no later stage has to know. Reversing the output instead would mirror the curve: a gain with an audio taper would be 0.81 at half travel rather than 0.19. An `Output` therefore always rises, and an output that falls along a mirrored taper cannot be configured.

### Response curves

**The audio taper is the cubic `(x + 5x³) / 6`.** An audio taper has no exact shape to match. It has to spread out the bottom of the range and rise without a flat spot, and this cubic does both in a few multiplies, without a table or a math library. It stays within 0.65 dB of the exponential `(e^(3x) − 1) / (e^3 − 1)`.

**The exponential curve replaces both the curve and denormalize.** It computes `min · 2^(x · octaves)` straight from the position `x`, where `octaves` is `log2(max / min)`, found when the configuration is built. Every step then has the same ratio, about 0.02% from 20 Hz to 20 kHz, and an `f32` output takes one floating-point multiply. This costs a second conversion to `TOut` and 4 to 8 bytes of flash in every configuration, and the range has to start above 0.

- **Never compute the exponential as a fraction of the range**, as the audio taper is. The levels are evenly spaced, so they are too coarse at the bottom: from 20 Hz to 20 kHz one level is 0.6 Hz, which is 3% at 20 Hz, and some 18 steps of a 12-bit knob would give the same output. Finer levels would need 64-bit arithmetic for the integer outputs.

### Snap zones and held outputs

**Targets, margins and held outputs are stored in output units.** They come out exactly as the application gave them, because nothing converts them. A zone also stays where it was put: as a fraction of the range, one at 0 dB on -60 to 6 dB would land on -1.8 dB if the range were -80 to 6 dB instead.

This makes an `f32` pot do floating-point work for its zones and while it waits for a grab. It also makes a zone's width in knob travel depend on the range and the curve, while the slack is in knob travel. A zone therefore has to be [wide enough for the slack](FEATURES.md#zone-width-and-the-slack), and nothing checks that it is.

**The knob is on a held output when it gives the same output.** Some 256 positions round to MIDI 64, and the knob is on a held 64 at every one of them. Comparing positions instead would leave the pot waiting while the knob and the parameter both show 64. An `f32` output is compared exactly too: a value between two positions is grabbed by crossing it, and a tolerance would only let the knob grab it one position sooner.

**Never add a zone that holds the last output.** The output inside it would depend on how fast the knob turns: with such a zone at 50% ± 5%, a knob that jumps from 90% to 50% would leave the output at 90%. A snap zone gives a center detent whose output depends only on where the knob is.

### Configuration

**The configuration is a `&'static Config`.** It sits in flash and any number of pots share it, so a pot holds only the reference and its runtime state.

**Only building a configuration can fail.** It is checked where it is built, which in a `static` is at compile time, and it cannot change afterwards. `PotHead::new` is therefore `const` and infallible, so a pot can itself be a `static`, and `process()` has no error to return. A reading outside the input range is clamped rather than reported, because a pot that reads slightly past its configured ends is normal.

**Each setting is on the side it describes.** The slack is on the `Input`, because it is a fraction of the knob's travel and covers that knob's noise. The curve and the snap zones are on the `Output`, because they are chosen for the parameter. Parameters on the same knob can then share one `Input`.

**A builder, not a struct literal.** A minimal configuration names only its two ranges, and each stage is added by calling its method. A generic `const fn` cannot yet compare or convert a `TOut`, so an output range is checked by a constructor named after its type, as in `Output::f32(0.0, 1.0)`.

**The reading type is not part of the configuration.** `Input` holds its range as `i32`, and `process()` takes any type that converts to `i32` without loss, so the output type is the only type parameter. This costs 4 bytes of flash per configuration over a range held as `u16`, and the compiler cannot check that the readings match the range.

**A new pot follows the knob.** A lone knob then works from its first reading without any setup. The price is that the library cannot tell an idle pot from an active one, so an application with several pots per knob has to [give the idle ones their values at startup](FEATURES.md#switching-active-parameters).

**Every stage is always compiled in.** One build of the crate then serves every pot, and the API, the tests and the measurements have a single variant. Pots pay for stages they do not use:

- **In RAM**, a pot that is never released still carries its grab state, which is 1 byte.
- **In flash**, the compiler drops an unused stage only where it can work out the configuration of each `process()` call. It often can for a single pot, but not for several pots at `opt-level = "s"` or `"z"`, even when they share one configuration.

### Reporting changes

**`process()` returns the output only when it changed.** What a pot drives, such as a MIDI message or a redraw, acts when the value changes. The pot already stores its last output for `output()` to return, so it can make the comparison at no extra memory, and no application has to keep a copy of its own.

- Outputs are compared after conversion to the output type. Many positions of the knob round to the same MIDI value, and moving between them is not a change the application can see.
- A new pot's first reading always reports, because the application has not seen a value yet.
