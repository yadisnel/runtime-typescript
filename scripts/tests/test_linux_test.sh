#!/usr/bin/env bash
# Tests of scripts/test-linux.sh (contract test-linux.md) with a fake `docker` on the PATH that records
# its arguments, so no container starts. Prints one line per failed check and exits 1 if any failed.
set -uo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

fail() {
  echo "test_linux_test: $1" >&2
  failures=$((failures + 1))
}

# A checkout with only what the script reads.
make_checkout() {
  mkdir -p "$1/scripts" "$1/docker"
  cp "$repo/scripts/test-linux.sh" "$repo/scripts/fetch-pinned.sh" "$1/scripts/"
  cp "$repo/docker/dev.Dockerfile" "$repo/docker/seccomp-io-uring.json" "$1/docker/"
}

# A PATH with the tools the script needs and, unless the first argument is "none", a fake docker. The fake logs each
# call to $FAKE_LOG, finds the image when FAKE_IMAGE is set, fails the build when FAKE_BUILD_FAILS is set, and makes
# `docker run` exit with FAKE_EXIT.
make_path() {
  local bin=$work/bin-$1
  mkdir -p "$bin"
  for tool in bash cat cut cksum dirname mkdir printf uname; do
    ln -sf "$(command -v "$tool")" "$bin/$tool"
  done
  if [[ $1 != none ]]; then
    cat > "$bin/docker" <<'FAKE'
#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
case $1 in
  image) [[ -n ${FAKE_IMAGE:-} ]] ;;
  build) [[ -z ${FAKE_BUILD_FAILS:-} ]] ;;
  run) exit "${FAKE_EXIT:-0}" ;;
esac
FAKE
    chmod +x "$bin/docker"
  fi
  echo "$bin"
}

checkout=$work/checkout
make_checkout "$checkout"
with_docker=$(make_path docker)
without_docker=$(make_path none)
export FAKE_LOG=$work/docker.log FAKE_IMAGE=1 SCCACHE_DIR=$work/sccache

# Runs the script of checkout $1 with PATH $2 and the remaining arguments; sets $code and $err.
run() {
  local dir=$1 path=$2
  shift 2
  : > "$FAKE_LOG"
  err=$(PATH=$path "$dir/scripts/test-linux.sh" "$@" 2>&1 >/dev/null)
  code=$?
}

run "$checkout" "$without_docker" -- true
[[ $code -eq 2 && $err == *"docker is not installed"* ]] || fail "missing docker: exit $code, $err"

FAKE_EXIT=7 run "$checkout" "$with_docker" -- sh -c 'exit 7'
[[ $code -eq 7 ]] || fail "the inner exit code is not returned: exit $code"

run "$checkout" "$with_docker" --target linux-arm64 -- true
[[ $code -eq 0 && $err == *"test-linux: linux-arm64"* ]] || fail "arm64 does not print its target: $err"
crc=$(printf '%s' "$checkout" | cksum | cut -d' ' -f1)
log=$(cat "$FAKE_LOG")
[[ $log == *"--platform linux/arm64"* ]] || fail "arm64 does not run on linux/arm64: $log"
[[ $log == *"rt-target-linux-arm64-$crc:/work/target"* ]] || fail "the volume is not per checkout: $log"
[[ $log == *"seccomp="*"seccomp-io-uring.json"* ]] || fail "the io_uring seccomp profile is not applied: $log"
[[ $log == *"-e RT_TARGET=linux-arm64"* ]] || fail "RT_TARGET is not set: $log"

run "$checkout" "$with_docker" --target linux-x64 --no-io-uring -- true
log=$(cat "$FAKE_LOG")
[[ $log == *"--platform linux/amd64"* ]] || fail "x64 does not run on linux/amd64: $log"
[[ $log != *"seccomp="* ]] || fail "--no-io-uring still applies the profile: $log"

[[ $log != *"docker.sock"* ]] || fail "the Docker of the machine is there without --docker: $log"

run "$checkout" "$with_docker" --docker /a/client -- true
log=$(cat "$FAKE_LOG")
[[ $log == *"--network host"*"docker.sock:/var/run/docker.sock"*"/a/client:/usr/local/bin/docker:ro"* ]] ||
  fail "--docker does not give the Docker of the machine: $log"

other=$work/other
make_checkout "$other"
run "$other" "$with_docker" --target linux-arm64 -- true
[[ $(cat "$FAKE_LOG") != *"rt-target-linux-arm64-$crc:"* ]] || fail "two checkouts share a volume"

unset FAKE_IMAGE
run "$checkout" "$with_docker" -- true
[[ $code -eq 0 && $(cat "$FAKE_LOG") == *"build --platform"* ]] || fail "a missing image is not built: exit $code"
FAKE_BUILD_FAILS=1 run "$checkout" "$with_docker" -- true
[[ $code -eq 2 && $err == *"the image failed to build"* ]] || fail "a failed build: exit $code, $err"
export FAKE_IMAGE=1

run "$checkout" "$with_docker" --what -- true
[[ $code -eq 2 ]] || fail "an unknown option exits $code, not 2"
run "$checkout" "$with_docker" --target linux-ppc -- true
[[ $code -eq 2 ]] || fail "an unknown target exits $code, not 2"
run "$checkout" "$with_docker" --target linux-x64
[[ $code -eq 2 ]] || fail "no command exits $code, not 2"

if [[ $failures -gt 0 ]]; then
  exit 1
fi
echo "test_linux_test: ok"
