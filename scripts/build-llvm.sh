#!/usr/bin/env bash
# Builds the pinned LLVM as static libraries for the release builds of rt (052 FR-008, D-052).
#
#   scripts/build-llvm.sh --check     says whether the pinned LLVM and the one of `rustc` have the same major version
#   scripts/build-llvm.sh <dir>       the same check, then builds LLVM from its release sources and installs its
#                                     headers and static libraries, for X86 and AArch64 only, in <dir>
#
# The sources and the build go in a temporary folder of <dir>, removed at the end. It needs `cmake`, `ninja`, `tar`
# with xz, a C++ compiler and `rustc`. LLVM_BUILD_JOBS limits how many files compile at once.
#
# Exit status: 0 on success, 1 when a step fails or the versions differ, 2 on a usage error or a missing tool.
set -euo pipefail

scripts=$(cd "$(dirname "$0")" && pwd)

usage() {
  sed -n '2,12p' "$0" >&2
  exit 2
}

need() {
  for tool in "$@"; do
    if ! command -v "$tool" >/dev/null 2>&1; then
      echo "build-llvm: \`$tool\` is not installed" >&2
      exit 2
    fi
  done
}

# The bitcode of the runtime comes from `rustc`, so an LLVM of another major version could not read it (052 FR-004).
check_versions() {
  local pinned rust
  # It reads the whole list: with `pipefail`, a list that is cut fails.
  pinned=$("$scripts/fetch-pinned.sh" --list | awk -F '\t' '$1 == "llvm-project" { version = $2 } END { print version }')
  rust=$(rustc -vV | sed -n 's/^LLVM version: //p')
  if [[ -z $pinned || -z $rust || ${pinned%%.*} != "${rust%%.*}" ]]; then
    echo "build-llvm: the pinned LLVM is ${pinned:-unknown} and the one of rustc is ${rust:-unknown}:" \
      "their major versions must be the same" >&2
    exit 1
  fi
  echo "build-llvm: LLVM $pinned, and rustc has $rust" >&2
}

[[ $# -eq 1 ]] || usage
need awk rustc sed
if [[ $1 == --check ]]; then
  check_versions
  exit 0
fi
[[ $1 != -* ]] || usage
need cmake ninja tar
check_versions
mkdir -p "$1"
prefix=$(cd "$1" && pwd)
work=$(mktemp -d "$prefix/.building-XXXXXX")
trap 'rm -rf "$work"' EXIT

archive=$("$scripts/fetch-pinned.sh" llvm-project "$work")
mkdir "$work/source"
tar -xf "$archive" -C "$work/source" --strip-components=1

# Nothing of the machine is linked: no zlib, zstd, libxml2, libedit or libffi, which `rt` would need as well.
options=(
  -DCMAKE_BUILD_TYPE=Release
  -DCMAKE_INSTALL_PREFIX="$prefix"
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON
  -DBUILD_SHARED_LIBS=OFF
  -DLLVM_TARGETS_TO_BUILD="X86;AArch64"
  -DLLVM_ENABLE_PROJECTS=
  -DLLVM_ENABLE_ASSERTIONS=OFF
  -DLLVM_ENABLE_ZLIB=OFF
  -DLLVM_ENABLE_ZSTD=OFF
  -DLLVM_ENABLE_LIBXML2=OFF
  -DLLVM_ENABLE_LIBEDIT=OFF
  -DLLVM_ENABLE_FFI=OFF
  -DLLVM_ENABLE_BINDINGS=OFF
  -DLLVM_BUILD_LLVM_DYLIB=OFF
  -DLLVM_BUILD_TOOLS=OFF
  -DLLVM_INCLUDE_TESTS=OFF
  -DLLVM_INCLUDE_EXAMPLES=OFF
  -DLLVM_INCLUDE_BENCHMARKS=OFF
  -DLLVM_INCLUDE_DOCS=OFF
)
cmake -G Ninja -S "$work/source/llvm" -B "$work/build" "${options[@]}"
cmake --build "$work/build" ${LLVM_BUILD_JOBS:+--parallel "$LLVM_BUILD_JOBS"}
cmake --install "$work/build"
echo "$prefix"
