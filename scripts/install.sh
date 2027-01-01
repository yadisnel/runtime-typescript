#!/bin/sh
# Installs rt for the user who runs it, in ~/.rt/<version>/, with a link to the program in ~/.rt/bin/rt.
#
#   curl -fsSL https://github.com/yadisnel/runtime-typescript/releases/latest/download/install.sh | sh
#
#   --version <version>    that version instead of the last one
#   --channel <channel>    `stable` or `nightly`
#   --from <folder>        the archive and the manifest of a folder, without a network
#   --verify-provenance    checks too the bill of materials and the statement of how the archive was built
#
# Nothing is installed unless the manifest is signed with one of the keys below and the archive is the one of the
# manifest. It needs `curl` or `wget`, `openssl` 3, `zstd`, `tar` and `sha256sum`.
#
# Exit status: 0 on success, 1 when the release is not right, 2 on a usage error, 3 when the machine lacks something.
set -eu

RELEASES=${RT_RELEASES:-https://github.com/yadisnel/runtime-typescript/releases}
# The keys of the releases: name, first and last day, and the public key as openssl reads it. `cargo xtask release`
# writes them in the copy that it publishes.
KEYS='@KEYS@'

fail() {
  code=$1
  shift
  echo "install.sh: $*" >&2
  exit "$code"
}

usage() {
  echo "usage: install.sh [--version <version> | --channel stable|nightly] [--from <folder>] [--verify-provenance]" >&2
  exit 2
}

has() {
  command -v "$1" >/dev/null 2>&1
}

# The command that installs the tools of a list on this system.
how_to_install() {
  if has apt-get; then
    echo "apt-get update && apt-get install -y $*"
  elif has dnf; then
    echo "dnf install -y $*"
  elif has apk; then
    echo "apk add $*"
  else
    echo "install $*"
  fi
}

check_tools() {
  set --
  has openssl || set -- "$@" openssl
  has zstd || set -- "$@" zstd
  has tar || set -- "$@" tar
  has sha256sum || set -- "$@" coreutils
  [ -n "$from" ] || has curl || has wget || set -- "$@" curl
  [ $# -eq 0 ] || fail 3 "this system lacks tools that the installation needs; run: $(how_to_install "$@")"
  case $(openssl version) in
    "OpenSSL "[3-9].* | "OpenSSL "[1-9][0-9].*) ;;
    *) fail 3 "the signature is checked with OpenSSL 3 or later, and this system has $(openssl version)" ;;
  esac
}

# Brings a file of the release to the folder of work.
bring() {
  if [ -n "$from" ]; then
    [ -f "$from/$1" ] || fail 1 "\`$from\` has no \`$1\`"
    cp "$from/$1" "$work/$1"
  elif has curl; then
    curl -fsSL --proto-redir '=https' -o "$work/$1" "$place/$1" || fail 1 "cannot download $place/$1"
  else
    wget -q -O "$work/$1" "$place/$1" || fail 1 "cannot download $place/$1"
  fi
}

# The value of a field of the first lines of the manifest.
field() {
  sed -n "s/^  \"$1\": \"\\([^\"]*\\)\",\$/\\1/p" "$work/manifest.json" | head -n 1
}

# Finds the key that the manifest names, which has to sign releases of its day, and leaves it in key.pem.
find_key() {
  name=$(field key)
  date=$(field date)
  found=$(printf '%s\n' "$KEYS" | while read -r key first last public; do
    if [ "$key" = "$name" ]; then echo "$first $last $public"; fi
  done)
  if [ -z "$name" ] || [ -z "$found" ]; then
    fail 1 "the manifest is signed with a key that this script does not know"
  fi
  read -r first last public <<KEY
$found
KEY
  day=$(echo "$date" | tr -d -)
  case $day in
    [0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]) ;;
    *) fail 1 "the manifest has a wrong date" ;;
  esac
  if [ "$day" -lt "$(echo "$first" | tr -d -)" ] || [ "$day" -gt "$(echo "$last" | tr -d -)" ]; then
    fail 1 "the key \`$name\` does not sign releases of $date"
  fi
  printf -- '-----BEGIN PUBLIC KEY-----\n%s\n-----END PUBLIC KEY-----\n' "$public" > "$work/key.pem"
}

# Whether a file has a signature of the key: <file> <signature>.
is_signed() {
  openssl pkeyutl -verify -pubin -inkey "$work/key.pem" -rawin -in "$1" -sigfile "$2" >/dev/null 2>&1
}

# The value of a field of the statement of provenance.
part() {
  sed -n "s/.*\"$1\": *\"\\([^\"]*\\)\".*/\\1/p" "$work/$statement" | head -n 1
}

# Whether the statement has a file with a SHA-256: <file> <sum>.
states() {
  grep -q "\"name\": *\"$1\", *\"digest\": *{\"sha256\": *\"$2\"}" "$work/statement"
}

