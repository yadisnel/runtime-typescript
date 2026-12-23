#!/usr/bin/env bash
# rebuild: the builds of examples/modules-200 that a person makes all day, by the stages of `rt build --timings`. Runs
# inside Linux, after `cargo test --release -p rt-e2e --test m0_hello` installed the toolchain. `measure.py` makes the
# builds and writes bench/results/<date>-rebuild.json; it fails when one of its limits is not met.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly toolchain=target/tmp/toolchain
readonly project=target/bench/modules-200

if [[ ! -x $toolchain/bin/rt ]]; then
  echo "rebuild: run 'cargo test --release -p rt-e2e --test m0_hello' first" >&2
  exit 2
fi
rm -rf "$project"
mkdir -p "$(dirname "$project")"
cp -R examples/modules-200 "$project"
cpus=$(nproc)
taskset -c "0-$((cpus < 8 ? cpus - 1 : 7))" python3 -I bench/scenarios/rebuild/measure.py "$toolchain/bin/rt" "$project"
