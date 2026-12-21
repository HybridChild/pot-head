# Features

How to use each feature of **pot-head**. For an interactive demo application, see the [interactive example](../examples/interactive/README.md).

---

## Building a Configuration

A `Config` is the pair of an `Input`, which describes the knob, and an `Output`, which describes the parameter. Both are built by `const fn`s in a `static` and start with every stage off; each method turns one stage on and checks its own settings.

```rust
use pot_head::{Config, Input, Output, PotHead, SnapZone};

static VOLUME: Config<f32> = Config::new(
    Input::new(0, 4095).slack(0.01),
    Output::f32(0.0, 1.0).audio_taper().snap_zones(&[SnapZone::new(1.0, 0.02)]),
);

let mut pot = PotHead::new(&VOLUME);
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

| Method | Stage | Unit |
|--------|-------|------|
| `Input::slack(slack)` | How far the knob turns back before the output follows | Fraction of knob travel |
| `Output::audio_taper()` | Audio taper response curve | |
| `Output::exponential()` | Exponential response curve | |
| `Output::snap_zones(zones)` | Exact values the output snaps to | Output units |

[Grabbing](#grabbing) has no method here: calling `release()` or `set_output()` on the pot starts it.

### Sharing a Configuration

**pot-head** keeps the configuration in flash and only the runtime state in RAM. Any number of pots can share one configuration:

```rust
static CHANNEL: Config<f32> = Config::new(Input::new(0, 4095).slack(0.02), Output::f32(0.0, 1.0));

let mut pots = [const { PotHead::new(&CHANNEL) }; 8];
```

`PotHead::new` is a `const fn` and cannot fail, so a pot can live in a `static` too. `PotHead` is `Clone` but not `Copy`, so an array of pots needs the `const` block, and a pot in one is used in place or through a `&mut`.

Parameters controlled by the same knob can share its `Input`:

```rust
const KNOB: Input = Input::new(0, 4095).slack(0.02);

static GAIN: Config<f32> = Config::new(KNOB, Output::f32(0.0, 1.0).audio_taper());
static PAN: Config<u8> = Config::new(KNOB, Output::u8(0, 127));
```

A configuration built at run time outside a `static` must still be borrowed for `'static`, for example from a cell initialized once at startup.

### Validation

Each constructor and builder method checks its own settings and panics on a broken rule. In a `static` that panic is a compile error, and in a configuration built at run time an ordinary one, so a pot cannot be given a bad configuration:

```text
error[E0080]: evaluation panicked: min must be below max
   --> src/main.rs:3:60
    |
  3 | static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(1.0, 0.0));
    |                                                            ^^^^^^^^^^^^^^^^^^^^^ evaluation of `BAD` failed inside this call
```

| Rule | Checked by |
|------|------------|
| `min ≠ max`, and the two at most 65535 apart | `Input::new` |
| `min < max`; for `f32`, both ends and their difference finite | `Output::*` |
| `slack` in 0.0–1.0 | `Input::slack` |
| `min` above 0, and `max` at most 2^32 times `min` | `Output::exponential` |
| `target` in the `Output` range, `margin` 0 or more | `Output::snap_zones` |

## Input and Output Types

`PotHead<TOut>` is named after the type it outputs. `Input::new` takes the reading range as `i32`, and the output range is built by the constructor named after its type:

```rust
// ADC → f32
static GAIN: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0));

// ADC → PWM duty
static PWM: Config<u16> = Config::new(Input::new(0, 4095), Output::u16(0, 1000));
```

| Side | Types |
|------|-------|
| Reading passed to `process()` | `u8`, `u16`, `i8`, `i16`, `i32` |
| `Output` | `u8`, `u16`, `u32`, `i8`, `i16`, `i32`, `f32` |

- The readings and the `Input` range have to be in the same units, which the compiler does not check. A reading outside the range is clamped to it.
- If the HAL returns a `u32` reading, cast it with `as i32`.
- A range can span at most 65535, so scale a wider reading, such as a sum of samples, down to 16 bits first.
- An `Input` with `min` above `max` reverses the pot, as in `Input::new(4095, 0)` for one whose readings fall as the knob turns up. The response curve keeps its shape. An `Output` range always rises.
- An integer output is rounded to the nearest step. A pot with an integer output does no floating-point arithmetic at run time, so it links no soft-float routines on a target without an FPU.
- An `f32` output costs floating point only on a call in which the slack lets the knob move the output, on a pot's first call and on the first one after a release: one conversion, one multiply, one add and a comparison, or only the multiply and the comparison with the exponential curve, plus a subtraction for each snap zone checked and, while the pot waits for a grab, the comparisons with the held output. `set_output` costs about the same on a pot that has processed a reading since its last release.