# The statement of how the release was built is signed with the same key, and has the SHA-256 of the archive and of the
# bill of materials.
check_provenance() {
  statement="rt-$version.intoto.jsonl"
  bring "$statement"
  part payload | openssl base64 -d -A > "$work/statement"
  part sig | openssl base64 -d -A > "$work/statement.sig"
  kind=$(part payloadType)
  size=$(wc -c < "$work/statement" | tr -d ' ')
  { printf 'DSSEv1 %s %s %s ' "${#kind}" "$kind" "$size" && cat "$work/statement"; } > "$work/signed"
  is_signed "$work/signed" "$work/statement.sig" || fail 1 "the signature of the provenance is wrong"
  states "$archive" "$sum" || fail 1 "the provenance is of another archive"
  bill="rt-$version.cdx.json"
  bring "$bill"
  states "$bill" "$(sha256sum "$work/$bill" | cut -d ' ' -f 1)" || fail 1 "the provenance is of another bill of materials"
}

# Puts the files of the archive in their folder, and the link to the program.
put() {
  mkdir -p "$home/bin"
  new="$home/.new-$$"
  mkdir "$new"
  zstd -dcq "$work/$archive" | tar -xf - -C "$new"
  [ -x "$new/bin/rt" ] || fail 1 "the archive has no \`bin/rt\`"
  before=$(readlink "$home/bin/rt" 2>/dev/null || true)
  before=${before#../}
  before=${before%/bin/rt}
  # The version may be here already, and then its files go aside until the new ones are in their place.
  if [ -e "$home/$version" ]; then
    old="$home/.old-$$"
    mv "$home/$version" "$old"
  fi
  mv "$new" "$home/$version"
  ln -s "../$version/bin/rt" "$home/bin/.rt-$$"
  mv -f "$home/bin/.rt-$$" "$home/bin/rt"
  if [ -n "$before" ] && [ "$before" != "$version" ]; then
    echo "$before" > "$home/previous"
  fi
}

# Leaves neither the folder of work nor half a version, and gives back the one that could not be replaced.
clean() {
  rm -rf "$work"
  [ -z "$new" ] || rm -rf "$new"
  if [ -z "$old" ] || [ ! -e "$old" ]; then
    return
  fi
  if [ -e "$home/$version" ]; then
    rm -rf "$old"
  else
    mv "$old" "$home/$version"
  fi
}

read_options() {
  version=''
  channel=stable
  from=''
  provenance=''
  while [ $# -gt 0 ]; do
    case $1 in
      --verify-provenance)
        provenance=yes
        shift
        continue
        ;;
      --version | --channel | --from) [ $# -ge 2 ] || usage ;;
      *) usage ;;
    esac
    case $1 in
      --version) version=$2 ;;
      --channel) channel=$2 ;;
      --from) from=$2 ;;
    esac
    shift 2
  done
  case $channel in stable | nightly) ;; *) usage ;; esac
}

find_host() {
  [ "$(uname -s)" = Linux ] || fail 3 "rt runs on Linux, and this system is $(uname -s)"
  case $(uname -m) in
    x86_64 | amd64) host=linux-x64 ;;
    aarch64 | arm64) host=linux-arm64 ;;
    *) fail 3 "rt runs on x86_64 and arm64, and this machine is $(uname -m)" ;;
  esac
}

# Reads the manifest, once its signature is right: the version, and the archive of this machine with its sum.
read_manifest() {
  bring manifest.json
  bring manifest.json.sig
  find_key
  is_signed "$work/manifest.json" "$work/manifest.json.sig" || fail 1 "the signature of the manifest is wrong"
  found=$(field version)
  case $found in
    '' | *[!0-9A-Za-z.+-]* | .*) fail 1 "the manifest has a wrong version" ;;
  esac
  if [ -n "$version" ] && [ "$version" != "$found" ]; then
    fail 1 "the release $version has the manifest of $found"
  fi
  version=$found
  archive="rt-$version-$host.tar.zst"
  sum=$(sed -n "s/^    {\"name\": \"$archive\", \"sha256\": \"\\([0-9a-f]*\\)\".*/\\1/p" "$work/manifest.json")
  [ -n "$sum" ] || fail 1 "the release $version has nothing for $host"
}

main() {
  read_options "$@"
  find_host
  check_tools
  if [ -n "$version" ]; then
    place=$RELEASES/download/v$version
  elif [ "$channel" = nightly ]; then
    place=$RELEASES/download/nightly
  else
    place=$RELEASES/latest/download
  fi

  umask 022
  home=$HOME/.rt
  new=
  old=
  work=$(mktemp -d)
  trap clean EXIT
  trap 'exit 1' HUP INT TERM

  read_manifest
  # From the place of the version: the one of a channel may have another release by now.
  place=$RELEASES/download/v$version
  bring "$archive"
  echo "$sum  $work/$archive" | sha256sum -c - >/dev/null 2>&1 || fail 1 "\`$archive\` is not the file of the manifest"
  if [ -n "$provenance" ]; then check_provenance; fi
  put

  echo "rt $version is in $home/$version"
  case ":$PATH:" in
    *":$home/bin:"*) ;;
    *) printf 'add it to your PATH, for example in ~/.profile:\n\n  export PATH="%s/.rt/bin:%sPATH"\n' "\$HOME" "\$" ;;
  esac
}

# In a function, so that a download that is cut runs nothing.
main "$@"
