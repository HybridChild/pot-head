# Features

Complete feature reference for **pot-head**. For a complete, interactive demo application, see the [interactive example](../examples/interactive/README.md).

---

## Building a Configuration

A `Config` is built by chaining `const fn`s in a `static`. `Config::new` takes the reading range and the output range and leaves every stage off; each method turns one stage on and checks its own settings.

```rust
use pot_head::{Config, Input, Output, PotHead, SnapZone, SnapZoneType};

static VOLUME: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(-60.0, 0.0))
    .ema(0.3)
    .logarithmic()
    .change_threshold(0.005)
    .snap_zones(&[SnapZone::new(1.0, 0.01, SnapZoneType::Snap)]);

let mut pot = PotHead::new(&VOLUME);
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

| Method | Stage |
|--------|-------|
| `ema(alpha)` | Exponential moving average |
| `moving_average()` | Moving average over `W` samples (`moving-average` feature) |
| `logarithmic()` | Logarithmic response curve |
| `change_threshold(threshold)` | Change-threshold hysteresis |
| `schmitt_trigger(rising, falling)` | Schmitt-trigger hysteresis |
| `snap_zones(zones)` | Snap and dead zones |
| `disjoint_snap_zones()` | Rejects overlapping snap zones |
| `grab_mode(mode)` | Pickup or PassThrough grab mode (`grab-mode` feature) |

A filter method and a hysteresis method each replace the earlier one of their kind, so the last call wins.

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
| `Input` | `u8`, `u16`, `u32`, `i8`, `i16`, `i32` |
| `Output` | `u8`, `u16`, `u32`, `i8`, `i16`, `i32`, `f32` |

- `Output::*(min, max)` with `min` above `max` reverses the pot.
- An integer output is rounded to the nearest step. A pot with an integer output does no floating-point arithmetic at run time, so it links no soft-float routines on a target without an FPU.
- An `f32` output costs two conversions, two multiplies and two adds on a call whose output changed, one set for the new output and one for the previous output it is compared with, and none on a call whose output is held.

## Reading the Output

`process()` returns `Some(output)` when the output changed and `None` when it did not, so the application acts only on a change:

```rust
if let Some(level) = pot.process(adc_value) {
    set_volume(level);
}
```

- The first call always returns `Some`, even when the output is the bottom of the range.
- Hysteresis, a dead zone and grab mode waiting for a grab hold the output, and a held output returns `None`.
- The output is compared as `TOut`, so an `Output::u8(0, 127)` MIDI pot reports only the MIDI value's own steps.
- A value passed to `set_virtual_value` is the output at once: `output()` returns it, and `process()` does not report it.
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

## Noise Filtering

Smooth noisy ADC readings. All filtering happens in normalized space, before the curve.

### Exponential Moving Average (EMA)

Weighted average with previous output:

```rust
.ema(0.3)
```

- `alpha`: Smoothing factor, above 0.0 and at most 1.0; it must round to at least 1/32768
- Lower values = more smoothing, less responsive
- Higher values = less smoothing, more responsive
- The average converges to a constant input exactly, so a small `alpha` leaves no dead band.

*Always available.*

### Moving Average

Simple average over the last `W` samples, where `W` is the third type parameter of `Config`:

```rust
static FINE: Config<u16, f32, 8> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    .moving_average();
```

- `W`: Number of samples to average. `moving_average` reads it from the `static`'s type, and a window of 0 does not compile.
- The first reading, and the reading passed to `attach()`, fills the whole window, so the output never averages a partly filled window.
- Each call costs the same whatever `W`: the sum is kept exactly and updated by one sample per call.

*RAM cost: 2 bytes per sample, held only by pots that use a moving average. Requires `moving-average` feature.*

### No Filter

Filtering is off unless `ema` or `moving_average` is called.

## Hysteresis

Prevent rapid output oscillation from noisy or boundary-crossing inputs.

### Change Threshold

Ignore changes smaller than threshold:

```rust
.change_threshold(0.05)
```

Output only updates when input differs from last output by more than threshold. Effective for gradual jitter and noise.

*Operates on normalized values (0.0-1.0).*

### Schmitt Trigger

Separate rising and falling thresholds prevent boundary oscillation:

```rust
.schmitt_trigger(0.6, 0.4)
```

- When input ≥ `rising`: output = `rising`
- When input ≤ `falling`: output = `falling`
- Between thresholds: output maintains previous state

*Requires `rising > falling`. Ideal for digital-like behavior and preventing chatter at switching points.*

### No Hysteresis

Hysteresis is off unless `change_threshold` or `schmitt_trigger` is called.

## Snap Zones

Define regions where input behavior changes.

### Snap Zones

Lock output to target value when within threshold:

```rust
.snap_zones(&[
    SnapZone::new(0.0, 0.05, SnapZoneType::Snap),  // Snap to 0% (±5%)
    SnapZone::new(0.5, 0.1, SnapZoneType::Snap),   // Snap to 50% (±10%)
    SnapZone::new(1.0, 0.05, SnapZoneType::Snap),  // Snap to 100% (±5%)
])
```

When normalized input falls within `target ± threshold`, output snaps to `target`. `SnapZone::new` is a `const fn`, and a `target` or `threshold` outside 0.0–1.0 does not compile.

### Dead Zones

Ignore input changes within zone:

```rust
.snap_zones(&[
    SnapZone::new(0.5, 0.05, SnapZoneType::Dead),  // Dead zone at 50% (±5%)
])
```

Output holds previous value when input is within the dead zone range. While grab mode waits, a dead zone holds the stored value, and grab mode compares the knob's own position inside it, so the knob grabs only by reaching the stored value.

### Zone Processing

Multiple zones are processed in array order—first match wins. This allows intentional overlap for layered behavior:

```rust
.snap_zones(&[
    SnapZone::new(0.0, 0.05, SnapZoneType::Dead),  // Dead zone ±5%
    SnapZone::new(0.0, 0.10, SnapZoneType::Snap),  // Snap zone ±10%
])
```

*Dead zone checked first, so within ±5% movement is ignored, but 5-10% snaps to 0.*

Call `disjoint_snap_zones()` after `snap_zones` to reject overlapping zones at compile time.

## Grab Modes

Prevent parameter jumps when physical pot position doesn't match virtual value (after preset changes or automation).

### Pickup Mode

Virtual value doesn't update until pot crosses it from below:

```rust
.grab_mode(GrabMode::Pickup)
```

```
Scenario: Virtual = 70%, Physical = 20%
User moves pot: 20% → 50% → no output change
Pot crosses 70% → grabbed!
Further movement controls parameter normally
```

*Industry standard in professional audio equipment.*

### PassThrough Mode

Virtual value doesn't update until pot crosses it from either direction:

```rust
.grab_mode(GrabMode::PassThrough)
```

```
Scenario A: Virtual = 70%, Physical = 20% (below)
User moves pot upward → catches at 70% ✓

