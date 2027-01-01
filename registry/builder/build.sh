#!/bin/sh
# The reference build of PACKAGE at VERSION with rt TOOLCHAIN: /work/out/ir.tar.zst with the IR that the cache of `rt`
# keeps for it, and its documentation. The tests are in test.sh, so that no code of the package runs before the files of
# this one are taken.
# shellcheck source=registry/builder/common.sh
. /opt/registry/common.sh

# 128 MiB. The registry holds the file in memory while it stores it.
MOST=134217728

# Who asks for the IR says the version of its `rt`, so that of another one helps nobody.
has=$(rt version | cut -d" " -f2)
if [ "$has" != "$TOOLCHAIN" ]; then
  echo "this image has rt $has, and the registry says $TOOLCHAIN in APP_BUILDER_TOOLCHAIN" >&2
  exit 78
fi

open_package > /dev/null

# A package that exports nothing has no documentation, and it is no error.
if rt doc -C "$SPACE/package" --json --out "$SPACE/doc"; then
  rt doc -C "$SPACE/package" --llms --out "$SPACE/doc"
  cp "$SPACE/doc/doc.json" "$SPACE/doc/llms.txt" "$SPACE/doc/llms-full.txt" "$OUT/"
fi

# The IR is that of a program which has the package from the registry, as it will be for everybody. A release build
# compiles the whole program as one and leaves nothing for a package.
mkdir -p "$HOME/user/src"
cd "$HOME/user" || exit 1
printf '[package]\nname = "reference-build"\nversion = "0.0.0"\n\n[dependencies]\n"%s" = "=%s"\n\n[registries]\ndefault = "%s"\n' \
  "$PACKAGE" "$VERSION" "$REGISTRY" > rt.toml
printf 'import "%s";\n' "$PACKAGE" > src/main.ts
# A program that calls only small functions has them in its own code, and nothing in the module of the package. Any other
# one finds the whole module.
rt build
rt build --keep "$PACKAGE"

# A package with a scope has its folder in that of the scope.
kept="$HOME/.cache/rt/deps/$PACKAGE@$VERSION"
if [ ! -d "$kept" ]; then
  echo "the build left no IR of $PACKAGE $VERSION" >&2
  exit 1
fi
# Without what the build notes of its own questions to the registry.
tar --create --directory "$kept" --format=ustar --sort=name --mtime=@0 --owner=0 --group=0 --numeric-owner \
  --exclude=./asked --transform='s,^[.]/,,' . \
  | zstd --quiet -19 -o "$SPACE/ir.tar.zst"
if [ "$(stat --format=%s "$SPACE/ir.tar.zst")" -gt "$MOST" ]; then
  echo "the IR of $PACKAGE $VERSION is larger than 128 MiB" >&2
  exit 1
fi
mv "$SPACE/ir.tar.zst" "$OUT/ir.tar.zst"
