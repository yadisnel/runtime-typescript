#!/bin/sh
# Runs the tests of a package, which are code of somebody else. The registry reads only how it ends: 0, another number for a
# test that fails, and 66 for a package whose archive has no tests.
# shellcheck source=registry/builder/common.sh
. /opt/registry/common.sh

NO_TESTS=66

open_package > /dev/null
if [ -z "$(find "$SPACE/package" -name '*.test.ts' -print -quit)" ]; then
  exit "$NO_TESTS"
fi
code=0
rt test -C "$SPACE/package" || code=$?
# So that a test cannot end as a package without tests.
[ "$code" -eq "$NO_TESTS" ] && code=1
exit "$code"