Scenario B: Virtual = 30%, Physical = 80% (above)
User moves pot downward → catches at 30% ✓

Scenario C: Virtual = 0%, Physical = 0% (on it)
Catches on the first reading ✓
```

*More intuitive UX—faster to grab, better for bidirectional controls.*

### No Grab Mode

Grab mode is off unless `grab_mode` is called: the physical pot immediately controls output, which may cause jumps.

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

Switching involves two steps — one on the outgoing instance, one on the incoming:

- **`detach()`** — call on the outgoing instance. The pot keeps its output as the parameter's virtual value, so the user must reach it again to re-grab on the next `attach()`: the last value the knob set if it was grabbed, the value it was waiting for if not. Safe to call unconditionally in both cases.
- **`attach(raw_adc)`** — call on the incoming instance. Seeds the filter with the current physical position so no cold-start ramp occurs, which PassThrough mode would otherwise misread as physical movement and trigger a false grab.

```rust
fn select_band(pots: &mut [PotHead<u16, f32>], active: &mut usize, new_band: usize, raw_adc: u16) {
    pots[*active].detach();
    pots[new_band].attach(raw_adc);
    *active = new_band;
}
```

If the incoming parameter's value has changed since it was last active (e.g. after a preset load), call `set_virtual_value` before `attach`:

```rust
pots[new_band].set_virtual_value(preset[new_band]);
pots[new_band].attach(raw_adc);
```

For preset loads across all bands, `set_virtual_value` each instance — the filter will be reseeded naturally on the next `attach`:

```rust
for (pot, &value) in pots.iter_mut().zip(preset.iter()) {
    pot.set_virtual_value(value);
}
```

For automation on an already-active pot, use `set_virtual_value` directly — the filter is warm and does not need reseeding.

### UI Support

Query physical position during grab mode for dual-state display. Both values are in output units, like `process()` returns and `set_virtual_value` takes:

```rust
pot.process(raw_adc);

