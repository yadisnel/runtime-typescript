#!/usr/bin/env bash
# Runs the prose check of every document of the repository, in English (scripts/check-prose.py, D-038), after the
# tests of the signs themselves.
set -euo pipefail
cd "$(dirname "$0")/.."
python3 -I scripts/test_prose_signs.py >/dev/null 2>&1 || { echo "scripts/test_prose_signs.py fails" >&2; exit 1; }
exec python3 -I scripts/check-prose.py "$@"
