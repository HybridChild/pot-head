# Features

**pot-head** turns the readings of a potentiometer into the value of the parameter it controls. This guide introduces its features one at a time, each building on the ones before it. For a demo application, see the [interactive example](../examples/interactive/README.md).

A `Config` holds the settings. It is the pair of an `Input`, which describes the knob, and an `Output`, which describes the parameter, and it is usually a `static` in flash. A `PotHead` processes the readings of one pot: it refers to a `Config` and holds the pot's state. Each time you pass a reading to `process()`, it returns the new output if the output changed.

On its way to the output a reading passes through these stages, in this order. The first three are optional settings in the `Config`, and grabbing is not configured but started by a call on the pot:

| Stage | Method | What it does |
|-------|--------|--------------|
| [Slack](#slack) | `Input::slack()` | Holds the output still until the knob moves far enough |
| [Response curve](#response-curve) | `Output::audio_taper()` or `Output::exponential()` | Shapes how the output follows the knob, as an [audio taper](#audio-taper) or an [exponential curve](#exponential-curve) |
| [Snap zones](#snap-zones) | `Output::snap_zones()` | Outputs an exact value anywhere near it |
| [Grabbing](#grabbing) | `release()` or `set_output()` on the pot | Holds the output until the knob reaches it |

## Table of Contents

**Basics**

- [Building a Configuration](#building-a-configuration)
- [Input and Output Types](#input-and-output-types)
- [Reading the Output](#reading-the-output)

**Shaping the output**

- [Slack](#slack)
- [Response Curve](#response-curve)
  - [Audio Taper](#audio-taper)
  - [Exponential Curve](#exponential-curve)
- [Snap Zones](#snap-zones)
- [Validation](#validation)

**Holding a parameter's value**

- [Grabbing](#grabbing)
- [Switching Active Parameters](#switching-active-parameters)
- [Presets and Automation](#presets-and-automation)
- [UI Support](#ui-support)
- [Noise While Waiting for a Grab](#noise-while-waiting-for-a-grab)

**In practice**

- [Noisy Readings](#noisy-readings)
- [Sharing a Configuration](#sharing-a-configuration)
- [Storing Pots](#storing-pots)
- [Precision](#precision)
- [Floating-Point Cost](#floating-point-cost)

## Building a Configuration

The simplest configuration maps the range of the readings to the range of the output, in proportion:

```rust
use pot_head::{Config, Input, Output, PotHead};

static VOLUME: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(0.0, 1.0));

let mut pot = PotHead::new(&VOLUME);
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

To configure a stage, chain its method on the `Input` or the `Output`, as in `Input::new(0, 4095).slack(0.01)`. The constructors and these methods are all `const fn`s, so the compiler builds the `static`.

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

- The `Input` range is the lowest and highest reading you pass to `process()`, such as 0 and 4095 for a 12-bit ADC. The compiler cannot check that they match, and a reading outside the range is clamped to it.
- Set the range to what the readings actually reach. With an ADC that never reads below 8, `Input::new(0, 4095)` may never give the `min` of the `Output`, while `Input::new(8, 4095)` does.
- If the HAL returns a `u32` reading, cast it with `as i32`.
- A range can span at most 65535, so scale a wider reading, such as a sum of samples, down to 16 bits first.
- An `Input` with `min` above `max` reverses the pot, as in `Input::new(4095, 0)` for one whose readings fall as the knob turns up. An `Output` range always rises.
- An integer output is rounded to the nearest step.
- An `f32` output does floating-point arithmetic, which is slow without an FPU; see [Floating-Point Cost](#floating-point-cost).

## Reading the Output

`process()` returns `Some(output)` when the output changed and `None` when it did not, so the application acts only on a change.

- A new pot's first reading always returns `Some`, even when the output is the bottom of the range.
- Only a change in the output itself counts. A MIDI pot with `Output::u8(0, 127)` returns `Some` once per MIDI value, even though many ADC readings map to each one.
- `output()` returns the current output whether or not it changed, for code that needs the value on every call. Before the first `process()` it is the `min` of the `Output` range.

To use a pot as a switch, add hysteresis: compare `output()` with two levels, one to turn on and a lower one to turn off. If they are further apart than the noise in the readings, the switch does not chatter:

```rust
pot.process(adc_value);
on = if on { pot.output() > 0.4 } else { pot.output() >= 0.6 };
```

## Slack

Hold the output still against noise in the readings and small movements of the knob:

```rust
Input::new(0, 4095).slack(0.1)
```

The slack is how far the knob can turn back before the output follows, as a fraction of the `Input` range, like the play between two gears. While the knob turns one way, the output follows half the slack behind it. It is off by default, and a slack of 0.0 passes every change through.

- While the slack holds the output, `process()` returns `None`.
- The slack does not limit the resolution: with a slack of 0.02, a slow turn passes through all 128 values of a MIDI pot.
- A resting knob holds the output still if the slack is at least as wide as the noise, peak to peak. Just after a turn, noise can still nudge the output further in the direction of the turn, by up to the width of the noise.
- A turning `f32` pot reports on nearly every reading: about 4,050 times on a slow sweep of a 12-bit range with a slack of 0.02. An application that sends a message per report should limit how often it sends, or use an integer output as coarse as the message.
- The slack is hysteresis too: if it is at least as wide as the noise, a [switch](#reading-the-output) needs only one level.

A pot's first reading always passes, so the pot starts from where the knob is.

The two ends of the range always pass too, so a turn to an end gives the exact `min` or `max`. The output takes the last half of the slack in one step. Turning back from an end takes the whole slack before the output moves, again with a step of half the slack. Noise can put the output at an end from a knob that rests just short of it, and the slack then holds it there.

## Response Curve

By default the output is proportional to the knob's travel. An `Output` can have one of two curves instead, depending on the parameter:

| Output | Curve |
|--------|-------|
| dB, pan, MIDI value | None (default) |
| Gain from 0.0 to 1.0 | [`audio_taper()`](#audio-taper) |
| Frequency, time or rate, from above 0 | [`exponential()`](#exponential-curve) |

The curve applies after the slack. If both methods are called, the last one overrides.

### Audio Taper

With a linear pot used as a volume control, most of the audible change would sit at the bottom of its travel. The audio taper simulates a logarithmic pot and spreads the perceived volume change more evenly:

```rust
Output::f32(0.0, 1.0).audio_taper()
```

Half travel gives a gain of 0.1875, which is −14.5 dB.

Never apply it to a range in dB. Decibels are already logarithmic, so the curve would apply twice: on a −60 to 0 dB range, half travel would give −49 dB. Leave it off there, as in `Output::f32(-60.0, 0.0)`.

The curve is `(x + 5x³) / 6`, computed in integer arithmetic. The result is within 3/32768 of the exact curve across the whole range, and exact at both ends.

- With a slack of 0.02 the output trails by less at the bottom than at the top: by about 0.17% of the output range at the bottom and 2.6% at the top.
- On an `Input` that reverses the pot, the curve keeps its shape.

### Exponential Curve

For a parameter that is judged by ratio, such as a frequency, a time or a rate. Every equal part of the knob's travel multiplies the output by the same factor:

```rust
Output::f32(20.0, 20_000.0).exponential()
```

Half travel gives 632 Hz, and each octave takes a tenth of the travel.

- The range has to start above 0, because no factor leads from 0 to another value.
- The curve is `min · (max / min)^x`, computed in integer arithmetic. The result is within 0.02% of the exact value, which is a third of a cent, and exact at both ends.
- The steps have the same ratio over the whole range, so the bottom is resolved as finely as the top: from 20 Hz to 20 kHz, the smallest step is about 0.02% of the value.
- An integer output is rounded after the curve, so a range that starts low has coarse steps there: `Output::u16(20, 20_000)` goes from 20 to 21, which is 5%.
- With a slack the output trails by the same ratio everywhere: with a slack of 0.02 from 20 Hz to 20 kHz, by about 7% of the value.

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
- Targets and margins are in output units, so the same zone covers less of the knob's travel on a wider `Output` range: 0 dB ± 1 dB is about 3.0% of the travel from -60 to 6 dB and 2.3% from -80 to 6 dB.
- On an integer output a zone sees the rounded value.

### Zone Width and the Slack

With a slack, make each zone wide enough that a knob resting on the target always snaps. The output can rest up to half the slack of knob travel away from the knob, or at an end up to the whole slack away, and if that is outside the zone, the output stays off the target. Nothing checks this: a narrower zone compiles.

The margin a zone needs depends on the curve. The span is `max - min` of the `Output` range:

| Curve | Zone `margin`, more than |
|-------|--------------------------|
| Linear | 0.5 × the slack × the span |
| Audio taper | 1.34 × the slack × the span |
| Exponential | the target × ((max / min)^(the slack / 2) − 1) |

- Leave some room above the minimum: rounding can put the position 1/32768 of the range further away.
- With the audio taper, a target below the top of the range needs less than the table gives.
- A zone at an end of the range can be narrower if the readings reach that end of the `Input` range, because the ends always pass the slack.
- A target closer to an end than the slack, in knob travel, needs a zone that covers that end, because a knob turned back from the end leaves the output there.

## Validation

Each constructor and builder method checks its own settings and panics on a broken rule:

| Method | Panics unless |
|--------|---------------|
| `Input::new` | `min` and `max` differ, by at most 65535 |
| `Input::slack` | `slack` is between 0.0 and 1.0 |
| `Output::*` constructors | `min` is below `max` |
| `Output::f32` | also, `min`, `max` and `max - min` are finite |
| `Output::exponential` | `min` is above 0, and `max` is at most 2^32 times `min` |
| `Output::snap_zones` | every `target` is within the output range, and every `margin` is 0 or more |

A pot can never be given a bad configuration. One built at run time panics there and then, and one in a `static` fails to compile:

```text
error[E0080]: evaluation panicked: min must be below max
   --> src/main.rs:3:60
    |
  3 | static BAD: Config<f32> = Config::new(Input::new(0, 4095), Output::f32(1.0, 0.0));
    |                                                            ^^^^^^^^^^^^^^^^^^^^^ evaluation of `BAD` failed inside this call
```

## Grabbing

Keep a parameter from jumping when the knob is not where the parameter is, such as after a preset change or automation. After `set_output()` or `release()`, the pot holds its output until the knob grabs it, by reaching or crossing that value from either side, or by moving off it if the knob is on it already. Other products call this pickup or soft takeover.

```rust
static LEVEL: Config<u8> = Config::new(Input::new(0, 1000), Output::u8(0, 100));

let mut pot = PotHead::new(&LEVEL);
pot.process(200);  // Some(20): a new pot follows the knob

pot.set_output(70);  // A preset sets the parameter to 70, with the knob still at 20
pot.process(500);    // None: the knob has not reached 70, so the output stays there
pot.process(720);    // Some(72): the knob crossed 70 and grabbed the parameter
pot.process(600);    // Some(60): the output follows the knob again
```

Call `release()` when the knob stops controlling this parameter, such as when it switches to another one. The pot gets no readings while the knob is away, so the knob can be anywhere when it comes back:

```rust
pot.release();     // The parameter stays at 60 while the knob controls another one
pot.process(300);  // None: the knob is back, at 30; without release() the output would jump there
pot.process(650);  // Some(65): the knob crossed 60 and grabbed the parameter
```

A new pot follows the knob from its first reading, until `release()` or `set_output()` is called. Before that reading it has no value to hold, so `release()` has no effect on it. To start from a stored value instead, call `set_output` with it before the first `process()`.

The knob can only grab a value it reaches. If its readings stop short of an end of the `Input` range, it may never grab a value stored at that end, so set the range to [what the readings reach](#input-and-output-types).

- While the pot waits for a grab, `process()` returns `None`.
- A value passed to `set_output` is the output at once: `output()` returns it, clamped to the `Output` range, and `process()` does not report it.

## Switching Active Parameters

The intended pattern for *one physical pot controlling N parameters* is one `PotHead` per parameter. Only the active pot receives `process()` calls.

```rust
// One pot per parameter — only `active` receives process() each cycle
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

The `const` block fills the array; [Storing Pots](#storing-pots) explains why it is needed. The startup call matters for the idle pots: without it a parameter jumps to the knob the first time its pot becomes active. Leave out the active pot if its parameter should start at the knob's position.

To switch, always call `release()` on the outgoing pot, whether or not the knob had grabbed its parameter. The pot keeps its output, and the knob has to reach it again to take control. The incoming pot needs no call. Without `release()`, the outgoing pot's parameter can jump to the knob when that pot becomes active again.

```rust
fn select_band(pots: &mut [PotHead<f32>], active: &mut usize, new_band: usize) {
    pots[*active].release();
    *active = new_band;
}
```

## Presets and Automation

When a parameter's value changes from elsewhere, such as a preset load or automation, call `set_output`. The pot then waits for the knob to grab the new value, so no other call is needed, on the active pot or on an idle one that was released when the knob was switched away from it:

```rust
for (pot, &value) in pots.iter_mut().zip(preset.iter()) {
    pot.set_output(value);
}
```

Automation can call `set_output` before every `process()`. The value can sweep past a knob nobody touches without being grabbed, but turning the knob across the value grabs it. The automation then has to stop, because the next `set_output` would take the parameter back:

```rust
// In the main loop:
if automating {
    pot.set_output(next_automation_value());
}
pot.process(raw_adc);

// Once the knob has grabbed the parameter, it stays in control
automating = automating && pot.is_waiting_for_grab();
set_volume(pot.output());
```

Check `is_waiting_for_grab()` rather than whether `process()` returned `Some`: a knob that arrives exactly on the value grabs the parameter without changing the output.

Do not pass the knob's own changes back to `set_output`, as can happen when a parameter store or a DAW reports every change to all its listeners. If the knob has moved on by the time the report arrives, the output goes back to the old value, and the knob has no effect until it is turned back to it.

## UI Support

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

## Noise While Waiting for a Grab

Noise in the readings can grab a parameter without anyone turning the knob, in the cases below.

### Noise Near the Ends of the Range

When the knob rests just short of an end, a single noisy reading can reach the end. A reading at an end always moves the physical position there, whatever the slack. If the held output lies in between, the pot grabs the parameter and the output jumps to the end. In knob travel the jump is at most the distance the noise bridged plus half the slack. A wider slack does not prevent it, only less noise does; see [Noisy Readings](#noisy-readings).

### Noise Before the Position Settles

A slack at least as wide as the noise keeps a resting knob from grabbing a parameter, but not right away. Until the readings have covered the full width of the noise, the next one can still move the physical position a little. If that small move reaches the held output, or leaves it, the pot grabs the parameter without the knob being turned. This can happen:

- **Right after a turn:** when `release()` or `set_output()` is called just as the knob stops, noise can still push the position a little further in the direction of the turn. The output jumps by at most the width of the noise.
- **On the first readings of a pot that has to find the knob:** after `set_output()` on a new pot, or after a `release()` with the knob moved. The first reading can be off by the noise, and the next one corrects it. The output jumps by at most half the slack, and a slack at least twice as wide as the noise prevents it.

Both jumps are measured in knob travel. Once the position has settled, the slack holds it and the pot waits for the knob.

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

## Sharing a Configuration

**pot-head** keeps the configuration in flash and only the runtime state in RAM. Any number of pots can share one configuration:

```rust
static CHANNEL: Config<f32> = Config::new(Input::new(0, 4095).slack(0.02), Output::f32(0.0, 1.0));

let mut pots = [const { PotHead::new(&CHANNEL) }; 8];
```

Parameters controlled by the same knob can share its `Input`:

```rust
const KNOB: Input = Input::new(0, 4095).slack(0.02);

static GAIN: Config<f32> = Config::new(KNOB, Output::f32(0.0, 1.0).audio_taper());
static PAN: Config<u8> = Config::new(KNOB, Output::u8(0, 127));
```

Settings known only at run time, such as calibrated ADC limits read from flash, cannot go in a plain `static`. `PotHead::new` needs a `&'static Config`, so a local variable does not work either. Build the configuration at startup and store it in a cell that is initialized once, such as a `StaticCell` from the `static_cell` crate. It then takes up RAM instead of flash. Check calibrated limits before passing them to `Input::new`, which panics if they are equal, as they are when read from erased flash, or more than 65535 apart.

## Storing Pots

A pot is usually a local variable. To share one between an interrupt and the main loop, put it in a `static` inside a wrapper that gives `process()` its `&mut`, such as a `Mutex<RefCell<PotHead<f32>>>`. `PotHead::new` is a `const fn`, so it can initialize one.

`PotHead` is not `Copy`, because a copy would have its own state and leave the original behind. An array of pots therefore needs a `const` block, as in `[const { PotHead::new(&CHANNEL) }; 8]`, and a pot in an array is used in place, as in `pots[0].process(reading)`, or through a `&mut`.

## Precision

From the reading until it is converted to the output type, the knob's position is a `u16` fraction in which `0x8000` is 1.0, giving 32769 levels.

- Readings round to the nearest level, so a 12-bit ADC keeps every step and a 16-bit ADC loses its lowest bit.
- A snap zone's target and a value passed to `set_output` are in output units and never converted, so `output()` returns them exactly.
- A test comparing any other `f32` output with an exact value should allow 1/32768 of the output range, or 0.1% of the value with the [exponential curve](#exponential-curve).

## Floating-Point Cost

A pot with an integer output does no floating-point arithmetic at run time, so it links no soft-float routines on a target without an FPU.

An `f32` output does floating-point arithmetic:

- in the conversion to the output type
- for each snap zone checked
- when comparing with the last output
- while waiting for a grab

`process()` skips all of it while the slack holds the output, except on the first reading after a release. `set_output` does the same work if the pot has processed a reading since its last release. The [README](../README.md#performance) shows what it costs with and without an FPU.