## Reading the Output

`process()` returns `Some(output)` when the output changed and `None` when it did not, so the application acts only on a change:

```rust
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

- A new pot's first reading always returns `Some`, even when the output is the bottom of the range.
- The slack and a pot waiting for a grab hold the output, and a held output returns `None`.
- Outputs are compared as `TOut`, so an `Output::u8(0, 127)` MIDI pot reports only the MIDI value's own steps.
- A value passed to `set_output` is the output at once: `output()` returns it, clamped to the `Output` range, and `process()` does not report it.
- `output()` returns the current output whether or not it changed, for code that needs the value on every call. Before the first `process()` it is the `min` of the `Output` range.

## Fixed-Point Pipeline

Between normalize and denormalize the value is a `u16` fraction in which `0x8000` is 1.0, giving 32769 levels. The slack is given as an `f32` fraction and converted to that form when the `static` is built, with half of it rounded to the nearest of those levels.

- Readings round to the nearest level, so a 12-bit ADC keeps every step and a 16-bit ADC loses its lowest bit.
- A snap zone's target and a value passed to `set_output` are in output units and never converted, so `output()` returns them exactly.
- A test comparing any other `f32` output with an exact value should allow 1/32768 of the output range, or 0.02% of the value with the [exponential curve](#exponential-curve).

## Audio Taper

The curve of a pot sold as logarithmic, for an output that is a linear quantity but is perceived logarithmically, such as a gain from 0.0 to 1.0:

```rust
Output::f32(0.0, 1.0).audio_taper()
```

Half travel gives a gain of 0.1875, which is −14.5 dB. Without `audio_taper()` the output is proportional to the knob's travel.

Never apply it to a range in dB. Decibels are already logarithmic, so the curve would apply twice: on a −60 to 0 dB range, half travel would give −49 dB. Leave it off there, as in `Output::f32(-60.0, 0.0)`.

The curve is `(x + 5x³) / 6`, computed in integer arithmetic. The result is within 3/32768 of the exact curve across the whole range, and exact at both ends.

## Exponential Curve

For a parameter that is judged by ratio, such as a frequency, a time or a rate. Every equal part of the knob's travel multiplies the output by the same factor:

```rust
Output::f32(20.0, 20_000.0).exponential()
```

Half travel gives 632 Hz, and each octave takes a tenth of the travel. Without `exponential()` half travel gives 10 kHz, and with `audio_taper()` 3.8 kHz.

| Output | Curve |
|--------|-------|
| Gain from 0.0 to 1.0 | `audio_taper()` |
| Frequency, time or rate, from above 0 | `exponential()` |
| dB, pan, MIDI value | None |

- The range has to start above 0, because no factor leads from 0 to another value.
- The curve is `min · (max / min)^x`, computed in integer arithmetic. The result is within 0.02% of the exact value, which is a third of a cent, and exact at both ends.
- The steps have the same ratio over the whole range, so the bottom is resolved as finely as the top: from 20 Hz to 20 kHz, one of the pipeline's levels is about 0.02% of the value.
- An integer output is rounded after the curve, so a range that starts low has coarse steps there: `Output::u16(20, 20_000)` goes from 20 to 21, which is 5%.
- An `Output` has one curve, and the last method called sets it.

## Noisy Readings

**pot-head** does not smooth the signal. Noise comes from the knob and its ADC channel, so it is dealt with there, before `process()`:

1. Use the ADC's hardware oversampling where it has it.
2. Otherwise filter each ADC channel, with one filter per knob and not one per parameter. Update it on every reading, whichever pot is active, so it always holds the knob's current position.
3. Set the [slack](#slack) above what noise remains, peak to peak. The same slack works with every response curve.
4. Never filter the output: a filter turns a snap to a target into a ramp, and adds its delay to what the slack already holds back.

An exponential moving average needs no floating point:

```rust
/// Exponential moving average of one ADC channel; each reading weighs 1/8.
struct Ema {
    sum: u32,
}

