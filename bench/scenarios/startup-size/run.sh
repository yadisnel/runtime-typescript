#!/usr/bin/env bash
# startup-size (002 SC-002): the size of a static musl executable that starts the runtime, stripped, and the time it
# takes to start 16 cores and open their listeners. Runs inside Linux. Builds the example `startup` of rt-runtime for
# the musl target of this machine without symbols, then starts it ten times with RT_CORES=16 after a discarded run.
# Writes bench/results/<date>-startup-size.json and fails at 3 MB or more, or at a median start of 10 ms or more.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly runs=10
readonly cores=16
readonly max_bytes=$((3 * 1024 * 1024))
readonly max_micros=10000
readonly port=18080
target="$(uname -m)-unknown-linux-musl"

cargo build --release --offline -p rt-runtime --example startup --target "$target" --config 'profile.release.strip="symbols"'
exe="target/$target/release/examples/startup"
bytes=$(stat -c %s "$exe")

# Starts the program once and prints the microseconds it reported.
start_once() {
  RT_CORES=$cores RT_STARTUP_PORT=$port python3 -I -c '
import os, sys, time
os.environ["RT_STARTUP_EPOCH_NS"] = str(time.time_ns())
os.execv(sys.argv[1], sys.argv[1:])
' "$exe" | awk '$1 == "ready" {print $2}'
}

start_once >/dev/null
starts=()
for _ in $(seq 1 "$runs"); do
  starts+=("$(start_once)")
done
median=$(printf '%s\n' "${starts[@]}" | sort -g | awk '{v[NR]=$1} END {print v[int((NR+1)/2)]}')

mkdir -p bench/results
result="bench/results/$(date +%Y-%m-%d)-startup-size.json"
cat >"$result" <<JSON
{
  "scenario": "startup-size",
  "machine": {"cpus": $(nproc), "arch": "$(uname -m)"},
  "kernel": "$(uname -r)",
  "rustc": "$(rustc --version)",
  "target": "$target",
  "stripped_bytes": $bytes,
  "cores": $cores,
  "start_microseconds": [$(IFS=,; echo "${starts[*]}")],
  "median_start_microseconds": $median
}
JSON
echo "startup-size: $bytes bytes stripped, start ${starts[*]} us, median $median us -> $result"
((bytes < max_bytes)) && awk -v m="$median" -v l="$max_micros" 'BEGIN {exit !(m < l)}'
