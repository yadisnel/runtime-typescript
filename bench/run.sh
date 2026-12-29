#!/usr/bin/env bash
# Measures a scenario of 057 (contract api-bench.md) and writes its result in bench/results. Runs inside Linux, on an
# idle machine, after `cargo test --release -p rt-e2e --test m0_hello` installed the toolchain.
#
#   bench/run.sh <scenario> [--rounds 3] [--cores <server cores>] [--targets rt,node,bun,axum] [--out bench/results/]
#   bench/run.sh --table        writes the table of bench/README.md again, from the results
#
# Exit status: 0 on success, 1 when the reference is worse than its baseline, 2 on a usage error.
set -euo pipefail

cd "$(dirname "$0")/.."
exec python3 -I bench/lib "$@"
