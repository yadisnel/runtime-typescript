# shellcheck shell=sh disable=SC2034
# What the three commands share. The archive is /work/in/package.tar.zst, and REGISTRY is where its dependencies are.
set -eu

ARCHIVE=/work/in/package.tar.zst
OUT=/work/out
SPACE=/work/space

# Opens the archive as the member of a workspace, whose registry is this one whatever the manifest of the package says.
open_package() {
  printf '[workspace]\nmembers = ["package"]\n\n[registries]\ndefault = "%s"\n' "$REGISTRY" > "$SPACE/rt.toml"
  rt unpack "$ARCHIVE" --out "$SPACE/package"
}
