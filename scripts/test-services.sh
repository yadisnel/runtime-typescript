#!/usr/bin/env bash
# Runs the tests of `rt:storage`, `rt:redis`, `rt:nats` and `rt:mail` against MinIO, Redis, Valkey, NATS and Mailpit,
# those of `oauth` against Dex, the jobs that several processes share, those of the certificates against Pebble, those of
# the WebSockets against the suite of Autobahn and those of the traces against the OpenTelemetry Collector.
#
#   scripts/test-services.sh [arguments of scripts/test-linux.sh before its --]
#
# Starts the servers of e2e/compose.yaml in a project of their own, runs the tests in the Linux image inside their
# network, and takes the servers away.
# CARGO_BUILD_JOBS, when it is set, limits the build in the image too.
# Exit status: that of the tests, or 2 when a server does not start, whose log it shows.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
project="rt-services-$(printf '%s' "$root" | cksum | cut -d' ' -f1)"
# The ports of the machine stay free: the tests use the names of the network.
compose=(docker compose --project-name "$project" -f "$root/e2e/compose.yaml" -f "$root/e2e/compose.private.yaml")
trap '"${compose[@]}" down --volumes >&2' EXIT
if ! "${compose[@]}" up --detach --wait minio redis redis-cluster redis-sentinel valkey nats postgres pebble dex \
  mailpit mailpit-starttls mailpit-tls autobahn-client autobahn-server otel-collector >&2; then
  "${compose[@]}" logs >&2
  echo "test-services: a server did not start" >&2
  exit 2
fi
# What signs the certificate of Pebble itself is in its image. Pebble finds the tests by the name of their domain.
pebble_root=$("${compose[@]}" cp pebble:/test/certs/pebble.minica.pem - | tar -xOf -)
"$root/scripts/test-linux.sh" "$@" --network "name=${project}_default,alias=site.test" -- \
  env PEBBLE_ROOT="$pebble_root" ${CARGO_BUILD_JOBS:+CARGO_BUILD_JOBS="$CARGO_BUILD_JOBS"} \
  cargo test --no-fail-fast --package rt-e2e --features services --test services --test tasks --test leaders --test certificates \
  --test autobahn --test collected --test replicas --test cache
