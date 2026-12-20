# binary-analyzer

Flash footprint analysis tool for **pot-head** across ARM Cortex-M targets.

## What It Does

Measures the binary size of a pot with every stage in use, including `set_output`, to answer:
- **"How much Flash does pot-head cost on my target?"**
- **"Should I use an MCU with an FPU?"**

Analyzes:
- Size of `.text` and `.rodata` (code and constants in Flash)
- Total Flash footprint
- Symbol breakdown (what's using space)
- Size comparison across targets

## Targets Analyzed

- **Cortex-M0+** (`thumbv6m-none-eabi`) - No FPU, soft-float
- **Cortex-M4F** (`thumbv7em-none-eabihf`) - Hardware FPU, hard-float

## Requirements

**Required:**
- Rust toolchain
- A size tool, the first found of:
  - `rust-size`: `cargo install cargo-binutils` and `rustup component add llvm-tools`
  - `llvm-size`
  - `arm-none-eabi-size`: `brew install --cask gcc-arm-embedded` on macOS, `sudo apt-get install gcc-arm-none-eabi` on Linux

**Optional:**
- `cargo-bloat`, for the symbol breakdown. The script installs it if it is missing.

## Usage

```bash
# From the binary-analyzer directory
./generate_report.sh

# View the generated report
cat ../../reports/binary_report.md
```

The script will:
1. Install required Rust targets if needed
2. Build test binary for each target
3. Extract size information
4. Analyze top symbols
5. Generate markdown report

## Output

Generates `reports/binary_report.md` with:

- **Flash Footprint Summary** - Size table for each target
- **Hardware FPU** - Flash saved by an FPU
- **Top Symbols by Size** - What's consuming space

## Test Binary

The `test-binary/` directory contains a minimal `no_std` application that:
- Uses realistic static ROM configuration
- Exercises all code paths to prevent dead code elimination
- Compiles with aggressive size optimization (`opt-level = "z"`, LTO)
- Measures actual embedded binary size (not host builds)
