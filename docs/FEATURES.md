# Features

How to use each feature of **pot-head**. For an interactive demo application, see the [interactive example](../examples/interactive/README.md).

---

## Building a Configuration

A `Config` is built by chaining `const fn`s in a `static`. `Config::new` takes the reading range and the output range and leaves every stage off; each method turns one stage on and checks its own settings.

```rust
use pot_head::{Config, Input, Output, PotHead, SnapZone};

static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(-60.0, 0.0))
    .logarithmic()
    .change_threshold(0.005)
    .snap_zones(&[SnapZone::new(1.0, 0.01)]);

let mut pot = PotHead::new(&VOLUME);
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

| Method | Stage |
|--------|-------|
| `logarithmic()` | Logarithmic response curve |
| `change_threshold(threshold)` | Minimum change that moves the output |
| `snap_zones(zones)` | Exact values the output snaps to |
| `pickup()` | Grab mode |

### Sharing a Configuration

**pot-head** keeps the configuration in flash and only the runtime state in RAM. Any number of pots can share one configuration:

```rust
static CHANNEL: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    .change_threshold(0.01);

let mut pots = [PotHead::new(&CHANNEL); 8];
```

`PotHead::new` is a `const fn` and cannot fail, so a pot can live in a `static` too, and `PotHead` is `Copy`.

A configuration built at run time outside a `static` must still be borrowed for `'static`, for example from a cell initialized once at startup. There, a broken rule panics instead of failing to compile.

### Validation

Each constructor and builder method checks its own settings and panics on a broken rule. In a `static` that panic is a compile error, so a pot cannot be given a bad configuration:

```text
error[E0080]: evaluation panicked: input_min must be below input_max
   --> src/main.rs:3:44
    |
  3 | static BAD: Config<u16, f32> = Config::new(Input::u16(4095, 0), Output::f32(0.0, 1.0));
    |                                            ^^^^^^^^^^^^^^^^^^^ evaluation of `BAD` failed inside this call
```

| Rule | Checked by |
|------|------------|
| `min < max` | `Input::*` |
| `min ≠ max`; for `f32`, both ends and their difference finite | `Output::*` |
| `threshold` in 0.0–1.0 | `change_threshold` |
| `target` and `threshold` in 0.0–1.0 | `SnapZone::new` |

## Input and Output Types

`PotHead<TIn, TOut = TIn>` reads one type and outputs another. Each range is built by the constructor named after its type:

```rust
// ADC → f32
static GAIN: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0));

// ADC → PWM duty, with the output type defaulting to the reading type
static PWM: Config<u16> = Config::new(Input::u16(0, 4095), Output::u16(0, 1000));
```

| Side | Types |
|------|-------|
| `Input` | `u8`, `u16`, `i8`, `i16` |
| `Output` | `u8`, `u16`, `u32`, `i8`, `i16`, `i32`, `f32` |

- If the HAL returns a `u32` reading, cast it with `as u16`. The cast wraps above 65535, so scale a wider reading, such as a sum of samples, down to 16 bits first.
- `Output::*(min, max)` with `min` above `max` reverses the pot.
- An integer output is rounded to the nearest step. A pot with an integer output does no floating-point arithmetic at run time, so it links no soft-float routines on a target without an FPU.
- An `f32` output costs one conversion, one multiply and one add on a call whose output changed, and none on a call whose output is held.

## Reading the Output

`process()` returns `Some(output)` when the output changed and `None` when it did not, so the application acts only on a change:

