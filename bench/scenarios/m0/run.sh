#!/usr/bin/env bash
# m0 (014 SC-002): examples/hello built with rt against the same handler on the HTTP server of Node 24, one process for
# each core, loaded with wrk over 256 keep-alive connections. Runs inside Linux, after `cargo test --release -p rt-e2e
# --test m0_hello` built the example. The first half of the CPUs serves and the second half runs wrk; each round measures
# both servers in turn after a discarded warm-up. Writes bench/results/<date>-m0.json and fails when the median of rt is
# not above that of Node for the text or for the JSON.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly rounds=3
readonly duration="${RT_BENCH_DURATION:-10}"
readonly warmup=3
readonly connections=256
readonly port=8080
readonly hello=target/tmp/m0-hello/hello/dist/hello

if [[ ! -x $hello ]]; then
  echo "m0: run 'cargo test --release -p rt-e2e --test m0_hello' first" >&2
  exit 2
fi
folder=target/pinned/node
archive=$(scripts/fetch-pinned.sh node "$folder")
tar -xJf "$archive" -C "$folder" --strip-components=1
node="$folder/bin/node"

cpus=$(nproc)
half=$((cpus / 2))
server_cpus="0-$((half - 1))"
client_cpus="${half}-$((cpus - 1))"

# Requests per second of a path, over the client CPUs.
load() {
  taskset -c "$client_cpus" wrk -t "$half" -c "$connections" -d "$1s" "http://127.0.0.1:$port$2" |
    awk '/^Requests\/sec:/ {print $2}'
}

# Starts a server on the server CPUs, waits for it, warms it up, measures the path given first and stops it.
measure() {
  local path=$1
  shift
  PORT=$port RT_CORES=$half CORES=$half taskset -c "$server_cpus" "$@" >/dev/null 2>&1 &
  local pid=$!
  for _ in $(seq 1 100); do
    curl -s -o /dev/null "http://127.0.0.1:$port$path" && break
    sleep 0.1
  done
  load "$warmup" "$path" >/dev/null
  load "$duration" "$path"
  kill "$pid"
  wait "$pid" 2>/dev/null || true
}

median() { printf '%s\n' "$@" | sort -g | awk '{v[NR]=$1} END {print v[int((NR+1)/2)]}'; }

results=()
is_above=1
for path in / /json; do
  rt_runs=()
  node_runs=()
  for _ in $(seq 1 "$rounds"); do
    rt_runs+=("$(measure "$path" "$hello")")
    node_runs+=("$(measure "$path" "$node" bench/scenarios/m0/node.mjs)")
  done
  rt_median=$(median "${rt_runs[@]}")
  node_median=$(median "${node_runs[@]}")
  awk -v r="$rt_median" -v n="$node_median" 'BEGIN {exit !(r > n)}' || is_above=0
  results+=("$(printf '{"path": "%s", "rt": [%s], "node": [%s], "median": {"rt": %s, "node": %s}}' "$path" \
    "$(IFS=,; echo "${rt_runs[*]}")" "$(IFS=,; echo "${node_runs[*]}")" "$rt_median" "$node_median")")
  echo "m0 $path: rt ${rt_runs[*]} | Node ${node_runs[*]} | medians $rt_median and $node_median"
done

mkdir -p bench/results
result="bench/results/$(date +%Y-%m-%d)-m0.json"
cat >"$result" <<JSON
{
  "scenario": "m0",
  "machine": {"cpus": $cpus, "server_cpus": "$server_cpus", "client_cpus": "$client_cpus", "arch": "$(uname -m)"},
  "kernel": "$(uname -r)",
  "node": "$("$node" --version)",
  "wrk": {"connections": $connections, "threads": $half, "seconds": $duration, "warmup_seconds": $warmup},
  "requests_per_second": [$(IFS=,; echo "${results[*]}")]
}
JSON
echo "m0: $result"
((is_above))
