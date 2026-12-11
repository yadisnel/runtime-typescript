#!/usr/bin/env bash
# engine-plaintext (002 SC-003): the plaintext server built on rt-runtime against the same server on the engine of
# TeselaDB at a89358192, loaded with wrk over keep-alive connections. Runs inside Linux after
# `cargo xtask engine-compare --stage-only` staged the engine. The first half of the CPUs serves and the second half runs
# wrk; each round runs both servers in turn after a discarded warm-up. Writes bench/results/<date>-engine-plaintext.json
# and fails when the median of rt is under 90 % of the median of TeselaDB.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly rounds=3
readonly duration="${RT_BENCH_DURATION:-10}"
readonly warmup=3
readonly connections=256
readonly min_percent=90
readonly port=8080

if [[ ! -f .engine-compare/Cargo.toml ]]; then
  echo "engine-plaintext: run 'cargo xtask engine-compare --stage-only' on the host first" >&2
  exit 2
fi
cargo build --release --offline -p rt-runtime --example plaintext
CARGO_TARGET_DIR=target/engine-compare cargo build --release --offline --manifest-path .engine-compare/Cargo.toml -p plaintext

cpus=$(nproc)
half=$((cpus / 2))
server_cpus="0-$((half - 1))"
client_cpus="${half}-$((cpus - 1))"

# Starts a server on the server CPUs, waits for it, warms it up, measures it and stops it; prints requests per second.
measure() {
  RT_PLAINTEXT_PORT=$port RT_CORES=$half taskset -c "$server_cpus" "$@" >/dev/null 2>&1 &
  local pid=$!
  for _ in $(seq 1 100); do
    curl -s -o /dev/null "http://127.0.0.1:$port/plaintext" && break
    sleep 0.1
  done
  taskset -c "$client_cpus" wrk -t "$half" -c "$connections" -d "${warmup}s" "http://127.0.0.1:$port/plaintext" >/dev/null
  taskset -c "$client_cpus" wrk -t "$half" -c "$connections" -d "${duration}s" "http://127.0.0.1:$port/plaintext" |
    awk '/^Requests\/sec:/ {print $2}'
  kill "$pid"
  wait "$pid" 2>/dev/null || true
}

rt_runs=()
teseladb_runs=()
for _ in $(seq 1 "$rounds"); do
  rt_runs+=("$(measure target/release/examples/plaintext)")
  teseladb_runs+=("$(measure target/engine-compare/release/plaintext --smp "$half")")
done

median() { printf '%s\n' "$@" | sort -g | awk '{v[NR]=$1} END {print v[int((NR+1)/2)]}'; }
rt_median=$(median "${rt_runs[@]}")
teseladb_median=$(median "${teseladb_runs[@]}")
percent=$(awk -v r="$rt_median" -v t="$teseladb_median" 'BEGIN {printf "%.1f", 100 * r / t}')

mkdir -p bench/results
result="bench/results/$(date +%Y-%m-%d)-engine-plaintext.json"
cat >"$result" <<JSON
{
  "scenario": "engine-plaintext",
  "machine": {"cpus": $cpus, "server_cpus": "$server_cpus", "client_cpus": "$client_cpus", "arch": "$(uname -m)"},
  "kernel": "$(uname -r)",
  "rustc": "$(rustc --version)",
  "wrk": {"connections": $connections, "threads": $half, "seconds": $duration, "warmup_seconds": $warmup},
  "requests_per_second": {"rt": [$(IFS=,; echo "${rt_runs[*]}")], "teseladb": [$(IFS=,; echo "${teseladb_runs[*]}")]},
  "median": {"rt": $rt_median, "teseladb": $teseladb_median},
  "rt_percent_of_teseladb": $percent
}
JSON
echo "engine-plaintext: rt ${rt_runs[*]} | TeselaDB ${teseladb_runs[*]} | rt at ${percent} % of TeselaDB -> $result"
awk -v p="$percent" -v m="$min_percent" 'BEGIN {exit !(p >= m)}'