if pot.is_waiting_for_grab() {
    let physical = pot.physical_position();  // Where pot actually is
    let virtual_val = pot.output();          // Locked virtual value

    // Display both values to guide user
    display.show_bar(virtual_val, Color::Yellow);
    display.show_ghost_bar(physical, Color::Gray);
}
```

*Requires `grab-mode` feature, which adds the grab state to every pot. See [`../reports/sizeof_report.md`](../reports/sizeof_report.md) for sizes.*

## Static ROM Configuration

**pot-head** keeps the configuration in flash and only the runtime state in RAM. Any number of pots can share one configuration:

```rust
static CHANNEL: Config<u16, f32> = Config::new(Input::u16(0, 4095), Output::f32(0.0, 1.0))
    .ema(0.3)
    .change_threshold(0.01);

let mut pots = [PotHead::new(&CHANNEL); 8];
```

`PotHead::new` is a `const fn` and cannot fail, so a pot can live in a `static` too, and `PotHead` is `Copy`.

A configuration built at run time outside a `static` must still be borrowed for `'static`, for example from a cell initialized once at startup. There, a broken rule panics instead of failing to compile.

## Configuration Validation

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
| 0.0 < `alpha` ≤ 1.0, and at least 1/32768 once rounded | `ema` |
| `W` above 0 | `moving_average` |
| `threshold` in 0.0–1.0 | `change_threshold` |
| 0.0 ≤ `falling` < `rising` ≤ 1.0 | `schmitt_trigger` |
| `target` and `threshold` in 0.0–1.0 | `SnapZone::new` |
| No two zones overlap | `disjoint_snap_zones` (optional) |

## Runtime Behavior

Invalid inputs handled gracefully:

```rust
let output = pot.process(raw_adc);
```

- Out-of-range inputs: Clamped to the input range
- ADC glitches: Absorbed by clamping and filtering

*No panics in release builds — embedded-friendly error handling.*

## Feature Flags

Enable only the functionality you need:

```toml
[dependencies]
pot-head = { version = "0.3", default-features = false, features = ["moving-average"] }
```

### Available Features

| Feature | Default | Dependency | Enables |
|---------|---------|------------|---------|
| `grab-mode` | ✅ Yes | None | Pickup/PassThrough grab modes |
| `moving-average` | ❌ No | None | Moving average filter |

The crate has no dependencies.

### Default Configuration

```toml
default = ["grab-mode"]
```

### Minimal Configuration

For maximum ROM/RAM efficiency:

```toml
pot-head = { version = "0.3", default-features = false }
```

Provides: linear and logarithmic curves, EMA filter, both hysteresis modes, snap zones.

## Performance Characteristics

- **Zero allocations**: All processing uses stack or static storage
- **Predictable timing**: `process()` is deterministic, suitable for real-time
- **Minimal branching**: Linear processing pipeline optimizes for CPU cache
- **Feature compilation**: Disabled features don't exist in binary (zero overhead)

**Update cycle performance:**
- **RP2040 (M0+, no FPU)**: 9-47µs depending on features
- **RP2350 (M33F, with FPU)**: 0.86-2.28µs depending on features

See [`../reports/rp2040_benchmarks.md`](../reports/rp2040_benchmarks.md) and [`../reports/rp2350_benchmarks.md`](../reports/rp2350_benchmarks.md) for detailed performance data.
