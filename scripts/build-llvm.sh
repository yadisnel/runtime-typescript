#!/usr/bin/env bash
# Builds the pinned LLVM as static libraries for the release builds of rt (052 FR-008, D-052).
#
#   scripts/build-llvm.sh --check     says whether the pinned LLVM and the one of `rustc` have the same major version
#   scripts/build-llvm.sh <dir> [<triple>]
#                                     the same check, then builds LLVM from its release sources and installs its
#                                     headers and static libraries, for X86 and AArch64 only, and `llvm-profdata` in
#                                     <dir>. With <triple>, x86_64-linux-musl or aarch64-linux-musl, the libraries are
#                                     for an `rt` over musl and <dir> has its C++ library too: the build of `rt` takes
#                                     both with RT_LLVM_DIR=<dir> RT_LLVM_CXX=c++
#
# MUSL_HEADERS is the folder with the headers of musl: that of the package `musl-dev` when nobody says another.
# The sources and the build go in a temporary folder of <dir>, removed at the end. It needs `cmake`, `ninja`, `tar`
# with xz, a C++ compiler and `rustc`. LLVM_BUILD_JOBS limits how many files compile at once.
#
# Exit status: 0 on success, 1 when a step fails or the versions differ, 2 on a usage error or a missing tool.
set -euo pipefail

scripts=$(cd "$(dirname "$0")" && pwd)

usage() {
  sed -n '2,18p' "$0" >&2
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

[[ $# -eq 1 || $# -eq 2 ]] || usage
need awk rustc sed
if [[ $1 == --check ]]; then
  check_versions
  exit 0
fi
[[ $1 != -* ]] || usage
triple=${2:-}
case $triple in
  "" | x86_64-linux-musl | aarch64-linux-musl) ;;
  *) usage ;;
esac
musl=${MUSL_HEADERS:-/usr/include/$triple}
if [[ -n $triple && ! -f $musl/stdlib.h ]]; then
  echo "build-llvm: the headers of musl are not in \`$musl\`" >&2
  exit 2
fi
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
common=(
  -DCMAKE_BUILD_TYPE=Release
  -DCMAKE_POSITION_INDEPENDENT_CODE=ON
  -DLLVM_ENABLE_ASSERTIONS=OFF
  -DLLVM_ENABLE_ZLIB=OFF
  -DLLVM_ENABLE_ZSTD=OFF
  -DLLVM_ENABLE_LIBXML2=OFF
  -DLLVM_ENABLE_LIBEDIT=OFF
  -DLLVM_ENABLE_FFI=OFF
  -DLLVM_ENABLE_BINDINGS=OFF
  -DLLVM_INCLUDE_TESTS=OFF
  -DLLVM_INCLUDE_EXAMPLES=OFF
  -DLLVM_INCLUDE_BENCHMARKS=OFF
  -DLLVM_INCLUDE_DOCS=OFF
)
targets=(-DBUILD_SHARED_LIBS=OFF -DLLVM_BUILD_LLVM_DYLIB=OFF -DLLVM_BUILD_TOOLS=OFF "-DLLVM_TARGETS_TO_BUILD=X86;AArch64")

build() {
  cmake --build "$@" ${LLVM_BUILD_JOBS:+--parallel "$LLVM_BUILD_JOBS"}
}

if [[ -z $triple ]]; then
  cmake -G Ninja -S "$work/source/llvm" -B "$work/build" "${common[@]}" "${targets[@]}" \
    -DCMAKE_INSTALL_PREFIX="$prefix"
  build "$work/build"
  build "$work/build" --target llvm-profdata
  cmake --install "$work/build"
  mkdir -p "$prefix/bin"
  cp "$work/build/bin/llvm-profdata" "$prefix/bin/"
  echo "$prefix"
  exit 0
fi

# The C++ library of the distribution is for glibc, so this one is built for musl by the clang of the same sources, which
# then builds LLVM. `llvm-profdata` is a program apart and needs nothing of the system either.
cmake -G Ninja -S "$work/source/llvm" -B "$work/clang" "${common[@]}" -DLLVM_ENABLE_PROJECTS="clang;lld" \
  "-DLLVM_TARGETS_TO_BUILD=X86;AArch64" -DLLVM_BUILD_STATIC=ON
build "$work/clang" --target clang lld llvm-ar llvm-ranlib llvm-tblgen llvm-min-tblgen llvm-profdata

cross=(
  -DCMAKE_SYSTEM_NAME=Linux
  -DCMAKE_SYSTEM_PROCESSOR="${triple%%-*}"
  -DCMAKE_C_COMPILER="$work/clang/bin/clang"
  -DCMAKE_CXX_COMPILER="$work/clang/bin/clang++"
  -DCMAKE_AR="$work/clang/bin/llvm-ar"
  -DCMAKE_RANLIB="$work/clang/bin/llvm-ranlib"
  -DCMAKE_C_COMPILER_TARGET="$triple"
  -DCMAKE_CXX_COMPILER_TARGET="$triple"
  -DCMAKE_TRY_COMPILE_TARGET_TYPE=STATIC_LIBRARY
)
headers="-isystem $musl"
cmake -G Ninja -S "$work/source/runtimes" -B "$work/cxx" "${common[@]}" "${cross[@]}" \
  -DCMAKE_INSTALL_PREFIX="$prefix" "-DLLVM_ENABLE_RUNTIMES=libcxx;libcxxabi" \
  "-DCMAKE_C_FLAGS=$headers" "-DCMAKE_CXX_FLAGS=$headers" \
  -DLIBCXX_HAS_MUSL_LIBC=ON -DLIBCXX_ENABLE_SHARED=OFF -DLIBCXXABI_ENABLE_SHARED=OFF \
  -DLIBCXX_ENABLE_STATIC_ABI_LIBRARY=ON -DLIBCXXABI_USE_LLVM_UNWINDER=OFF
build "$work/cxx"
cmake --install "$work/cxx"

cmake -G Ninja -S "$work/source/llvm" -B "$work/build" "${common[@]}" "${targets[@]}" "${cross[@]}" \
  -DCMAKE_INSTALL_PREFIX="$prefix" -DLLVM_HOST_TRIPLE="$triple" -DLLVM_NATIVE_TOOL_DIR="$work/clang/bin" \
  "-DCMAKE_C_FLAGS=$headers" "-DCMAKE_CXX_FLAGS=-nostdinc++ -isystem $prefix/include/c++/v1 $headers"
build "$work/build"
cmake --install "$work/build"
mkdir -p "$prefix/bin"
cp "$work/clang/bin/llvm-profdata" "$prefix/bin/"
echo "$prefix"
