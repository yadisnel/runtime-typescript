#!/usr/bin/env bash
# Runs the tests of `rt:storage`, `rt:redis` and `rt:nats` against MinIO, Redis, Valkey and NATS (037 T002, 051 T001).
#
#   scripts/test-services.sh [arguments of scripts/test-linux.sh before its --]
#
# Starts the servers of e2e/compose.yaml in a project of their own, runs the tests in the Linux image inside their
# network, and takes the servers away.
# Exit status: that of the tests.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
project="rt-services-$(printf '%s' "$root" | cksum | cut -d' ' -f1)"
# The ports of the machine stay free: the tests use the names of the network.
compose=(docker compose --project-name "$project" -f "$root/e2e/compose.yaml" -f "$root/e2e/compose.private.yaml")
trap '"${compose[@]}" down --volumes >&2' EXIT
"${compose[@]}" up --detach --wait minio redis redis-cluster redis-sentinel valkey nats >&2
"$root/scripts/test-linux.sh" "$@" --network "${project}_default" -- \
  cargo test --package rt-e2e --features services --test services
