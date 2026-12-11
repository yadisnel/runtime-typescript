#!/usr/bin/env bash
# blocking-interference (002 SC-005): the p99 latency of the plaintext server on 4 cores, alone and while 16 blocking
# threads stay busy with 10 ms calls of CPU work (4 in flight per core). The server runs on CPUs 0-7, its cores pinned
# to 0-3 and the blocking threads free on 0-7; wrk runs on the next 4 CPUs. Each round measures both after a discarded
# warm-up. Writes bench/results/<date>-blocking-interference.json and fails when the median p99 rises 10 % or more.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly rounds=3
readonly duration="${RT_BENCH_DURATION:-10}"
readonly warmup=3
readonly cores=4
readonly calls_per_core=4
readonly connections=64
readonly max_rise_percent=10
readonly port=8080
readonly server_cpus="0-7"
readonly client_cpus="8-11"

if (($(nproc) < 12)); then
  echo "blocking-interference: needs 12 CPUs, this machine has $(nproc)" >&2
  exit 2
fi
cargo build --release --offline -p rt-runtime --example plaintext

# Prints the p99 latency in microseconds of the server started with blocking calls `$1` per core.
p99() {
  RT_PLAINTEXT_PORT=$port RT_CORES=$cores RT_PLAINTEXT_BLOCKING_CALLS="$1" \
    taskset -c "$server_cpus" target/release/examples/plaintext >/dev/null 2>&1 &
  local pid=$!
  for _ in $(seq 1 100); do
    curl -s -o /dev/null "http://127.0.0.1:$port/plaintext" && break
    sleep 0.1
  done
  taskset -c "$client_cpus" wrk -t 4 -c "$connections" -d "${warmup}s" "http://127.0.0.1:$port/plaintext" >/dev/null
  taskset -c "$client_cpus" wrk -t 4 -c "$connections" -d "${duration}s" --latency "http://127.0.0.1:$port/plaintext" |
    awk '$1 == "99%" {v = $2; if (v ~ /us$/) {sub(/us$/, "", v); print v} else if (v ~ /ms$/) {sub(/ms$/, "", v); print v * 1000} else if (v ~ /s$/) {sub(/s$/, "", v); print v * 1000000}}'
  kill "$pid"
  wait "$pid" 2>/dev/null || true
}

alone=()
busy=()
for _ in $(seq 1 "$rounds"); do
  alone+=("$(p99 0)")
  busy+=("$(p99 "$calls_per_core")")
done

median() { printf '%s\n' "$@" | sort -g | awk '{v[NR]=$1} END {print v[int((NR+1)/2)]}'; }
alone_median=$(median "${alone[@]}")
busy_median=$(median "${busy[@]}")
rise=$(awk -v a="$alone_median" -v b="$busy_median" 'BEGIN {printf "%.1f", 100 * (b - a) / a}')

mkdir -p bench/results
result="bench/results/$(date +%Y-%m-%d)-blocking-interference.json"
cat >"$result" <<JSON
{
  "scenario": "blocking-interference",
  "machine": {"cpus": $(nproc), "server_cpus": "$server_cpus", "client_cpus": "$client_cpus", "arch": "$(uname -m)"},
  "kernel": "$(uname -r)",
  "rustc": "$(rustc --version)",
  "load": {"cores": $cores, "blocking_threads": $((cores * calls_per_core)), "call_ms": 10, "connections": $connections, "seconds": $duration},
  "p99_microseconds": {"alone": [$(IFS=,; echo "${alone[*]}")], "busy": [$(IFS=,; echo "${busy[*]}")]},
  "median": {"alone": $alone_median, "busy": $busy_median},
  "rise_percent": $rise
}
JSON
echo "blocking-interference: p99 alone ${alone[*]} us | busy ${busy[*]} us | rise ${rise} % -> $result"
awk -v r="$rise" -v m="$max_rise_percent" 'BEGIN {exit !(r < m)}'
