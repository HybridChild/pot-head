# sizeof-calculator

Measures the size of `Config` and `PotHead` on an embedded target, for common type combinations.

## Requirements

The ARM GNU toolchain, for `arm-none-eabi-nm` and `arm-none-eabi-objdump`:

- macOS: `brew install --cask gcc-arm-embedded`
- Linux: `sudo apt-get install gcc-arm-none-eabi`

## Usage

```bash
cd tools/sizeof-calculator

# Measure thumbv7em-none-eabihf, or the target given as an argument
./generate-report.sh
```

The report is written to `reports/sizeof_report.md`.

## How It Works

`src/main.rs` is built for the target but never run. It stores each `size_of` in a static, and the script reads the statics out of the binary.
