#!/usr/bin/env bash
# Tests of scripts/build-llvm.sh (052 FR-008) with a fake `fetch-pinned.sh`, `rustc`, `cmake` and `ninja`, so nothing is
# downloaded or compiled. Prints one line per failed check and exits 1 if any failed.
set -uo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

fail() {
  echo "build_llvm_test: $1" >&2
  failures=$((failures + 1))
}

# The script next to a fake fetch-pinned.sh, which gives an archive with the folder of LLVM.
mkdir -p "$work/scripts" "$work/bin" "$work/llvm-project-1/llvm" "$work/llvm-project-1/runtimes"
cp "$repo/scripts/build-llvm.sh" "$work/scripts/"
echo "project(LLVM)" > "$work/llvm-project-1/llvm/CMakeLists.txt"
echo "project(Runtimes)" > "$work/llvm-project-1/runtimes/CMakeLists.txt"
tar -cf "$work/llvm.tar" -C "$work" llvm-project-1
cat > "$work/scripts/fetch-pinned.sh" <<'FAKE'
#!/usr/bin/env bash
if [[ $1 == --list ]]; then
  printf 'node\t24.24.0\tx86_64\tab\thttps://nodejs.org/\n'
  printf 'llvm-project\t22.1.8\tx86_64\tab\thttps://github.com/\n'
  # As many rows as fill a pipe, after the one of LLVM.
  for ((row = 0; row < 3000; row++)); do
    printf 'tool-%s\t1.0.0\tx86_64\tab\thttps://example.com/a/long/enough/address\n' "$row"
  done
  exit 0
fi
[[ $1 == llvm-project ]] || exit 2
cp "$FAKE_ARCHIVE" "$2/llvm.tar"
echo "$2/llvm.tar"
FAKE
cat > "$work/bin/rustc" <<'FAKE'
#!/usr/bin/env bash
printf 'release: 1.98.0\n%s\n' "$FAKE_LLVM"
FAKE
# The fake reads the sources when it configures, and fails when FAKE_FAILS is the first argument.
cat > "$work/bin/cmake" <<'FAKE'
#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
[[ $1 != "${FAKE_FAILS:-}" ]] || exit 7
if [[ $1 == -G ]]; then
  [[ -f $4/CMakeLists.txt ]]
fi
if [[ $1 == --build && " $* " == *" llvm-profdata "* ]]; then
  mkdir -p "$2/bin"
  echo tool > "$2/bin/llvm-profdata"
fi
FAKE
printf '#!/usr/bin/env bash\n' > "$work/bin/ninja"
chmod +x "$work/scripts/fetch-pinned.sh" "$work/bin/"*
export FAKE_ARCHIVE=$work/llvm.tar FAKE_LOG=$work/cmake.log FAKE_LLVM="LLVM version: 22.1.2"

# Runs the script with the arguments; sets $code, $out and $err.
run() {
  : > "$FAKE_LOG"
  out=$(PATH=$work/bin:$PATH "$work/scripts/build-llvm.sh" "$@" 2> "$work/err")
  code=$?
  err=$(cat "$work/err")
}

run
[[ $code -eq 2 && $err == *"scripts/build-llvm.sh <dir>"* ]] || fail "no argument: exit $code, $err"
run --other
[[ $code -eq 2 ]] || fail "an unknown option: exit $code"

run --check
[[ $code -eq 0 && ! -s $FAKE_LOG ]] || fail "the same major version: exit $code, $err"
FAKE_LLVM="LLVM version: 23.1.0" run "$work/other"
[[ $code -eq 1 && $err == *22.1.8*23.1.0* && ! -e $work/other ]] || fail "another major version: exit $code, $err"
FAKE_LLVM="" run --check
[[ $code -eq 1 && $err == *unknown* ]] || fail "a rustc without LLVM: exit $code, $err"

LLVM_BUILD_JOBS=3 run "$work/out"
[[ $code -eq 0 && $out == "$(cd "$work/out" && pwd)" ]] || fail "a build: exit $code, $out, $err"
[[ $(grep -c . "$FAKE_LOG") -eq 4 ]] || fail "it configures, builds twice and installs: $(cat "$FAKE_LOG")"
for option in "-DLLVM_TARGETS_TO_BUILD=X86;AArch64" "-DBUILD_SHARED_LIBS=OFF" "-DCMAKE_INSTALL_PREFIX=$out" "--parallel 3"; do
  grep -qF -- "$option" "$FAKE_LOG" || fail "cmake does not get $option"
done
[[ $(ls -A "$work/out") == bin && -f $work/out/bin/llvm-profdata ]] || fail "a build leaves its temporary folder"

MUSL_HEADERS=$work/none run "$work/musl" x86_64-linux-musl
[[ $code -eq 2 && $err == *"headers of musl"* && ! -e $work/musl ]] || fail "no musl: exit $code, $err"
run "$work/musl" riscv64-linux-musl
[[ $code -eq 2 ]] || fail "a target that rt does not have: exit $code"
mkdir -p "$work/headers"
: > "$work/headers/stdlib.h"
MUSL_HEADERS=$work/headers run "$work/musl" aarch64-linux-musl
[[ $code -eq 0 && -f $work/musl/bin/llvm-profdata ]] || fail "a build over musl: exit $code, $err"
for option in "-DCMAKE_CXX_COMPILER_TARGET=aarch64-linux-musl" "-DLIBCXX_HAS_MUSL_LIBC=ON" "-DLLVM_HOST_TRIPLE=aarch64-linux-musl"; do
  grep -qF -- "$option" "$FAKE_LOG" || fail "cmake does not get $option"
done
rm -r "$work/out/bin"

FAKE_FAILS=--build run "$work/out"
[[ $code -ne 0 && -z $(ls -A "$work/out") ]] || fail "a build that fails: exit $code"
grep -q -- --install "$FAKE_LOG" && fail "a build that fails is installed"

[[ $failures -eq 0 ]] || exit 1
echo "build_llvm_test: OK"
