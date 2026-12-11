#!/usr/bin/env bash
# Runs the API inventory check (scripts/check-api.py): every public symbol of every API contract has a signature and
# is named by a task of its specification.
set -euo pipefail
cd "$(dirname "$0")/.."
exec python3 -I scripts/check-api.py
