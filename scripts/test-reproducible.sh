#!/usr/bin/env bash
# Builds the toolchain archive of the last commit in two containers, in folders of other names and with nothing built
# before, and compares the two (058 FR-003, SC-002).
#
#   scripts/test-reproducible.sh [linux-x64|linux-arm64]
#
# The host is this machine by default. Both builds take the LLVM of the volume of this checkout, and the first one makes
# it when it is not there: its sources are pinned, and it takes hours.
# Exit status: 0 when the archives are the same, 1 when they differ or one does not build, 2 on a usage error.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
case $(uname -m) in
  x86_64 | amd64) host=linux-x64 ;;
  *) host=linux-arm64 ;;
esac
host=${1:-$host}
if [[ $# -gt 1 || ($host != linux-x64 && $host != linux-arm64) ]]; then
  echo "usage: scripts/test-reproducible.sh [linux-x64|linux-arm64]" >&2
  exit 2
fi

work=$root/dist/reproducible
rm -rf "$work"
mkdir -p "$work"
trap 'rm -rf "$work"' EXIT
# A clone has the commit, whose date goes in the manifest, and none of the files that nobody has committed.
git clone --quiet --depth 1 "file://$root" "$work/source"
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$work/source/Cargo.toml" | head -n 1)

cat > "$work/build.sh" <<'BUILD'
set -euo pipefail
place=$1
mkdir -p "$(dirname "$place")"
cp -r /work/dist/reproducible/source "$place"
cd "$place"
# Nothing comes from a cache, and cargo keeps its files somewhere else each time.
export CARGO_HOME=$place.cargo RUSTC_WRAPPER='' CARGO_BUILD_RUSTC_WRAPPER='' RT_LLVM_DIR=/work/target/llvm/$3
cargo xtask toolchain --version "$2" --host "$3" >&2
cp "dist/toolchain/$3/manifest.json" "/work/dist/reproducible/$4.json"
BUILD

at=0
for place in /one/rt /home/somebody/a-longer-name; do
  at=$((at + 1))
  "$root/scripts/test-linux.sh" --target "$host" -- \
    bash /work/dist/reproducible/build.sh "$place" "$version" "$host" "$at" || exit 1
done
# The manifest has the SHA-256 of the archive and of each of its files, so it says which one differs.
if ! diff "$work/1.json" "$work/2.json"; then
  echo "test-reproducible: the two archives differ" >&2
  exit 1
fi
echo "test-reproducible: the two archives are the same"
