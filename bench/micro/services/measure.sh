#!/usr/bin/env bash
# What `bench/services.sh` runs inside Linux, in the network of the services: the program of rt, and the judge with the
# numbers of the other tools, which are in OTHER.
set -euo pipefail

readonly project=target/bench/services
rm -rf "$project"
mkdir -p target/bench
cp -R bench/micro/services "$project"
target/tmp/toolchain/bin/rt build --release -C "$project"
head -c 1G /dev/zero >"$project/large"
export RT_CORES=1 REDIS=redis://redis:6379 STORAGE=http://minio:9000 LARGE="$project/large"
export MAIL=mailpit NATS=nats://nats:4222
PEER=1 "$project/dist/services" &
first=$!
PEER=2 "$project/dist/services" &
second=$!
trap 'kill "$first" "$second"' EXIT
"$project/dist/services" >"$project/rt.json"
rm "$project/large"
echo "$OTHER" >"$project/other.json"
python3 -I bench/micro/judge.py services "$project/rt.json" "$project/other.json"