```rust
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

- The first call always returns `Some`, even when the output is the bottom of the range.
- The change threshold and grab mode waiting for a grab hold the output, and a held output returns `None`.
- An integer output is compared as `TOut`, so an `Output::u8(0, 127)` MIDI pot reports only the MIDI value's own steps. An `f32` output is compared in steps of 1/32768 of its range, so a range that is narrow but far from zero, such as 1000.0 to 1001.0, can report the same `f32` twice.
- A value passed to `set_virtual_value` is the output at once: `output()` returns it, and `process()` does not report it, except on the pot's first call.
- `output()` returns the current output whether or not it changed, for code that needs the value on every call. Before the first `process()` it is the `min` of the `Output` range.

## Fixed-Point Pipeline

Between normalize and denormalize the value is a `u16` fraction in which `0x8000` is 1.0, giving 32769 levels. Settings are given as `f32` fractions and converted to that form when the `static` is built, so `0.7` means the nearest of those levels.

- Readings round to the nearest level, so a 12-bit ADC keeps every step and a 16-bit ADC loses its lowest bit.
- A test comparing an `f32` output with an exact value should allow 1/32768 of the output range.

## Response Curves

Transform normalized input through different response characteristics.

### Linear

1:1 mapping—output directly proportional to input. This is the default.

### Logarithmic

Audio taper for perceptually linear volume control:

```rust
.logarithmic()
```

The curve is `(e^{3x} − 1)/(e^3 − 1)`, read from a 129-entry table (258 bytes of flash) built at compile time and interpolated linearly. It is within 3/32768 of the exact curve across the whole range.

## Noisy Readings

**pot-head** does not smooth the signal. Noise comes from the knob and its ADC channel, so it is dealt with there, before `process()`:

1. Use the ADC's hardware oversampling where it has it.
2. Otherwise filter each ADC channel, with one filter per knob and not one per parameter. Update it on every reading, whichever pot is active, so it always holds the knob's current position.
3. Set `change_threshold` above what noise remains, peak to peak. The logarithmic curve multiplies the noise at the top of the range by 3.2, so there the threshold has to cover 3.2 times the input noise.
4. Never filter the output: a filter turns each held step back into a ramp.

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

## Change Threshold

Hold the output still until the knob moves it by more than a set amount:

```rust
.change_threshold(0.05)
```

The threshold is a fraction of the output range and applies after the curve: the value moves only when it differs from the held one by more than the threshold. It is off by default, and a threshold of 0.0 passes every change through.

The two ends of the range always pass, so a slow turn reaches the exact `min` and `max` of the `Output` without snap zones there. The reading has to reach the end of the `Input` range, so for a knob that stops short of it, narrow that range or add a snap zone. Leaving an end takes a change above the threshold like any other, so noise at an end is held.

To use a pot as a switch, compare `output()` with two levels, one to turn on and a lower one to turn off, further apart than the noise so that it does not chatter:

```rust
pot.process(adc_value);
on = if on { pot.output() > 0.4 } else { pot.output() >= 0.6 };
```

## Snap Zones

A zone covers `target ± threshold` and outputs exactly `target` anywhere inside it. It acts on the value after the curve and the change threshold, so both are fractions of the output range, not of knob travel. A `target` or `threshold` outside 0.0–1.0 does not compile.

```rust
.snap_zones(&[
    SnapZone::new(0.0, 0.05),  // Snap to 0% (±5%)
    SnapZone::new(0.5, 0.1),   // Snap to 50% (±10%)
    SnapZone::new(1.0, 0.05),  // Snap to 100% (±5%)
])
```

Zones are checked in array order and the first match wins, so where two zones overlap the earlier one applies.

## Grab Mode

Keep a parameter from jumping when the knob is not where the parameter is, such as after a preset change or automation. The pot holds the parameter's *virtual value* until the knob grabs it, by crossing it from either side or resting on it:

```rust
.pickup()
```

```
Scenario A: Virtual = 70%, Physical = 20% (below)
User moves pot upward → catches at 70% ✓

Scenario B: Virtual = 30%, Physical = 80% (above)
User moves pot downward → catches at 30% ✓

Scenario C: Virtual = 0%, Physical = 0% (on it)
Catches on the first reading ✓
```

A new pot's virtual value is the `min` its `Output` range was built with, so a knob that starts elsewhere has to be turned there before it controls the output. Call `set_virtual_value` at startup with the parameter's initial value to hold that instead.

The knob rests on the virtual value when both give the same output. With an integer output, any reading that shows the value grabs it. With an `f32` output the two have to match to 1/32768 of the range, so a knob whose readings stop short of an end, such as an ADC that never reads below 8, cannot grab a value stored at that end. Add a snap zone there, or narrow the `Input` range to what the ADC reaches, such as `Input::u16(8, 4095)`.

Without `pickup()`, the knob controls the output at once, so the output may jump.

### Switching Active Parameters

The intended pattern for *one physical pot controlling N virtual parameters* is one `PotHead` instance per parameter. Only the currently active instance receives `process()` calls.

```rust
// One instance per parameter — only `active` receives process() each cycle
let mut pots: [PotHead<u16, f32>; NUM_BANDS] = /* ... */;
let mut eq_gains = [0.0f32; NUM_BANDS];
let mut active: usize = 0;

// In the main loop:
let raw_adc: u16 = read_adc();
if let Some(gain) = pots[active].process(raw_adc) {
    eq_gains[active] = gain;
    apply_eq_gain(active, gain);
}
```

To switch, call `release()` on the outgoing instance. The pot keeps its output as the parameter's virtual value, and the knob has to reach it again before it controls the parameter: the last value the knob set if it was grabbed, the value it was waiting for if not. It is safe to call in both cases, and the incoming instance needs no call.

```rust
fn select_band(pots: &mut [PotHead<u16, f32>], active: &mut usize, new_band: usize) {
    pots[*active].release();
    *active = new_band;
}
```

If the knob's readings are filtered, the one filter belongs to the knob and keeps running across the switch; see [Noisy Readings](#noisy-readings).

When a parameter's value changes from elsewhere, such as a preset load or automation, call `set_virtual_value`. It releases the pot too, so it is enough by itself for active and idle pots alike:

```rust
for (pot, &value) in pots.iter_mut().zip(preset.iter()) {
    pot.set_virtual_value(value);
}
```

### UI Support

Query physical position during grab mode for dual-state display. Both values are in output units, like `process()` returns and `set_virtual_value` takes:

```rust
pot.process(raw_adc);

if pot.is_waiting_for_grab() {
    let physical = pot.physical_position();  // Where pot actually is
    let virtual_val = pot.output();          // Virtual value, held

    // Display both values to guide user
    display.show_bar(virtual_val, Color::Yellow);
    display.show_ghost_bar(physical, Color::Gray);
}
```

## Runtime Behavior

- `process()` never fails and never panics in a release build. A reading outside the input range is clamped to it.
- A glitch inside the input range is processed like any other reading; see [Noisy Readings](#noisy-readings).
- `process()` allocates nothing, and its cost is bounded by the number of snap zones in the configuration.

Measured cycles per call are in the [README](../README.md#performance), with the full data in [`reports/`](../reports/).
