#!/usr/bin/env bash
# compiler-front (006 SC-002, SC-003): the parsing speed of one core over SWC's TypeScript fixtures and the build of the
# module graph of examples/modules-200 with 8 threads, measured by the front_bench example of rtc-resolve on 8 pinned
# cores, one warm-up and seven rounds. Runs inside Linux on an idle machine. Writes
# bench/results/<date>-compiler-front.json and fails when the median parsing speed is under 50 MB/s or the median
# graph build takes 150 ms or more.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly rounds=7
readonly threads=8
readonly min_mb_per_s=50
readonly max_graph_ms=150

if (($(nproc) < threads)); then
  echo "compiler-front: needs $threads cores, this machine has $(nproc)" >&2
  exit 2
fi
cargo build --release --offline -p rtc-resolve --example front_bench
result=$(taskset -c "0-$((threads - 1))" target/release/examples/front_bench --rounds "$rounds" --threads "$threads")

date=$(date -u +%Y-%m-%d)
mkdir -p bench/results
printf '{"scenario": "compiler-front", "date": "%s", "machine": "%s", "cpus": %s, "rustc": "%s", "result": %s}\n' \
  "$date" "$(uname -srm)" "$(nproc)" "$(rustc --version)" "$result" >"bench/results/$date-compiler-front.json"

parse=$(sed -E 's/.*"parse": \{[^}]*"median": ([0-9.]+).*/\1/' <<<"$result")
graph=$(sed -E 's/.*"graph": \{[^}]*"median": ([0-9.]+).*/\1/' <<<"$result")
echo "compiler-front: parsing $parse MB/s per core (at least $min_mb_per_s), graph $graph ms (under $max_graph_ms)"
awk -v p="$parse" -v g="$graph" -v mp="$min_mb_per_s" -v mg="$max_graph_ms" 'BEGIN { exit !(p >= mp && g < mg) }'
