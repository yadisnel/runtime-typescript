#!/usr/bin/env bash
# Runs the tests of `rt:storage`, `rt:redis`, `rt:nats` and `rt:mail` against MinIO, Redis, Valkey, NATS and Mailpit
# (037 T002, 050 T001, 051 T001), those of `oauth` against Dex (047 T003), the jobs that several processes share (044
# T026), those of the certificates against Pebble (032 T012), those of the WebSockets against the suite of Autobahn (035
# T001) and those of the traces against the OpenTelemetry Collector (053 T002).
#
#   scripts/test-services.sh [arguments of scripts/test-linux.sh before its --]
#
# Starts the servers of e2e/compose.yaml in a project of their own, runs the tests in the Linux image inside their
# network, and takes the servers away.
# CARGO_BUILD_JOBS, when it is set, limits the build in the image too.
# Exit status: that of the tests.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
project="rt-services-$(printf '%s' "$root" | cksum | cut -d' ' -f1)"
# The ports of the machine stay free: the tests use the names of the network.
compose=(docker compose --project-name "$project" -f "$root/e2e/compose.yaml" -f "$root/e2e/compose.private.yaml")
trap '"${compose[@]}" down --volumes >&2' EXIT
"${compose[@]}" up --detach --wait minio redis redis-cluster redis-sentinel valkey nats postgres pebble dex \
  mailpit mailpit-starttls mailpit-tls autobahn-client autobahn-server otel-collector >&2
# What signs the certificate of Pebble itself is in its image. Pebble finds the tests by the name of their domain.
pebble_root=$("${compose[@]}" cp pebble:/test/certs/pebble.minica.pem - | tar -xOf -)
"$root/scripts/test-linux.sh" "$@" --network "name=${project}_default,alias=site.test" -- \
  env PEBBLE_ROOT="$pebble_root" ${CARGO_BUILD_JOBS:+CARGO_BUILD_JOBS="$CARGO_BUILD_JOBS"} \
  cargo test --no-fail-fast --package rt-e2e --features services --test services --test tasks --test leaders --test certificates \
  --test autobahn --test collected
