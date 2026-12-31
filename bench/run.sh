#!/usr/bin/env bash
# Measures a scenario (contract api-bench.md) and writes its result in bench/results. Runs inside Linux, on an
# idle machine, after `cargo test --release -p rt-e2e --test m0_hello` installed the toolchain.
#
#   bench/run.sh <scenario> [--rounds 3] [--cores <server cores>] [--targets rt,node,bun,axum] [--out bench/results/]
#   bench/run.sh <scenario> --smoke      runs everything for a moment, and measures nothing
#   bench/run.sh reference --keep        makes the result the baseline of this machine
#   bench/run.sh reference --prove       tests that the gate passes this build and finds it when it is slower
#   bench/run.sh reference --slowed 15   stops the server 15 % of the time
#   bench/run.sh --table        writes the table of bench/README.md again, from the results
#
# Exit status: 0 on success, 1 when the reference is worse than its baseline or a program fails a smoke run, 2 on a
# usage error.
set -euo pipefail

cd "$(dirname "$0")/.."
exec python3 -I bench/lib "$@"
