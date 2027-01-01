#!/usr/bin/env bash
# Runs the system suites in the pinned Linux image (contract api-e2e.md).
#
#   e2e/run.sh [--target linux-x64|linux-arm64] [--suite cli|examples|lifecycle|security|editors]
#
# A suite is a folder of e2e/, and its tests are those that e2e/Cargo.toml has in it, which build the toolchain they
# drive. The tests of `lifecycle` that need databases or other servers run with scripts/test-databases.sh and
# scripts/test-services.sh. Without --suite every suite runs, one after another, and one that fails does not stop the
# others.
# Exit status: 0 when every suite passes, 1 when one fails, or 2 when the arguments are wrong, a suite has no tests, or
# Docker is missing.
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

# The names of the tests of a suite, without those that ask for the features of the scripts with servers.
tests_of() {
  local name="" path="" needs="" line wanted
  wanted=$(folder "$1")
  while IFS= read -r line || [[ -n $line ]]; do
    case $line in
      "["*)
        told
        name="" path="" needs=""
        ;;
      'name = '*) name=$(cut -d'"' -f2 <<< "$line") ;;
      'path = '*) path=$(cut -d'"' -f2 <<< "$line") ;;
      'required-features = '*) needs=$line ;;
    esac
  done < "$root/e2e/Cargo.toml"
  told
}

# Says the test that `tests_of` has just read, when it is of its suite.
told() {
  if [[ $path == "$wanted"/*.rs && -z $needs ]]; then
    echo "$name"
  fi
}

for suite in "${chosen[@]}"; do
  if ! folder "$suite" >/dev/null; then
    echo "e2e: unknown suite $suite: use ${suites[*]}" >&2
    exit 2
  fi
  if [[ -z $(tests_of "$suite") ]]; then
    echo "e2e: the suite $suite has no tests in e2e/$(folder "$suite")" >&2
    exit 2
  fi
done

if ! command -v docker >/dev/null 2>&1; then
  echo "e2e: docker is not installed" >&2
  exit 2
fi

failed=()
for suite in "${chosen[@]}"; do
  tests=()
  for name in $(tests_of "$suite"); do
    tests+=(--test "$name")
  done
  echo "e2e: suite $suite" >&2
  passed=yes
  # An empty array is an unset variable for the bash of macOS.
  if ! "$root/scripts/test-linux.sh" ${target[@]+"${target[@]}"} -- \
    cargo test -p rt-e2e --no-fail-fast "${tests[@]}"; then
    passed=""
  fi
  if [[ $suite == lifecycle ]]; then
    for servers in databases services; do
      "$root/scripts/test-$servers.sh" ${target[@]+"${target[@]}"} || passed=""
    done
  fi
  if [[ -z $passed ]]; then
    failed+=("$suite")
  fi
done
if [[ ${#failed[@]} -gt 0 ]]; then
  echo "e2e: failed: ${failed[*]}" >&2
  exit 1
fi
echo "e2e: every suite passes" >&2
