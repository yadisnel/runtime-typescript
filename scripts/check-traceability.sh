#!/usr/bin/env bash
# Runs the traceability check of the specifications (scripts/check-traceability.py). Exit status 0 when every
# requirement has tasks and every task cites requirements of its own specification.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -I scripts/check-traceability.py
