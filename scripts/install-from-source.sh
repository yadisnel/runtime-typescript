#!/usr/bin/env bash
# Builds rt from this checkout and installs it, for Linux on x86_64 or arm64.
#
#   scripts/install-from-source.sh [<folder>]
#
# The folder is ~/.rt/source without an argument. What it leaves there is what a release has, except the LLVM that
# `rt build --release` needs. Run it again to install the changes of the checkout.
#
# It needs git, a C compiler and rustup, which brings the Rust of rust-toolchain.toml.
# Exit status: 0 when rt is installed, 1 when something does not build, 2 on another system or without rustup.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
folder=${1:-$HOME/.rt/source}

case "$(uname -s)-$(uname -m)" in
  Linux-x86_64) name=linux-x64 triple=x86_64-unknown-linux-musl ;;
  Linux-aarch64) name=linux-arm64 triple=aarch64-unknown-linux-musl ;;
  *)
    echo "install-from-source: rt runs on Linux on x86_64 and arm64; use a container or a virtual machine" >&2
    exit 2
    ;;
esac
command -v rustup >/dev/null || { echo "install-from-source: install rustup first, https://rustup.rs" >&2; exit 2; }

cd "$root"
# The configuration of cargo of this repository compiles through sccache, which only who develops rt needs.
command -v sccache >/dev/null || export RUSTC_WRAPPER=""
rustup target add "$triple" >/dev/null
target=${CARGO_TARGET_DIR:-$root/target}/source
built=$target/$triple/release
mkdir -p "$built"

echo "Building the command line"
cargo build --release --package rt-cli --target-dir "$target"
echo "Building the runtime"
cargo rustc --release --package rt-start --target "$triple" --target-dir "$target" -- \
  "--emit=llvm-bc=$built/librt_runtime.bc"

libraries=$folder/lib/rt/$name-musl
objects=$folder/sysroot/musl-$name/lib
rust=$(rustc --print sysroot)/lib/rustlib/$triple/lib
mkdir -p "$folder/bin" "$libraries" "$objects"
for part in std debug crates; do
  if [[ -d $folder/$part ]]; then
    find "$folder/$part" -mindepth 1 -delete
  fi
  mkdir -p "$folder/$part"
done

install -m 0755 "$target/release/rt" "$folder/bin/rt"
cp -R "$root/std/." "$folder/std/"
cp -R "$root/toolchain/debug/." "$folder/debug/"
# What a Rust crate of a project uses.
for name in rt-native rt-export rt-export-syn; do
  cp -R "$root/crates/$name" "$folder/crates/$name"
done
cp "$root/crates/rt-native/toolchain.toml" "$folder/crates/Cargo.toml"
cp "$built/librt_start.a" "$libraries/librt_runtime.a"
cp "$built/librt_runtime.bc" "$libraries/librt_runtime.bc"
find "$rust" -name 'libprofiler_builtins-*.rlib' -exec cp {} "$libraries/librt_profile.a" \;
for file in rcrt1.o crti.o crtn.o libc.a libunwind.a; do
  cp "$rust/self-contained/$file" "$objects/$file"
done

echo "rt is in $folder/bin/rt. Add it to your path:"
echo "  export PATH=\"$folder/bin:\$PATH\""
