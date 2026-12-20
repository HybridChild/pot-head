# binary-analyzer

Measures the flash footprint of a pot with every stage in use, including `set_output`, on two ARM Cortex-M targets:

- **Cortex-M0+** (`thumbv6m-none-eabi`) - No FPU, soft-float
- **Cortex-M4F** (`thumbv7em-none-eabihf`) - Hardware FPU, hard-float

## Requirements

```bash
cargo install cargo-binutils
rustup component add llvm-tools
```

## Usage

```bash
./generate_report.sh
```

The script installs the two Rust targets if needed, builds the test binary for each, and writes `reports/binary_report.md` with the flash size and the largest symbols on each target.

## Test Binary

The `test-binary/` directory contains a minimal `no_std` application that:
- Uses realistic static ROM configuration
- Exercises all code paths to prevent dead code elimination
- Compiles with aggressive size optimization (`opt-level = "z"`, LTO)
- Measures actual embedded binary size (not host builds)
