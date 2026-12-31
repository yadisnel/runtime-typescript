#!/usr/bin/env bash
# Runs a command in the pinned Linux image of the gates (contract test-linux.md).
#
#   scripts/test-linux.sh [--target linux-x64|linux-arm64] [--no-io-uring] [--network <name>] [--docker <client>] --
#     <command> [args...]
#
# Builds docker/dev.Dockerfile once per content hash (tag rt-dev:<hash>-<arch>), mounts the repository at /work, a
# volume rt-target-<target>-<checkout> at /work/target and the sccache directory at /sccache, and runs the command in
# /work. <checkout> is the CRC of the checkout's path, so each worktree has its own build directory. Without --target
# the image matches this machine. --docker gives the command the Docker of this machine and its network, with that
# executable of the client for Linux.
# Exit status: the command's, or 2 when Docker is missing, the arguments are wrong or the image fails to build.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
target=""
network=""
client=""
seccomp="$root/docker/seccomp-io-uring.json"
while [[ $# -gt 0 ]]; do
  case $1 in
    --target) target=${2:-}; shift 2 ;;
    --no-io-uring) seccomp=""; shift ;;
    --network) network=${2:-}; shift 2 ;;
    --docker) client=${2:-}; shift 2 ;;
    --) shift; break ;;
    *) echo "test-linux: unknown option $1" >&2; exit 2 ;;
  esac
done
if [[ $# -eq 0 ]]; then
  echo "usage: scripts/test-linux.sh [--target linux-x64|linux-arm64] [--no-io-uring] [--network <name>]" \
    "[--docker <client>] -- <command>" >&2
  exit 2
fi

if [[ -z $target ]]; then
  case $(uname -m) in
    x86_64 | amd64) target=linux-x64 ;;
    *) target=linux-arm64 ;;
  esac
fi
case $target in
  linux-x64) platform=linux/amd64 ;;
  linux-arm64) platform=linux/arm64 ;;
  *) echo "test-linux: unknown target $target: use linux-x64 or linux-arm64" >&2; exit 2 ;;
esac

if ! command -v docker >/dev/null 2>&1; then
  echo "test-linux: docker is not installed" >&2
  exit 2
fi

hash=$(cat "$root/docker/dev.Dockerfile" "$root/scripts/fetch-pinned.sh" | cksum | cut -d" " -f1)
image="rt-dev:$hash-${platform#linux/}"
if ! docker image inspect "$image" >/dev/null 2>&1; then
  echo "test-linux: building $image" >&2
  if ! docker build --platform "$platform" -f "$root/docker/dev.Dockerfile" -t "$image" "$root" >&2; then
    echo "test-linux: the image failed to build" >&2
    exit 2
  fi
fi

cache=${SCCACHE_DIR:-$HOME/.cache/rt-sccache}
mkdir -p "$cache"
# /work/target is a Docker volume per target: build output stays on a Linux file system (tests of the engine
# need one that supports fallocate zero-range, which the host's shared folder does not) and the macOS builds in
# the host's target/ are left alone. Each checkout (worktree) has its own volume, so two lanes never share one.
checkout=$(printf '%s' "$root" | cksum | cut -d' ' -f1)
# The profile of the cores needs perf_event_open, which Docker keeps for those with CAP_PERFMON.
options=(--rm --cap-add PERFMON --platform "$platform" -v "$root:/work" -v "rt-target-$target-$checkout:/work/target" -v "$cache:/sccache" -w /work
  -e RT_TARGET="$target")
if [[ -n $seccomp ]]; then
  options+=(--security-opt "seccomp=$seccomp")
fi
if [[ -n $network ]]; then
  options+=(--network "$network")
fi
if [[ -n $client ]]; then
  options+=(--network host -v /var/run/docker.sock:/var/run/docker.sock -v "$client:/usr/local/bin/docker:ro")
fi
echo "test-linux: $target" >&2
exec docker run "${options[@]}" "$image" "$@"