impl Ema {
    const SHIFT: u32 = 3;

    fn new(reading: u16) -> Self {
        Self { sum: (reading as u32) << Self::SHIFT }
    }

    fn update(&mut self, reading: u16) -> u16 {
        self.sum = self.sum - (self.sum >> Self::SHIFT) + reading as u32;
        (self.sum >> Self::SHIFT) as u16
    }
}

let mut filter = Ema::new(read_adc());

loop {
    if let Some(level) = pot.process(filter.update(read_adc())) {
        set_volume(level);
    }
}
```

- A larger `SHIFT` smooths more and follows the knob more slowly. The filter counts readings, so reading the ADC at a different rate changes the smoothing time.
- It settles on exactly the reading for every 12-bit value, so a filtered pot still reaches both ends of its range.
- It returns ADC counts, so it adds no resolution beyond the ADC's own.

## Slack

Hold the output still against noise in the readings and small movements of the knob:

```rust
Input::new(0, 4095).slack(0.1)
```

The slack is how far the knob can turn back before the output follows, as a fraction of the `Input` range, like the play between two gears. While the knob turns one way, the output follows half the slack behind it. It is off by default, and a slack of 0.0 passes every change through.

- The slack does not limit the resolution: with a slack of 0.02, a slow turn passes through all 128 values of a MIDI pot.
- A resting knob holds the output still if the slack is at least as wide as the noise, peak to peak. Just after a turn, noise can still nudge the output further in the direction of the turn, by up to the width of the noise.
- A turning `f32` pot reports on nearly every reading: about 4,050 times on a slow sweep of a 12-bit range with a slack of 0.02. An application that sends a message per report should limit how often it sends, or use an integer output as coarse as the message.
- The slack applies before the curve, so through the audio taper the output trails by less at the bottom than at the top: with a slack of 0.02, by about 0.17% of the output range at the bottom and 2.6% at the top. Through the exponential curve it trails by the same ratio everywhere: with a slack of 0.02 from 20 Hz to 20 kHz, by about 7% of the value.

A pot's first reading always passes, so the pot starts from where the knob is, also when `set_output` was called before it. The first reading after a `release()` passes too, if it is far enough from where the pot last placed the knob for the slack to let it move: more than half the slack, or more than the whole slack from an end.

The two ends of the range always pass too, so a turn reaches the exact `min` and `max` of the `Output` without snap zones there, and the output takes the last half of the slack in one step. The reading has to reach the end of the `Input` range: for a knob that stops short of it, the output stops half the slack further short, so narrow that range or add a snap zone. Leaving an end takes the whole slack, after which the output moves by half the slack in one step. Noise can put the output at an end from a knob that rests just short of it, and the whole slack then holds it there against noise as wide as the slack. The price is that a knob turned back from an end leaves the output there for the whole slack rather than half of it.

To use a pot as a switch, compare `output()` with two levels, one to turn on and a lower one to turn off, further apart than the noise so that it does not chatter:

```rust
pot.process(adc_value);
on = if on { pot.output() > 0.4 } else { pot.output() >= 0.6 };
```

## Snap Zones

A zone covers `target ± margin` and outputs exactly `target` anywhere inside it:

```rust
static VOLUME_DB: Config<f32> = Config::new(
    Input::new(0, 4095),
    Output::f32(-60.0, 6.0).snap_zones(&[
        SnapZone::new(0.0, 1.0),    // -1 to 1 dB outputs 0 dB
        SnapZone::new(-60.0, 2.0),  // Up to -58 dB outputs -60 dB
    ]),
);

