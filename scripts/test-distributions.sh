#!/usr/bin/env bash
# Installs a toolchain with scripts/install.sh in clean containers of the distributions of 058 SC-001, checks that a
# byte changed in the archive or in the manifest is found, and builds and runs a new project with what was installed.
#
#   scripts/test-distributions.sh [--from <folder>] [--only-install] [<distribution>...]
#
#   --from <folder>    where the archive and its manifest are; `dist/toolchain` by default, from `cargo xtask toolchain`
#   --only-install     does not build a project
#
# The containers have the architecture of the archive. The release key is one made here for the test.
# Exit status: 0 when every distribution passes, 1 when one fails, 2 when an argument or the folder is wrong.
set -euo pipefail

# Each distribution that runs rt, with its image.
DISTRIBUTIONS=(
  "ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f"
  "ubuntu:24.04@sha256:541f4bc68ba6724c7bbf055e3f8e9fd1be134f690a5521a22e7904249ed82f09"
  "debian:12@sha256:b67460dbc208490b4a9bc304fbf64bdbba683ac535343686e2fe5639eeffd9e6"
  "fedora:41@sha256:f1a3fab47bcb3c3ddf3135d5ee7ba8b7b25f2e809a47440936212a3a50957f3d"
  "alpine:3.21@sha256:bc21487101ae47172509130ee1092cc273a831968d64b617776d1f69c81e42ab"
)

root=$(cd "$(dirname "$0")/.." && pwd)
from=$root/dist/toolchain
build=yes
chosen=()

wrong() {
  echo "test-distributions: $1" >&2
  exit 2
}

while [[ $# -gt 0 ]]; do
  case $1 in
    --from) [[ $# -ge 2 ]] || wrong "--from needs a folder"; from=$2; shift ;;
    --only-install) build='' ;;
    -*) wrong "unknown option $1" ;;
    *) chosen+=("$1") ;;
  esac
  shift
done

image_of() {
  local image
  for image in "${DISTRIBUTIONS[@]}"; do
    [[ ${image%@*} != "$1" ]] || { echo "$image"; return; }
  done
  return 1
}

if [[ ${#chosen[@]} -eq 0 ]]; then
  chosen=("${DISTRIBUTIONS[@]%@*}")
fi
for name in "${chosen[@]}"; do
  image_of "$name" >/dev/null || wrong "unknown distribution $name: use ${DISTRIBUTIONS[*]%@*}"
done

[[ -f $from/manifest.json ]] || wrong "$from has no manifest.json: run cargo xtask toolchain on Linux first"
from=$(cd "$from" && pwd)
archive=$(sed -n 's/^    {"name": "\([^"]*\)".*/\1/p' "$from/manifest.json" | head -n 1)
[[ -n $archive && -f $from/$archive ]] || wrong "$from has no archive of its manifest"
case $archive in
  *-linux-x64.tar.zst) platform=linux/amd64 ;;
  *-linux-arm64.tar.zst) platform=linux/arm64 ;;
  *) wrong "the manifest names an archive of no known architecture: $archive" ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# What a release does with the manifest and with the installer, here with a key that lives as long as the test.
openssl genpkey -algorithm ed25519 -out "$work/key.pem"
public=$(openssl pkey -in "$work/key.pem" -pubout -outform DER | openssl base64 -A)
day=$(sed -n 's/^  "date": "\([^"]*\)",$/\1/p' "$from/manifest.json")
sed "s|^KEYS='@KEYS@'\$|KEYS='test $day $day $public'|" "$root/scripts/install.sh" > "$work/install.sh"
sed 's/^  "key": "[^"]*",$/  "key": "test",/' "$from/manifest.json" > "$work/manifest.json"
openssl pkeyutl -sign -inkey "$work/key.pem" -rawin -in "$work/manifest.json" -out "$work/manifest.json.sig"

# What runs in each container, as a person who has just installed the system.
cat > "$work/try.sh" <<'TRY'
set -eu

fail() {
  echo "$1" >&2
  exit 1
}

