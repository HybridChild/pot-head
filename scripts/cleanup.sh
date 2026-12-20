#!/bin/bash

# cleanup.sh - Run cargo clean for all subprojects

set -e

echo "Cleaning pot-head workspace..."

# Root project
echo "  [1/6] Root project"
cargo clean

# Examples
echo "  [2/6] examples/interactive"
(cd examples/interactive && cargo clean)

# Tools
echo "  [3/6] tools/binary-analyzer/test-binary"
(cd tools/binary-analyzer/test-binary && cargo clean)

echo "  [4/6] tools/benchmark/rp2040"
(cd tools/benchmark/rp2040 && cargo clean)

echo "  [5/6] tools/benchmark/rp2350"
(cd tools/benchmark/rp2350 && cargo clean)

# Remove tmp directory if it exists
if [ -d "tmp" ]; then
    echo "  [6/6] Removing tmp directory"
    rm -rf tmp
else
    echo "  [6/6] tmp directory (not present)"
fi

echo ""
echo "Cleanup complete!"
