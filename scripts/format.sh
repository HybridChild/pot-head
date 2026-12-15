#!/bin/bash

# format.sh - Run cargo fmt for all subprojects

set -e

echo "Formatting pot-head workspace..."

# Root project
echo "  [1/6] Root project"
cargo fmt

# Examples
echo "  [2/6] examples/interactive"
(cd examples/interactive && cargo fmt)

# Tools
echo "  [3/6] tools/sizeof-calculator"
(cd tools/sizeof-calculator && cargo fmt)

echo "  [4/6] tools/binary-analyzer/test-binary"
(cd tools/binary-analyzer/test-binary && cargo fmt)

echo "  [5/6] tools/benchmark/rp2040"
(cd tools/benchmark/rp2040 && cargo fmt)

echo "  [6/6] tools/benchmark/rp2350"
(cd tools/benchmark/rp2350 && cargo fmt)

echo ""
echo "Format complete!"
