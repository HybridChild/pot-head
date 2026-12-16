#!/usr/bin/env bash
set -euo pipefail

# Simple script to generate sizeof report for ARM Cortex-M target

TARGET=${1:-thumbv7em-none-eabihf}
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPORT_FILE="${SCRIPT_DIR}/../../reports/sizeof_report.md"

echo "Building for $TARGET..."
cd "$SCRIPT_DIR"

# Ensure target is installed
rustup target add "$TARGET" >/dev/null 2>&1 || true

# Build the embedded binary
cargo build --release --target "$TARGET" --bin sizeof-embedded

BINARY="target/${TARGET}/release/sizeof-embedded"

# Print the value of the 32-bit little-endian `usize` static named $1. It is
# looked up by symbol because the linker does not promise to keep the statics
# in declaration order.
read_size() {
    local symbol=$1 addr hex
    addr=$(arm-none-eabi-nm "$BINARY" | awk -v s="$symbol" '$3 == s { print $1 }')
    if [[ -z $addr ]]; then
        echo "error: no symbol $symbol in $BINARY" >&2
        return 1
    fi
    hex=$(arm-none-eabi-objdump -s \
        --start-address="0x$addr" \
        --stop-address="$(printf '0x%x' $((0x$addr + 4)))" \
        "$BINARY" | awk '/^ [0-9a-f]+ [0-9a-f]{8}/ { print $2; exit }')
    if [[ ${#hex} -ne 8 ]]; then
        echo "error: cannot read the value of $symbol in $BINARY" >&2
        return 1
    fi
    printf "%d" "0x${hex:6:2}${hex:4:2}${hex:2:2}${hex:0:2}"
}

SIZE_CONFIG_U16_F32=$(read_size SIZE_CONFIG_U16_F32)
SIZE_CONFIG_U16_U16=$(read_size SIZE_CONFIG_U16_U16)
SIZE_CONFIG_U8_F32=$(read_size SIZE_CONFIG_U8_F32)
SIZE_POTHEAD_U16_F32=$(read_size SIZE_POTHEAD_U16_F32)
SIZE_POTHEAD_U16_U16=$(read_size SIZE_POTHEAD_U16_U16)
SIZE_POTHEAD_U8_F32=$(read_size SIZE_POTHEAD_U8_F32)

# The second build replaces the binary, so it comes after the reads above
cargo build --release --target "$TARGET" --bin sizeof-embedded --no-default-features
SIZE_POTHEAD_NO_GRAB=$(read_size SIZE_POTHEAD_U16_F32)

CONFIG_MIN=$(printf '%s\n' "$SIZE_CONFIG_U16_F32" "$SIZE_CONFIG_U16_U16" "$SIZE_CONFIG_U8_F32" | sort -n | head -1)
CONFIG_MAX=$(printf '%s\n' "$SIZE_CONFIG_U16_F32" "$SIZE_CONFIG_U16_U16" "$SIZE_CONFIG_U8_F32" | sort -n | tail -1)

# Map target to description
case "$TARGET" in
    thumbv6m-none-eabi)
        TARGET_DESC="ARM Cortex-M0/M0+"
        ;;
    thumbv7m-none-eabi)
        TARGET_DESC="ARM Cortex-M3"
        ;;
    thumbv7em-none-eabi)
        TARGET_DESC="ARM Cortex-M4/M7 (no FPU)"
        ;;
    thumbv7em-none-eabihf)
        TARGET_DESC="ARM Cortex-M4F/M7 (with FPU)"
        ;;
    *)
        TARGET_DESC="$TARGET"
        ;;
esac

# Generate report
cat > "$REPORT_FILE" << EOF
# pot-head sizeof Report

> **Note:** These are reference results for a specific target architecture. Struct sizes
> are deterministic and depend only on the target architecture and compiler version,
> not on hardware. Results should be identical across machines with the same toolchain.

**Generated:** $(date -u '+%Y-%m-%d %H:%M:%S UTC')

**Toolchain:** $(rustc --version)

**Target:** $TARGET_DESC (\`$TARGET\`)

## Component Sizes

| Type | Size (bytes) |
|------|--------------|
| Config<u16, f32> | $SIZE_CONFIG_U16_F32 |
| Config<u16, u16> | $SIZE_CONFIG_U16_U16 |
| Config<u8, f32> | $SIZE_CONFIG_U8_F32 |
| PotHead<u16, f32> | $SIZE_POTHEAD_U16_F32 |
| PotHead<u16, u16> | $SIZE_POTHEAD_U16_U16 |
| PotHead<u8, f32> | $SIZE_POTHEAD_U8_F32 |
| PotHead<u16, f32> without \`grab-mode\` | $SIZE_POTHEAD_NO_GRAB |

## Common Configurations

Real-world embedded usage scenarios:

| Use Case | Type Combo | Est. Total RAM |
|----------|------------|----------------|
| Simple volume knob | u16→f32 | ~$SIZE_POTHEAD_U16_F32 bytes |
| Integer scaler | u16→u16 | ~$SIZE_POTHEAD_U16_U16 bytes |
| Compact config | u8→f32 | ~$SIZE_POTHEAD_U8_F32 bytes |

## Summary

- **Config storage** (flash): $CONFIG_MIN-$CONFIG_MAX bytes (depends on type parameters)
- **Runtime state** (RAM): ~$SIZE_POTHEAD_U16_F32 bytes per \`PotHead\`, a reference to its config plus its state

These measurements are for **$TARGET_DESC** and represent actual embedded target sizes.

---

*Run \`tools/sizeof-calculator/generate-report.sh\` to regenerate this report.*
*Optionally specify a target: \`generate-report.sh thumbv6m-none-eabi\`*
EOF

echo "Report generated at: $REPORT_FILE"
echo ""
cat "$REPORT_FILE"
