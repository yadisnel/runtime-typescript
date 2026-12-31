#!/bin/sh
# Says whether the registry takes a package: /work/out/manifest.json with what its manifest says, or /work/out/problem.txt
# with the reason. Another end than 0 is a fault of the registry, not of the package. No code of the package runs here.
# shellcheck source=registry/builder/common.sh
. /opt/registry/common.sh

# The end of a command of `rt` for something wrong in what it reads. Any other one is of the machine or of the network.
WRONG=1

# Runs a command whose failure is the reason to refuse the package.
or_refuse() {
  code=0
  "$@" 2> "$SPACE/errors" || code=$?
  [ "$code" -eq 0 ] && return 0
  if [ "$code" -eq "$WRONG" ]; then
    sed 's/^error: //' "$SPACE/errors" > "$OUT/problem.txt"
    exit 0
  fi
  cat "$SPACE/errors" >&2
  exit "$code"
}

unpacked() {
  open_package > "$SPACE/manifest.json"
}

checked() {
  # The diagnostics go where the errors do, so that the person who publishes reads them.
  rt check -C "$SPACE/package" 1>&2
}

or_refuse unpacked
or_refuse checked
mv "$SPACE/manifest.json" "$OUT/manifest.json"
