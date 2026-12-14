# sizeof-calculator

Measures RAM usage for different **pot-head** configurations.

## Usage

```bash
cd tools/sizeof-calculator

# Host report to stdout, with every feature
cargo run --release

# Host report for another feature set
cargo run --release --no-default-features --features grab-mode

# Embedded report for thumbv7em, written to reports/sizeof_report.md
./generate-report.sh
```

## What It Measures

- **Component sizes**: Config and PotHead for common type combinations
- **Filter impact**: RAM overhead of different filters
- **Feature flag impact**: Sizes for the feature set the tool is built with
- **Common configurations**: Real-world usage scenarios

## Output

Generates a markdown report showing:
- Actual type sizes (not estimates)
- RAM overhead per filter type
- Comparison across type combinations (u16→f32, u16→u16, etc.)
- Memory efficiency notes for embedded deployment

## Notes

- The tool's features forward to pot-head's, all enabled by default; choose another set with `--no-default-features` and `--features`
- `reports/sizeof_report.md` comes from `generate-report.sh`, which measures the embedded target rather than the host
- PotHead size is constant regardless of TIn/TOut (pot-head normalizes internally); only the moving-average window `W` changes it
- Config struct lives in Flash (ROM), only PotHead consumes RAM at runtime
