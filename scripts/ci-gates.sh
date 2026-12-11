#!/usr/bin/env bash
# Runs `cargo xtask ci` inside the image of scripts/test-linux.sh and copies the coverage summary out of the
# target/ volume into the repository, where the CI workflow uploads it (001 FR-015). Exit status: the gates'.
set -uo pipefail
cargo xtask ci
status=$?
if [[ -f target/coverage/summary.json ]]; then
  cp target/coverage/summary.json coverage-summary.json
fi
exit "$status"
