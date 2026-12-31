#!/usr/bin/env bash
# Compares the clients of rt with `redis-benchmark` and with `aws s3 cp`, against the same Redis and the same MinIO, in
# containers of their own, and measures the emails to a Mailpit and the messages between processes through NATS. Runs on
# the machine, idle, after `scripts/test-linux.sh -- cargo test --release -p rt-e2e --test m0_hello` installed the
# toolchain. `judge.py` writes bench/results/<date>-micro-services.json and fails when a limit is not met.
set -euo pipefail

readonly aws=amazon/aws-cli:2.44.11@sha256:6162148aefc9176c2c8612bd0f6380fbf2ca50b8fe8d0c787a3ff63be155e83a
readonly rounds=5
root=$(cd "$(dirname "$0")/.." && pwd)
project="rt-bench-$(printf '%s' "$root" | cksum | cut -d' ' -f1)"
compose=(docker compose --project-name "$project" -f "$root/e2e/compose.yaml" -f "$root/e2e/compose.private.yaml")
trap '"${compose[@]}" down --volumes >&2' EXIT
"${compose[@]}" up --detach --wait redis minio nats mailpit >&2

# The text of the numbers that it gets, as a list of JSON.
list() {
  local IFS=,
  echo "[$*]"
}

gets=()
for ((round = 0; round < rounds; round += 1)); do
  # The second column of `"test","rps",…`.
  gets+=("$("${compose[@]}" run --rm --no-deps -T redis redis-benchmark -h redis -c 50 -P 16 -n 1000000 -t get --csv |
    awk -F '"' '$2 == "GET" { print $4 }')")
done
uploads=$(docker run --rm --network "${project}_default" --entrypoint bash \
  -e AWS_ACCESS_KEY_ID=minio -e AWS_SECRET_ACCESS_KEY=minio-secret -e AWS_DEFAULT_REGION=us-east-1 "$aws" -c "
    set -eu
    head -c 1G /dev/zero >/tmp/large
    for ((round = 0; round < $rounds; round += 1)); do
      begin=\$(date +%s%N)
      aws --endpoint-url http://minio:9000 s3 cp --only-show-errors /tmp/large s3://files/aws
      echo \$(((\$(date +%s%N) - begin) / 1000000))
    done")
other="{\"get\":$(list "${gets[@]}"),\"upload\":[${uploads//$'\n'/,}]}"

"$root/scripts/test-linux.sh" --network "${project}_default" -- env OTHER="$other" \
  bash bench/micro/services/measure.sh
