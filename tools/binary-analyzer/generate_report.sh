#!/usr/bin/env bash
set -euo pipefail

# binary-analyzer: Flash footprint analysis for pot-head
# Measures binary size across ARM Cortex-M targets

# Color codes for output
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TEST_BINARY_DIR="$SCRIPT_DIR/test-binary"
REPORT_FILE="$SCRIPT_DIR/../../reports/binary_report.md"

echo -e "${BLUE}pot-head Binary Analyzer${NC}"
echo "========================"
echo ""

# Check for required tools
echo "Checking for required tools..."

if ! command -v cargo &> /dev/null; then
    echo -e "${YELLOW}Error: cargo not found${NC}"
    exit 1
fi

# Detect size tool (prefer Rust native tools, fall back to ARM GNU)
SIZE_TOOL=""
if command -v rust-size &> /dev/null; then
    SIZE_TOOL="rust-size"
    echo "Using rust-size (from cargo-binutils)"
elif command -v llvm-size &> /dev/null; then
    SIZE_TOOL="llvm-size"
    echo "Using llvm-size (from llvm-tools)"
elif command -v arm-none-eabi-size &> /dev/null; then
    SIZE_TOOL="arm-none-eabi-size"
    echo "Using arm-none-eabi-size (from ARM GNU toolchain)"
else
    echo -e "${YELLOW}Error: No size tool found${NC}"
    echo "Install one of:"
    echo "  Rust native: cargo install cargo-binutils"
    echo "  ARM GNU toolchain (macOS): brew install --cask gcc-arm-embedded"
    echo "  ARM GNU toolchain (Linux): sudo apt-get install gcc-arm-none-eabi"
    exit 1
fi

# Check for cargo-bloat (optional but recommended)
if ! command -v cargo-bloat &> /dev/null; then
    echo -e "${YELLOW}Installing cargo-bloat...${NC}"
    cargo install cargo-bloat --quiet || {
        echo -e "${YELLOW}Warning: cargo-bloat installation failed. Symbol analysis will be skipped.${NC}"
        SKIP_BLOAT=1
    }
fi

# Install required targets
echo "Installing ARM targets..."
rustup target add thumbv6m-none-eabi >/dev/null 2>&1 || true
rustup target add thumbv7em-none-eabihf >/dev/null 2>&1 || true

# Create reports directory
mkdir -p "$(dirname "$REPORT_FILE")"

# Initialize report
echo -e "${GREEN}Generating report...${NC}"
TIMESTAMP=$(date -u '+%Y-%m-%d %H:%M:%S UTC')
cat > "$REPORT_FILE" << EOF
# pot-head Binary Analysis Report

> **Note:** These are reference results from a specific toolchain version. Binary sizes
> are deterministic and depend only on the compiler version and optimization settings,
> not on hardware. Results should be identical across machines with the same toolchain.

**Generated:** $TIMESTAMP

**Toolchain:** $(rustc --version)

**Targets:**
- Cortex-M0+ (\`thumbv6m-none-eabi\`) - No FPU, soft-float
- Cortex-M4F (\`thumbv7em-none-eabihf\`) - Hardware FPU, hard-float

**Optimization:** \`opt-level = "z"\` (size), LTO enabled

## Flash Footprint Summary

| Target | .text | .rodata | .data | Total Flash |
|--------|-------|---------|-------|-------------|
EOF

# Targets to test
TARGETS=(
    "thumbv6m-none-eabi:M0+"
    "thumbv7em-none-eabihf:M4F"
)

# Total Flash per target (for bash 3 compatibility)
M0_TOTAL=0
M4F_TOTAL=0

# Format sizes for display
format_size() {
    local size=$1
    if [ "$size" -lt 1024 ]; then
        echo "${size}B"
    else
        awk "BEGIN {printf \"%.1fKB\", $size/1024}"
    fi
}

# Build and analyze each target
for target_spec in "${TARGETS[@]}"; do
    IFS=':' read -r target target_name <<< "$target_spec"

    echo -e "${GREEN}Building: $target_name${NC}"

    cd "$TEST_BINARY_DIR"

    cargo build --release --target "$target" 2>/dev/null || {
        echo -e "${YELLOW}Build failed for $target_name${NC}"
        continue
    }

    # Get binary path
    BINARY="target/$target/release/pot-head-binary-test"

    if [ ! -f "$BINARY" ]; then
        echo -e "${YELLOW}Binary not found: $BINARY${NC}"
        continue
    fi

    # Extract section sizes using detected size tool
    SIZE_OUTPUT=$($SIZE_TOOL "$BINARY" | tail -n 1)
    TEXT=$(echo "$SIZE_OUTPUT" | awk '{print $1}')
    DATA=$(echo "$SIZE_OUTPUT" | awk '{print $2}')

    # Calculate total Flash (text + rodata + data)
    # Note: rodata is included in text section for ARM
    TOTAL=$((TEXT + DATA))

    case "$target_name" in
        "M0+") M0_TOTAL=$TOTAL ;;
        "M4F") M4F_TOTAL=$TOTAL ;;
    esac

    # Append to report
    echo "| $target_name | $(format_size $TEXT) | - | $(format_size $DATA) | $(format_size $TOTAL) |" >> "$REPORT_FILE"
done

cd "$SCRIPT_DIR"

# FPU savings
if [ $M0_TOTAL -gt 0 ] && [ $M4F_TOTAL -gt 0 ]; then
    FPU_SAVINGS=$((M0_TOTAL - M4F_TOTAL))
    FPU_PERCENT=$((FPU_SAVINGS * 100 / M0_TOTAL))
else
    FPU_SAVINGS=0
    FPU_PERCENT=0
fi

# Format savings for display
FPU_SAVINGS_KB=$(awk "BEGIN {printf \"%.1fKB\", $FPU_SAVINGS/1024}")

cat >> "$REPORT_FILE" << EOF

## Hardware FPU

- **M4F smaller than M0+ by**: ${FPU_SAVINGS}B ($FPU_SAVINGS_KB or ${FPU_PERCENT}%)

The pipeline is integer arithmetic. The test binary outputs \`f32\`, whose final conversion links soft-float routines on M0+.

EOF

# Symbol analysis section
if [ -z "${SKIP_BLOAT:-}" ]; then
    echo -e "${GREEN}Analyzing symbols...${NC}"

    cat >> "$REPORT_FILE" << 'EOF'

## Top Symbols by Size

Shows the largest symbols consuming Flash space.

### Cortex-M0+

```
EOF

    cd "$TEST_BINARY_DIR"
    cargo bloat --release --target thumbv6m-none-eabi -n 10 2>/dev/null >> "$REPORT_FILE" || {
        echo "Symbol analysis not available" >> "$REPORT_FILE"
    }

    cat >> "$REPORT_FILE" << 'EOF'
```

### Cortex-M4F

```
EOF

    cargo bloat --release --target thumbv7em-none-eabihf -n 10 2>/dev/null >> "$REPORT_FILE" || {
        echo "Symbol analysis not available" >> "$REPORT_FILE"
    }

    cat >> "$REPORT_FILE" << 'EOF'
```

EOF
fi

cd "$SCRIPT_DIR"

# Add footer
cat >> "$REPORT_FILE" << 'EOF'

---

*Generated by `tools/binary-analyzer/generate_report.sh`*
EOF

echo ""
echo -e "${GREEN}Analysis complete!${NC}"
echo "Report: $REPORT_FILE"
echo ""

# Optional: clean builds to save space
if [ "${CLEAN:-0}" = "1" ]; then
    echo "Cleaning build artifacts..."
    cd "$TEST_BINARY_DIR"
    cargo clean
fi
