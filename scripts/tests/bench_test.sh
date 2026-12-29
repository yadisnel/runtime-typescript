#!/usr/bin/env bash
# The tests of the benchmark harness (057), which measure nothing: they run on any machine.
set -euo pipefail

for file in bench/tests/test_*.py; do
  python3 -I "$file"
done
