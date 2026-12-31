#!/usr/bin/env bash
# Measures the echo server of `dist/echo` and that of the engine without rt, one after the other, with the same client:
# `measure.sh <project> <cpu of the server> <cpu of the client>` writes `rt.json` and `engine.json` in the project.
set -euo pipefail

project=$1
server_cpu=$2
client_cpu=$3
readonly port=7007

cargo build -q --release -p rt-engine --example echo
rustc --edition 2024 -C opt-level=3 -o "$project/load" "$project/src/load.rs"

measured() {
  local result=$1
  shift
  ECHO_PORT=$port RT_CORES=1 taskset -c "$server_cpu" "$@" >"$project/server.log" 2>&1 &
  local server=$!
  taskset -c "$client_cpu" "$project/load" "$port" "${PARTS:-1}" >"$result"
  wait "$server"
}

measured "$project/rt.json" "$project/dist/echo"
measured "$project/engine.json" target/release/examples/echo --smp 1
