#!/usr/bin/env bash
set -euo pipefail

# binary-analyzer: Flash footprint analysis for pot-head
# Measures binary size impact of feature flags across ARM Cortex-M targets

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

| Target | Features | .text | .rodata | .data | Total Flash | Notes |
|--------|----------|-------|---------|-------|-------------|-------|
EOF

# Feature configurations
# Format: "name:cargo_flags:description"
FEATURES=(
    "minimal:--no-default-features:No grab-mode"
    "default::grab-mode"
    "full:--all-features:All features enabled"
)

# Targets to test
TARGETS=(
    "thumbv6m-none-eabi:M0+"
    "thumbv7em-none-eabihf:M4F"
)

# Variables to store sizes (for bash 3 compatibility)
M0_MINIMAL_TEXT=0
M0_MINIMAL_DATA=0
M0_MINIMAL_TOTAL=0
M0_DEFAULT_TEXT=0
M0_DEFAULT_DATA=0
M0_DEFAULT_TOTAL=0
M0_FULL_TEXT=0
M0_FULL_DATA=0
M0_FULL_TOTAL=0

M4F_MINIMAL_TEXT=0
M4F_MINIMAL_DATA=0
M4F_MINIMAL_TOTAL=0
M4F_DEFAULT_TEXT=0
M4F_DEFAULT_DATA=0
M4F_DEFAULT_TOTAL=0
M4F_FULL_TEXT=0
M4F_FULL_DATA=0
M4F_FULL_TOTAL=0

# Build and analyze each combination
for target_spec in "${TARGETS[@]}"; do
    IFS=':' read -r target target_name <<< "$target_spec"

    for feature_spec in "${FEATURES[@]}"; do
        IFS=':' read -r feature_name feature_flags feature_desc <<< "$feature_spec"

        echo -e "${GREEN}Building: $target_name / $feature_name${NC}"

        cd "$TEST_BINARY_DIR"

        # Build with specified features
        if [ -z "$feature_flags" ]; then
            cargo build --release --target "$target" 2>/dev/null || {
                echo -e "${YELLOW}Build failed for $target_name/$feature_name${NC}"
                continue
            }
        else
            cargo build --release --target "$target" $feature_flags 2>/dev/null || {
                echo -e "${YELLOW}Build failed for $target_name/$feature_name${NC}"
                continue
            }
        fi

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
        BSS=$(echo "$SIZE_OUTPUT" | awk '{print $3}')

        # Calculate total Flash (text + rodata + data)
        # Note: rodata is included in text section for ARM
        TOTAL=$((TEXT + DATA))

        # Store sizes in variables (bash 3 compatible)
        case "${target_name}_${feature_name}" in
            "M0+_minimal")
                M0_MINIMAL_TEXT=$TEXT
                M0_MINIMAL_DATA=$DATA
                M0_MINIMAL_TOTAL=$TOTAL
                ;;
            "M0+_default")
                M0_DEFAULT_TEXT=$TEXT
                M0_DEFAULT_DATA=$DATA
                M0_DEFAULT_TOTAL=$TOTAL
                ;;
            "M0+_full")
                M0_FULL_TEXT=$TEXT
                M0_FULL_DATA=$DATA
                M0_FULL_TOTAL=$TOTAL
                ;;
            "M4F_minimal")
                M4F_MINIMAL_TEXT=$TEXT
                M4F_MINIMAL_DATA=$DATA
                M4F_MINIMAL_TOTAL=$TOTAL
                ;;
            "M4F_default")
                M4F_DEFAULT_TEXT=$TEXT
                M4F_DEFAULT_DATA=$DATA
                M4F_DEFAULT_TOTAL=$TOTAL
                ;;
            "M4F_full")
                M4F_FULL_TEXT=$TEXT
                M4F_FULL_DATA=$DATA
                M4F_FULL_TOTAL=$TOTAL
                ;;
        esac

        # Format sizes for display
        format_size() {
            local size=$1
            if [ "$size" -lt 1024 ]; then
                echo "${size}B"
            else
                awk "BEGIN {printf \"%.1fKB\", $size/1024}"
            fi
        }

        TEXT_DISPLAY=$(format_size $TEXT)
        DATA_DISPLAY=$(format_size $DATA)
        TOTAL_DISPLAY=$(format_size $TOTAL)

        # Append to report
        echo "| $target_name | $feature_name | $TEXT_DISPLAY | - | $DATA_DISPLAY | $TOTAL_DISPLAY | $feature_desc |" >> "$REPORT_FILE"
    done
done

cd "$SCRIPT_DIR"

# Add feature cost breakdown section
cat >> "$REPORT_FILE" << 'EOF'

## Feature Cost Breakdown

Analysis of binary size impact per feature:

EOF

# Calculate feature costs (variables already set from build loop)
# grab-mode cost
M0_GRAB_COST=$((M0_DEFAULT_TOTAL - M0_MINIMAL_TOTAL))
M4F_GRAB_COST=$((M4F_DEFAULT_TOTAL - M4F_MINIMAL_TOTAL))

# moving-average cost
M0_MA_COST=$((M0_FULL_TOTAL - M0_DEFAULT_TOTAL))
M4F_MA_COST=$((M4F_FULL_TOTAL - M4F_DEFAULT_TOTAL))

# FPU savings
if [ $M0_DEFAULT_TOTAL -gt 0 ] && [ $M4F_DEFAULT_TOTAL -gt 0 ]; then
    FPU_SAVINGS=$((M0_DEFAULT_TOTAL - M4F_DEFAULT_TOTAL))
    FPU_PERCENT=$((FPU_SAVINGS * 100 / M0_DEFAULT_TOTAL))
else
    FPU_SAVINGS=0
    FPU_PERCENT=0
fi

# Format costs for display
FPU_SAVINGS_KB=$(awk "BEGIN {printf \"%.1fKB\", $FPU_SAVINGS/1024}")

cat >> "$REPORT_FILE" << EOF
### grab-mode feature

- **M0+**: +${M0_GRAB_COST}B
- **M4F**: +${M4F_GRAB_COST}B

Pickup and PassThrough logic, which the test binary's configuration uses.

### moving-average feature

- **M0+**: +${M0_MA_COST}B
- **M4F**: +${M4F_MA_COST}B

The test binary's configuration uses the EMA filter, so this is the cost of enabling the feature without using the moving average.

### Hardware FPU (default features)

- **M4F smaller than M0+ by**: ${FPU_SAVINGS}B ($FPU_SAVINGS_KB or ${FPU_PERCENT}%)

The pipeline is integer arithmetic. The test binary outputs \`f32\`, whose final conversion links soft-float routines on M0+.

EOF

# Symbol analysis section
if [ -z "${SKIP_BLOAT:-}" ]; then
    echo -e "${GREEN}Analyzing symbols...${NC}"

    cat >> "$REPORT_FILE" << 'EOF'

## Top Symbols by Size

Shows the largest symbols consuming Flash space (default features).

### Cortex-M0+ (default features)

```
EOF

    cd "$TEST_BINARY_DIR"
    cargo bloat --release --target thumbv6m-none-eabi -n 10 2>/dev/null >> "$REPORT_FILE" || {
        echo "Symbol analysis not available" >> "$REPORT_FILE"
    }

    cat >> "$REPORT_FILE" << 'EOF'
```

### Cortex-M4F (default features)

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
