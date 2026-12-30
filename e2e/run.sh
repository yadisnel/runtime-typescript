#!/usr/bin/env bash
# Runs the system suites in the pinned Linux image, with the services they need (065 FR-004, contract api-e2e.md).
#
#   e2e/run.sh [--target linux-x64|linux-arm64] [--suite cli|examples|lifecycle|security|editors]
#
# A suite is a folder of e2e/, and each .rs file in it is a test of the package rt-e2e, which builds the toolchain it
# drives. Without --suite every suite runs, one after another, and one that fails does not stop the others.
# Exit status: 0 when every suite passes, 1 when one fails, or 2 when the arguments are wrong, a suite has no tests, or
# Docker or a service does not start.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
suites=(cli examples lifecycle security editors)
target=()
chosen=()
while [[ $# -gt 0 ]]; do
  case $1 in
    --target) target=(--target "${2:-}"); shift ;;
    --suite) chosen+=("${2:-}"); shift ;;
    *) echo "e2e: unknown option $1" >&2; exit 2 ;;
  esac
  shift || { echo "e2e: an option has no value" >&2; exit 2; }
done
if [[ ${#chosen[@]} -eq 0 ]]; then
  chosen=("${suites[@]}")
fi

# The folder of a suite.
folder() {
  case $1 in
    lifecycle) echo tests ;;
    cli | examples | security | editors) echo "$1" ;;
    *) return 1 ;;
  esac
}

# The services of e2e/compose.yaml that a suite uses.
services() {
  case $1 in
    examples) echo postgres mailpit ;;
    security) echo postgres mysql mariadb mailpit ;;
  esac
}

for suite in "${chosen[@]}"; do
  if ! folder "$suite" >/dev/null; then
    echo "e2e: unknown suite $suite: use ${suites[*]}" >&2
    exit 2
  fi
  if ! compgen -G "$root/e2e/$(folder "$suite")/*.rs" >/dev/null; then
    echo "e2e: the suite $suite has no tests in e2e/$(folder "$suite")" >&2
    exit 2
  fi
done

if ! command -v docker >/dev/null 2>&1; then
  echo "e2e: docker is not installed" >&2
  exit 2
fi

# Each checkout has its own containers, so two of them can run at once.
project=rt-e2e-$(printf '%s' "$root" | cksum | cut -d' ' -f1)
compose=(docker compose -p "$project" -f "$root/e2e/compose.yaml")
trap '"${compose[@]}" down --volumes >/dev/null 2>&1 || true' EXIT

failed=()
for suite in "${chosen[@]}"; do
  read -ra needed <<< "$(services "$suite")"
  network=()
  if [[ ${#needed[@]} -gt 0 ]]; then
    if ! "${compose[@]}" up --detach --wait "${needed[@]}" >&2; then
      "${compose[@]}" logs "${needed[@]}" >&2
      echo "e2e: a service of the suite $suite did not start" >&2
      exit 2
    fi
    network=(--network "${project}_default")
  fi
  tests=()
  for file in "$root/e2e/$(folder "$suite")"/*.rs; do
    tests+=(--test "$(basename "$file" .rs)")
  done
  echo "e2e: suite $suite" >&2
  # An empty array is an unset variable for the bash of macOS.
  if ! "$root/scripts/test-linux.sh" ${target[@]+"${target[@]}"} ${network[@]+"${network[@]}"} -- \
    cargo test -p rt-e2e --no-fail-fast "${tests[@]}"; then
    failed+=("$suite")
  fi
done
if [[ ${#failed[@]} -gt 0 ]]; then
  echo "e2e: failed: ${failed[*]}" >&2
  exit 1
fi
echo "e2e: every suite passes" >&2
