#!/bin/bash

# cleanup.sh - Run cargo clean for all subprojects

set -e

echo "Cleaning pot-head workspace..."

# Root project
echo "  [1/7] Root project"
cargo clean

# Examples
echo "  [2/7] examples/interactive"
(cd examples/interactive && cargo clean)

# Tools
echo "  [3/7] tools/sizeof-calculator"
(cd tools/sizeof-calculator && cargo clean)

echo "  [4/7] tools/binary-analyzer/test-binary"
(cd tools/binary-analyzer/test-binary && cargo clean)

echo "  [5/7] tools/benchmark/rp2040"
(cd tools/benchmark/rp2040 && cargo clean)

echo "  [6/7] tools/benchmark/rp2350"
(cd tools/benchmark/rp2350 && cargo clean)

# Remove tmp directory if it exists
if [ -d "tmp" ]; then
    echo "  [7/7] Removing tmp directory"
    rm -rf tmp
else
    echo "  [7/7] tmp directory (not present)"
fi

echo ""
echo "Cleanup complete!"