# A folder with the release, whose archive is a link and not a copy.
release() {
  mkdir "$1"
  cp /test/manifest.json /test/manifest.json.sig "$1/"
  ln -s "/release/$ARCHIVE" "$1/$ARCHIVE"
}

# The installer says what the system lacks and how to install it.
release /tmp/right
said=$(sh /test/install.sh --from /tmp/right 2>&1) && status=0 || status=$?
if [ "$status" = 3 ]; then
  tools=${said##*; run: }
  [ "$tools" != "$said" ] || fail "it does not say what to install: $said"
  echo "$tools"
  sh -c "$tools" >/tmp/tools.log 2>&1 || { cat /tmp/tools.log >&2; exit 1; }
fi
rm -rf "$HOME/.rt"

# Each of these has one byte that is not the one of the release.
release /tmp/archive
rm "/tmp/archive/$ARCHIVE"
cp "/release/$ARCHIVE" "/tmp/archive/$ARCHIVE"
size=$(wc -c < "/release/$ARCHIVE")
printf '\377\000' | dd of="/tmp/archive/$ARCHIVE" bs=1 seek="$((size / 2))" conv=notrunc 2>/dev/null
release /tmp/manifest
sed 's/"sha256": "./"sha256": "g/' /test/manifest.json > /tmp/manifest/manifest.json
release /tmp/signature
printf '\377\000' | dd of=/tmp/signature/manifest.json.sig bs=1 seek=20 conv=notrunc 2>/dev/null
for changed in archive manifest signature; do
  if sh /test/install.sh --from "/tmp/$changed" >/tmp/said 2>&1; then fail "it installs with another $changed"; fi
  grep -q "is not the file of the manifest\|the signature of the manifest is wrong" /tmp/said || fail "$(cat /tmp/said)"
  [ ! -e "$HOME/.rt/bin/rt" ] || fail "it installs something with another $changed"
done
rm -rf /tmp/archive

sh /test/install.sh --from /tmp/right
PATH=$HOME/.rt/bin:$PATH
rt --version
[ -n "$BUILD" ] || exit 0
# Only to ask the new project: Debian and Ubuntu have neither of the two.
command -v curl >/dev/null || command -v wget >/dev/null || apt-get install -qy curl >/dev/null 2>&1

cd /tmp
rt new shop --no-git --quiet
cd shop
rt check --deny-warnings
rt build

ask() {
  if command -v curl >/dev/null; then curl -fsS "$1"; else wget -qO - "$1"; fi
}

# Runs the new project, asks it and stops it.
serves() {
  PORT=8080 ./dist/shop &
  served=$!
  tries=0
  # The first request that is answered says that it listens.
  until ask http://127.0.0.1:8080/health >/tmp/health 2>/dev/null; do
    tries=$((tries + 1))
    [ "$tries" -lt 50 ] || fail "the new project does not listen"
    sleep 0.2
  done
  [ "$(cat /tmp/health)" = '{"ok":true}' ] || fail "the new project answers $(cat /tmp/health)"
  kill "$served"
  wait "$served" || fail "the new project ends with the code $?"
}
serves

# With the C library of the system, where it is glibc: it is linked with what the packages of the system have.
if command -v apt-get >/dev/null; then
  apt-get install -qy libc6-dev >/dev/null 2>&1
elif command -v dnf >/dev/null; then
  dnf install -qy glibc-devel >/dev/null 2>&1
else
  exit 0
fi
rt build --libc gnu
grep -q "libc.so.6" dist/shop || fail "the executable does not need the glibc of the system"
serves
TRY

failed=()
for name in "${chosen[@]}"; do
  echo "== $name, $platform"
  if docker run --rm --init --platform "$platform" --env ARCHIVE="$archive" --env BUILD="$build" \
    --mount "type=bind,source=$from,target=/release,readonly" --mount "type=bind,source=$work,target=/test,readonly" \
    "$(image_of "$name")" sh /test/try.sh; then
    echo "ok: $name"
  else
    failed+=("$name")
  fi
done
if [[ ${#failed[@]} -gt 0 ]]; then
  echo "test-distributions: failed: ${failed[*]}" >&2
  exit 1
fi
