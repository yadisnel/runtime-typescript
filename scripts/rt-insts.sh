#!/usr/bin/env bash
# What `cargo xtask differential` and `cargo xtask strict-suite` need of `rt build` on a machine that is not Linux: `rt check` looks at the
# types, and the executable, with the name that the suites give to the project, is a script that runs the program with the test `insts` of the back end.
#
#   RT_COMPILER=scripts/rt-insts.sh RT_INSTS=<the test insts> RT_TSC=<tsc> RT_NODE=<node> cargo xtask differential ...
#   RT_COMPILER=scripts/rt-insts.sh RT_INSTS=<the test insts> RT_TSC=<tsc> cargo xtask strict-suite ...
#
# RT_INSTS is the executable that `cargo test --no-run -p rtc-codegen-cranelift --test insts` names. RT_CHECK is the `rt`
# that checks, `target/debug/rt` without it.
#
#   scripts/rt-insts.sh build [--jobs <n>] --out <dir> [--release]      from the folder of the project
set -euo pipefail

usage() {
  sed -n '2,12p' "$0" >&2
  exit 2
}

root=$(cd "$(dirname "$0")/.." && pwd)
[[ ${1:-} == build && -n ${RT_INSTS:-} ]] || usage
shift
out='' mode=''
while [[ $# -gt 0 ]]; do
  case $1 in
    --jobs) shift 2 || usage ;;
    --out) out=${2:-}; shift 2 || usage ;;
    --release) mode=$1; shift ;;
    *) usage ;;
  esac
done
[[ -n $out ]] || usage
# `rt` looks for the library beside the folder of its executable, so it runs from a folder that has both. Several of these
# scripts may make it at once.
built=${RT_CHECK:-$root/target/debug/rt}
tools=$root/target/rt-insts
mkdir -p "$tools/bin"
[[ -e $tools/std ]] || ln -sn "$root/std" "$tools/std" 2>/dev/null || [[ -e $tools/std ]]
if [[ ! $tools/bin/rt -ef $built ]]; then
  ln "$built" "$tools/bin/rt.$$"
  mv -f "$tools/bin/rt.$$" "$tools/bin/rt"
  # `mv` leaves both names when they are of the same file, which another script has just put there.
  rm -f "$tools/bin/rt.$$"
fi
"$tools/bin/rt" check >&2
# The types are right in what the back end does not compile.
"$RT_INSTS" --lower "$PWD/src/main.ts" ${mode:+"$mode"} >&2
mkdir -p "$out"
printf '#!/bin/sh\nexec "%s" --print "%s/src/main.ts" %s\n' "$RT_INSTS" "$PWD" "$mode" >"$out/strict"
chmod 755 "$out/strict"