static PAN: Config<u8> = Config::new(
    Input::new(0, 4095),
    Output::u8(0, 127).snap_zones(&[SnapZone::new(64, 2)]),  // 62 to 66 outputs 64
);
```

- Zones are checked in array order and the first match wins, so where two zones overlap the earlier one applies.
- A zone can reach past the end of the range.
- A zone acts after the curve. Through the audio taper, a zone 0.02 wide at the bottom of a 0.0–1.0 range is about the first 11% of knob travel, and one at the top about the last 0.8%.
- Changing the `Output` range leaves a zone at its value, but changes how much of the knob's travel it covers.
- On an integer output a zone sees the rounded value.

### Zone Width and the Slack

With a slack, make each zone wide enough that a knob resting on the target always snaps. The output can rest up to half the slack of knob travel away from the knob, or at an end up to the whole slack away, and if that is outside the zone, the output stays off the target. Nothing checks this: a narrower zone compiles.

For the linear curve and the audio taper, multiply by the span of the `Output` range, `max - min`, to get the margin in output units. For the exponential curve the margin grows with the target:

| Curve | Zone `margin`, more than |
|-------|--------------------------|
| Linear | 0.5 × the slack × the span |
| Audio taper | 1.34 × the slack × the span |
| Exponential | the target × ((max / min)^(the slack / 2) − 1) |

- A slack of 0.02 on a linear pot from -60 to 6 dB, a span of 66, therefore takes margins above 0.66 dB. On a pot with an audio taper from 0.0 to 1.0 it takes margins above 0.027. On an exponential pot from 20 Hz to 20 kHz it takes more than 72 Hz at 1 kHz and 7.2 Hz at 100 Hz.
- Leave some room above the minimum: rounding to the pipeline's levels can put the held position 1/32768 of the range further away.
- The audio taper's factor is half the curve's slope at the top of the range, so it is enough for any target. Lower targets need less: about 0.9 halfway up the output range and 0.3 a tenth of the way up.
- A zone at either end of the range can be narrower if the readings reach that end of the `Input` range, because the ends always pass the slack. For a knob that stops short of the end, add twice the shortfall to the slack first: one that stops 0.005 short with a slack of 0.02 needs 0.015 × the span on a linear pot and 0.041 × the span on one with an audio taper.
- A target within the slack of an end, in knob travel, needs a zone that covers that end, because a knob turned back from the end leaves the output there. With a slack of 0.02 on a pot with an audio taper from 0.0 to 1.0, that is any target above 0.947, and on an exponential one from 20 Hz to 20 kHz any below 23 Hz or above 17.4 kHz.

## Grabbing

Keep a parameter from jumping when the knob is not where the parameter is, such as after a preset change or automation. After `set_output()` or `release()`, the pot holds its output until the knob grabs it, by reaching or crossing that value from either side, or by moving off it if the knob is on it already. Other products call this pickup or soft takeover.

```rust
pot.set_output(0.7);  // Hold 70% until the knob reaches it
```

```
Scenario A: Held = 70%, Physical = 20% (below)
User moves pot upward → grabs at 70% ✓

Scenario B: Held = 30%, Physical = 80% (above)
User moves pot downward → grabs at 30% ✓

Scenario C: Held = 0%, Physical = 0% (on it)
User moves pot upward → grabs as it leaves 0% ✓
```

A new pot follows the knob from its first reading, until `release()` or `set_output()` is called. Before that reading it has no value to hold, so `release()` has no effect on it. To start from a stored value instead, call `set_output` with it before the first `process()`.

The knob is on the held output when both give the same output. With an integer output, any reading that shows the value is on it. With an `f32` output the two have to be equal, as they are for a snap zone's target, either end of the range and a value the knob itself gave. Any other value, such as 0.7, usually lies between two of the pipeline's levels, and the knob grabs it by crossing it. A knob whose readings stop short of an end, such as an ADC that never reads below 8, cannot grab an `f32` value stored at that end. With a slack, the output stops half the slack further short, so the knob cannot come down to a value in that gap and grab it either, whatever the output type. Add a snap zone there, or narrow the `Input` range to what the ADC reaches, such as `Input::new(8, 4095)`.

### Noise Near the Ends of the Range

Noise can grab a parameter when the knob rests just short of an end. A reading at an end always moves the pot there, whatever the slack, so one noisy reading can carry the knob across a held output close to that end, and the output jumps to the end. In knob travel the jump is at most the distance the noise bridged plus half the slack. Only less noise prevents it, not a wider slack; see [Noisy Readings](#noisy-readings).

### Noise Before the Position Settles

A slack at least as wide as the noise holds a resting knob, but only once the readings have pushed the physical position to where none of them moves it any more. Until then noise can move it, and a move that reaches the held output, crosses it or leaves it grabs it. That happens in two cases:

- **Right after a turn**, the physical position trails the knob by half the slack, and noise can nudge it further in the direction of the turn, as it nudges the output of a pot that is not waiting. A `release()` or `set_output` at that moment can be grabbed by noise. With a slack of 0.1 on `Input::new(0, 1000)` and `Output::f32(0.0, 1.0)`, a turn up to 500 leaves the output at 0.45, and after `release()` the readings 500 and 540 grab it at 0.49 without the knob moving. The jump is in the direction of the turn and at most as wide as the noise, so up to the whole slack.
- **After a reading the pot takes as it is**, the first one after `set_output` on a new pot or after a `release()` with the knob moved, as [Slack](#slack) describes. That reading can lie at the edge of the noise, and the next one can move the physical position towards the middle by the width of the noise less half the slack. With the same configuration, `set_output(0.49)` on a new pot and a resting knob that reads 450 and 550 in turn, the second reading grabs at 0.50. The jump is at most half the slack, and a slack at least twice as wide as the noise prevents it.

Once noise has moved the physical position as far as it reaches, the slack holds it, and a pot released or set after that waits for the knob.

### Switching Active Parameters

The intended pattern for *one physical pot controlling N parameters* is one `PotHead` instance per parameter. Only the currently active instance receives `process()` calls.

```rust
// One instance per parameter — only `active` receives process() each cycle
let mut pots = [const { PotHead::new(&BAND) }; NUM_BANDS];
let mut eq_gains = [0.0f32; NUM_BANDS];
let mut active: usize = 0;

