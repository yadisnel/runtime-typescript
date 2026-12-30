#!/usr/bin/env bash
# The micro-benchmarks of the language and of its modules (005 SC-002 and SC-003, 008 SC-002, 019 SC-003 and SC-004, 026
# SC-002 and SC-003, 048 SC-002): builds each program of this folder with rt and runs it alone on one CPU. Runs inside Linux, after `cargo test --release -p rt-e2e --test
# m0_hello` installed the toolchain. `run.sh <name>…` runs those only. `json` also runs on Node 24. `judge.py` writes
# bench/results/<date>-micro-<name>.json and fails when a limit is not met.
set -euo pipefail

cd "$(dirname "$0")/../.."
readonly installed=target/tmp/toolchain
readonly toolchain=target/bench/toolchain
readonly cpu=$(($(nproc) - 1))

if [[ ! -x $installed/bin/rt ]]; then
  echo "micro: run 'cargo test --release -p rt-e2e --test m0_hello' first" >&2
  exit 2
fi
rm -rf "$toolchain"
mkdir -p "$(dirname "$toolchain")"
cp -R "$installed" "$toolchain"

folder=target/pinned/node
archive=$(scripts/fetch-pinned.sh node "$folder")
tar -xJf "$archive" -C "$folder" --strip-components=1

names=("$@")
if ((${#names[@]} == 0)); then
  names=(exceptions chains json hashmap typed-json validate)
fi
failed=0
for name in "${names[@]}"; do
  project="target/bench/$name"
  rm -rf "$project"
  cp -R "bench/micro/$name" "$project"
  if [[ $name == hashmap ]]; then
    python3 -I bench/micro/hashmap/specialize.py "$toolchain/std/collections" "$project/src/by_hand.ts"
  fi
  "$toolchain/bin/rt" build -C "$project"
  if [[ $name == typed-json ]]; then
    scripts/fetch-pinned.sh twitter-json "$project" >/dev/null
  fi
  (cd "$project" && RT_CORES=1 taskset -c "$cpu" "dist/$name" >rt.json)
  given=("$project/rt.json")
  if [[ $name == json ]]; then
    taskset -c "$cpu" "$folder/bin/node" "$project/src/main.ts" >"$project/node.json"
    given+=("$project/node.json")
  fi
  python3 -I bench/micro/judge.py "$name" "${given[@]}" || failed=1
done
exit "$failed"
