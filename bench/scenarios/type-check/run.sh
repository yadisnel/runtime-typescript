#!/usr/bin/env bash
# type-check (007 SC-003): the full check of examples/modules-200 and the check after a change inside a function
# body, measured by the check_bench example of rtc-types on 8 pinned cores, one warm-up and seven rounds. Runs inside
# Linux on an idle machine. Writes bench/results/<date>-type-check.json and fails when the median full check takes
# 250 ms or more or the median incremental check 50 ms or more.
set -euo pipefail

cd "$(dirname "$0")/../../.."
readonly rounds=7
readonly cores=8
readonly max_full_ms=250
readonly max_incremental_ms=50

if (($(nproc) < cores)); then
  echo "type-check: needs $cores cores, this machine has $(nproc)" >&2
  exit 2
fi
cargo build --release --offline -p rtc-types --example check_bench
result=$(taskset -c "0-$((cores - 1))" target/release/examples/check_bench --rounds "$rounds")

date=$(date -u +%Y-%m-%d)
mkdir -p bench/results
printf '{"scenario": "type-check", "date": "%s", "machine": "%s", "cpus": %s, "rustc": "%s", "result": %s}\n' \
  "$date" "$(uname -srm)" "$(nproc)" "$(rustc --version)" "$result" >"bench/results/$date-type-check.json"

full=$(sed -E 's/.*"full": \{"median": ([0-9.]+).*/\1/' <<<"$result")
incremental=$(sed -E 's/.*"incremental": \{"median": ([0-9.]+).*/\1/' <<<"$result")
echo "type-check: full $full ms (under $max_full_ms), incremental $incremental ms (under $max_incremental_ms)"
awk -v f="$full" -v i="$incremental" -v mf="$max_full_ms" -v mi="$max_incremental_ms" 'BEGIN { exit !(f < mf && i < mi) }'
