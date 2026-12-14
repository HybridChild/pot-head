# Filtering Example

Demonstrates noise filtering with **pot-head**.

## Features

This example shows how to use both filter types:

1. **EMA Filter** (Exponential Moving Average) - Responsive and smooth
2. **Moving Average Filter** - Predictable lag, good spike rejection
3. **No Filter** - Raw passthrough for comparison
4. **Combined Filtering + Hysteresis** - Professional noise handling

## Running

```bash
cd examples/filtering
cargo run --release
```

## What You'll Learn

- How to turn on a filter with the `Config` builder
- The difference between EMA and Moving Average filtering
- How filters combine with hysteresis for robust input handling
- Practical filtering parameters for typical ADC noise

## Key Concepts

**EMA (Exponential Moving Average):**
- Single parameter: `alpha` (0.0 to 1.0), set by `.ema(alpha)`
- Higher alpha = more responsive, less smoothing
- Lower alpha = more smoothing, less responsive

**Moving Average:**
- Single parameter: the window `W`, the third type parameter of `Config`, set by `.moving_average()`
- Averages last `W` samples; the first reading fills the window
- RAM: 2 bytes per sample of the window

**No filter:**
- Zero overhead passthrough, the default when neither filter method is called
- Use when filtering not needed
