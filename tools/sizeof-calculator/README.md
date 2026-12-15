# sizeof-calculator

Measures RAM usage for different **pot-head** configurations.

## Usage

```bash
cd tools/sizeof-calculator

# Host report to stdout, with every feature
cargo run --release

# Host report without grab mode
cargo run --release --no-default-features

# Embedded report for thumbv7em, written to reports/sizeof_report.md
./generate-report.sh
```

## What It Measures

- **Component sizes**: Config and PotHead for common type combinations
- **Feature flag impact**: Sizes for the feature set the tool is built with
- **Common configurations**: Real-world usage scenarios

## Output

Generates a markdown report showing:
- Actual type sizes (not estimates)
- Comparison across type combinations (u16→f32, u16→u16, etc.)
- Memory efficiency notes for embedded deployment

## Notes

- The tool's `grab-mode` feature forwards to pot-head's and is enabled by default; leave it out with `--no-default-features`
- `reports/sizeof_report.md` comes from `generate-report.sh`, which measures the embedded target rather than the host
- PotHead size is constant regardless of TIn/TOut (pot-head normalizes internally)
- Config struct lives in Flash (ROM), only PotHead consumes RAM at runtime
