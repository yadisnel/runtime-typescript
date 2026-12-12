#!/usr/bin/env bash
# Records the reference outputs of rtc-swc (006 research R4): the pinned SWC, with its own lock file and rustc 1.98.0,
# parses every fixture of tests/fixtures and tests/found with tests/data/rt_record.rs, and tests/data/reference.tsv keeps the path,
# the SHA-256 and the length of each output. RUSTFLAGS replaces the nightly-only flags of SWC's .cargo/config.toml, and
# panics unwind instead of aborting, so that an input on which the original panics is named on stderr and skipped (such
# an input belongs in the fuzz regressions, not in tests/found).
# Run it in Linux:
#   scripts/test-linux.sh -- crates/rtc-swc/tests/data/record.sh
set -euo pipefail

root=$(cd "$(dirname "$0")/../../../.." && pwd)
swc=$("$root/scripts/fetch-pinned.sh" swc "$root/target/tools/swc" "$(uname -m)")
cp "$root/crates/rtc-swc/tests/data/rt_record.rs" "$swc/crates/swc_ecma_codegen/examples/rt_record.rs"
out="$root/target/swc-reference"
mkdir -p "$out"
(
  cd "$swc"
  RUSTUP_TOOLCHAIN=1.98.0 RUSTFLAGS="-Cdebuginfo=0" CARGO_PROFILE_RELEASE_PANIC=unwind \
    CARGO_TARGET_DIR="$root/target/swc-build" \
    cargo run --quiet --release --locked -p swc_ecma_codegen --example rt_record -- \
    "$root/crates/rtc-swc/tests" "$out"
)
(
  cd "$out"
  find . -type f -name '*.debug' | LC_ALL=C sort | while read -r file; do
    rel=${file#./}
    printf '%s\t%s\t%s\n' "${rel%.debug}" "$(sha256sum < "$file" | cut -c1-64)" "$(wc -c < "$file" | tr -d ' ')"
  done
) > "$root/crates/rtc-swc/tests/data/reference.tsv"
wc -l < "$root/crates/rtc-swc/tests/data/reference.tsv"
