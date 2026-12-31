#!/usr/bin/env bash
# The micro-benchmarks of the language and of its modules: builds each program of this folder with rt and runs it alone on
# one CPU. Runs inside Linux, after `cargo test --release -p rt-e2e --test m0_hello` installed the toolchain.
# `run.sh <name>…` runs those only. `json` also runs on Node 24, and `calls` has a program of its own for it.
# `render` is compared with React 19 on Node 24. `cores` takes 16 cores, and `reads` is compared with the same loop in Rust.
# `crypto` is compared with the library in Rust and with OpenSSL, and `echo` with the engine without rt.
# `judge.py` writes bench/results/<date>-micro-<name>.json and fails when a limit is not met.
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
  names=(exceptions chains json hashmap typed-json validate calls cores crypto echo reads render routes)
fi
failed=0
for name in "${names[@]}"; do
  project="target/bench/$name"
  rm -rf "$project"
  cp -R "bench/micro/$name" "$project"
  if [[ $name == hashmap ]]; then
    python3 -I bench/micro/hashmap/specialize.py "$toolchain/std/collections" "$project/src/by_hand.ts"
  fi
  if [[ $name == routes ]]; then
    python3 -I bench/micro/routes/expose.py "$toolchain/std/http/mod.ts"
  fi
  "$toolchain/bin/rt" build --release -C "$project"
  if [[ $name == typed-json ]]; then
    scripts/fetch-pinned.sh twitter-json "$project" >/dev/null
  fi
  settings=(RT_CORES=1)
  if [[ $name == calls ]]; then
    # A span costs nothing without a place to send it. Nobody listens at this one.
    settings+=(OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:9)
  fi
  pinned=(taskset -c "$cpu")
  if [[ $name == cores ]]; then
    settings=(RT_CORES=16)
    pinned=()
  fi
  if [[ $name == reads ]]; then
    head -c 1G /dev/zero >"$project/zeros"
    settings+=(FILE=zeros)
    rustc --edition 2024 -C opt-level=3 -o "$project/numbers" "$project/src/numbers.rs"
  fi
  given=("$project/rt.json")
  if [[ $name == echo ]]; then
    bench/micro/echo/measure.sh "$project" "$cpu" "$((cpu - 1))"
    given+=("$project/engine.json")
  else
    (cd "$project" && env "${settings[@]}" "${pinned[@]}" "dist/$name" >rt.json)
  fi
  if [[ $name == reads ]]; then
    taskset -c "$cpu" "$project/numbers" >"$project/rust.json"
    given+=("$project/rust.json")
    rm "$project/zeros"
  fi
  if [[ $name == crypto ]]; then
    cargo build -q --release -p rt-crypto --example speed
    taskset -c "$cpu" target/release/examples/speed >"$project/rust.json"
    taskset -c "$cpu" python3 -I bench/micro/crypto/openssl.py >"$project/openssl.json"
    given+=("$project/rust.json" "$project/openssl.json")
  fi
  if [[ $name == render ]]; then
    "$folder/bin/node" "$folder/lib/node_modules/npm/bin/npm-cli.js" ci --prefix "$project/react" \
      --ignore-scripts --no-audit --no-fund
    NODE_ENV=production taskset -c "$cpu" "$folder/bin/node" "$project/react/render.mjs" >"$project/react.json"
    given+=("$project/react.json")
  fi
  if [[ $name == json || $name == calls ]]; then
    program=main.ts
    if [[ $name == calls ]]; then
      program=node.mjs
    fi
    taskset -c "$cpu" "$folder/bin/node" "$project/src/$program" >"$project/node.json"
    given+=("$project/node.json")
  fi
  python3 -I bench/micro/judge.py "$name" "${given[@]}" || failed=1
done
exit "$failed"
