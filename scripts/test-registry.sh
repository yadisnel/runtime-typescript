#!/usr/bin/env bash
# Runs the tests of the registry of packages, and then the registry as it is deployed: its executable, PostgreSQL and
# the containers that build a package, which `rt publish`, `rt add` and `rt audit` use.
#
#   scripts/test-registry.sh
#
# It builds the toolchain of this commit for Linux in the image of the gates, and `rt` for this machine. It needs
# Docker, cargo, curl, openssl and zstd, and leaves nothing in Docker but the images and the volume of the build.
# CARGO_BUILD_JOBS, when it is set, limits both builds.
# Exit status: 0 when everything passes, 1 when something fails, 2 when a tool is missing.
set -euo pipefail

# The client of Docker for the tests that run in the image, which does not have it.
CLIENT=docker:28-cli
# Where rt-e2e leaves the toolchain that its tests share.
BUILT=/work/target/tmp/toolchain

root=$(cd "$(dirname "$0")/.." && pwd)
for tool in docker cargo curl openssl zstd; do
  command -v "$tool" >/dev/null || { echo "test-registry: $tool is not installed" >&2; exit 2; }
done
work=$(mktemp -d)
trap 'rm -rf "${work:?}"' EXIT

# Both parts of the toolchain say the same version.
RT_COMMIT=$(git -C "$root" rev-parse HEAD)
export RT_COMMIT
jobs=(${CARGO_BUILD_JOBS:+CARGO_BUILD_JOBS="$CARGO_BUILD_JOBS"})

echo "== the toolchain for Linux"
"$root/scripts/test-linux.sh" -- env RT_COMMIT="$RT_COMMIT" ${jobs[@]+"${jobs[@]}"} \
  cargo test --package rt-e2e --test m0_hello
mkdir "$work/linux"
"$root/scripts/test-linux.sh" -- tar --create --directory "$BUILT" bin crates debug lib std sysroot |
  tar -xf - -C "$work/linux"

echo "== the tests of the registry"
docker run --rm --entrypoint cat "$CLIENT" /usr/local/bin/docker > "$work/docker"
chmod +x "$work/docker"
failed=""
"$root/scripts/test-linux.sh" --docker "$work/docker" -- env XDG_CACHE_HOME=/work/target/tmp/registry-cache \
  "$BUILT/bin/rt" test -C registry || failed="its tests"

echo "== rt for this machine"
if [[ $(uname -s) == Linux ]]; then
  rt=$work/linux/bin/rt
else
  cargo build --manifest-path "$root/Cargo.toml" --package rt-cli
  # The rest of the toolchain is the same for every machine that builds for Linux.
  cp -R "$work/linux" "$work/own"
  rt=$work/own/bin/rt
  cp "${CARGO_TARGET_DIR:-$root/target}/debug/rt" "$rt"
fi

echo "== the registry as it is deployed"
"$root/registry/tests/local/run.sh" "$rt" "$work/linux" || failed="${failed:+$failed and }the registry as it is deployed"

[[ -z $failed ]] || { echo "test-registry: FAILED: $failed" >&2; exit 1; }
echo "test-registry: OK"