// At startup: every band holds its gain until the knob grabs it
for (pot, &gain) in pots.iter_mut().zip(eq_gains.iter()) {
    pot.set_output(gain);
}

// In the main loop:
let raw_adc: u16 = read_adc();
if let Some(gain) = pots[active].process(raw_adc) {
    eq_gains[active] = gain;
    apply_eq_gain(active, gain);
}
```

The startup call matters for the idle instances: without it a parameter jumps to the knob the first time its pot becomes active. Leave out the active instance if its parameter should start at the knob's position.

To switch, always call `release()` on the outgoing instance. The pot holds its output, and the knob has to reach it again before it controls the parameter: the last value the knob set if it was grabbed, the value it was waiting for if not. It is safe to call in both cases, and the incoming instance needs no call. Without `release()`, the outgoing pot goes by where the knob was when it was switched away from, and its parameter can jump to the knob when the pot becomes active again.

```rust
fn select_band(pots: &mut [PotHead<f32>], active: &mut usize, new_band: usize) {
    pots[*active].release();
    *active = new_band;
}
```

If the knob's readings are filtered, the one filter belongs to the knob and keeps running across the switch; see [Noisy Readings](#noisy-readings).

When a parameter's value changes from elsewhere, such as a preset load or automation, call `set_output`. The pot then waits for the knob to grab the new value, so no other call is needed, on the active pot or on an idle one that was released when the knob was switched away from it:

```rust
for (pot, &value) in pots.iter_mut().zip(preset.iter()) {
    pot.set_output(value);
}
```

`set_output` keeps track of whether the knob is below the value, on it or above it, so automation can call it before every `process()`, and the knob still grabs the parameter when it crosses the value. A value that sweeps past a knob nobody touches is not grabbed. Stop the automation when `is_waiting_for_grab()` returns `false` after a `process()`, because the next `set_output` takes the parameter from the knob again. `process()` returning `Some` is not enough to go by: a knob that arrives exactly on the value grabs the parameter without changing the output.

An application that writes the pot's own output back with `set_output` has to do it before the next `process()`. The knob is then on the value and grabs it again as it turns on. An echo that arrives later holds an old value, and the knob has to come back to it.

### UI Support

Query the physical position while the pot waits for a grab, for a dual-state display. `is_waiting_for_grab()` stays `true` while the knob rests on the held output, until it moves. Both values are in output units, like `process()` returns and `set_output` takes:

```rust
pot.process(raw_adc);

if pot.is_waiting_for_grab() {
    let physical = pot.physical_position();  // Where pot actually is
    let held = pot.output();                 // Held output

    // Display both values to guide user
    display.show_bar(held, Color::Yellow);
    display.show_ghost_bar(physical, Color::Gray);
}
```

## Runtime Behavior

- `process()` never fails and never panics in a release build. A reading outside the input range is clamped to it.
- A glitch inside the input range is processed like any other reading; see [Noisy Readings](#noisy-readings).
- `process()` allocates nothing, and its cost is bounded by the number of snap zones in the configuration.

Measured cycles per call are in the [README](../README.md#performance), with the full data in [`reports/`](../reports/).
