#!/usr/bin/env bash
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
cd "$SCRIPT_DIR"

echo "Running RP2350 benchmark..."
echo "Make sure RP2350 hardware is connected and probe-rs is configured."
echo ""

OUTPUT_FILE="$SCRIPT_DIR/../../../reports/rp2350_benchmarks.md"
TEMP_FILE=$(mktemp)
trap "rm -f $TEMP_FILE" EXIT

# Create reports directory if it doesn't exist
mkdir -p "$(dirname "$OUTPUT_FILE")"

# Run cargo in background, capture to temp file
cargo run --release > "$TEMP_FILE" 2>&1 &
CARGO_PID=$!

# Wait for benchmark to complete
sleep 8

# Kill the process
kill $CARGO_PID 2>/dev/null || true
wait $CARGO_PID 2>/dev/null || true

# A run that never finished leaves the last report in place
if ! grep -q "Benchmark complete" "$TEMP_FILE"; then
    cat "$TEMP_FILE" >&2
    echo "The benchmark did not finish; $OUTPUT_FILE is unchanged." >&2
    exit 1
fi

# Generate output file
{
    echo "# RP2350 Benchmark Results"
    echo ""
    echo "> **Note:** These are reference results from specific hardware. Performance may vary"
    echo "> depending on your hardware revision, toolchain version, and environmental factors."
    echo "> Run the benchmark yourself for accurate results on your setup."
    echo ""
    echo "**Last Updated:** $(date '+%Y-%m-%d %H:%M:%S')  "
    echo "**Toolchain:** $(rustc --version)  "
    echo "**Hardware:** Raspberry Pi Pico 2 (RP2350)  "
    echo "**Target:** thumbv8m.main-none-eabihf (Cortex-M33F with FPU)  "
    echo "**Optimization:** --release (LTO enabled)"
    echo ""
    echo "## Results"
    echo ""
    echo '```'

    # probe-rs colours its output even when it goes to a file, and logs its own shutdown after the results
    sed $'s/\033\\[[0-9;]*m//g' "$TEMP_FILE" | sed '/Benchmark complete/,$d'

    echo '```'
} > "$OUTPUT_FILE"

echo ""
echo "Results saved to $OUTPUT_FILE"
