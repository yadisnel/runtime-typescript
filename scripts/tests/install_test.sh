#!/usr/bin/env bash
# Tests of scripts/install.sh with releases made and signed here, and a machine that says to be Linux. Prints one
# line per failed check and exits 1 if any failed.
set -uo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

fail() {
  echo "install_test: $1" >&2
  failures=$((failures + 1))
}

mkdir -p "$work/bin" "$work/releases" "$work/tmp"
cat > "$work/bin/uname" <<'FAKE'
#!/bin/sh
case $1 in
  -s) echo "${FAKE_SYSTEM:-Linux}" ;;
  -m) echo "${FAKE_MACHINE:-x86_64}" ;;
esac
FAKE
chmod +x "$work/bin/uname"

openssl genpkey -algorithm ed25519 -out "$work/key.pem"
openssl genpkey -algorithm ed25519 -out "$work/other.pem"
public=$(openssl pkey -in "$work/key.pem" -pubout -outform DER | openssl base64 -A)
awk -v "keys=old 2020-01-01 2020-12-31 $public\ntest 2026-01-01 2027-12-31 $public" \
  '$0 == "KEYS=\x27@KEYS@\x27" { print "KEYS=\x27" keys "\x27"; next } { print }' "$repo/scripts/install.sh" \
  > "$work/install.sh"

sign() {
  openssl pkeyutl -sign -inkey "$1" -rawin -in "$2" -out "$3"
}

sum_of() {
  openssl dgst -sha256 -r "$1" | cut -d ' ' -f 1
}

# Publishes a version in a folder: <folder> <version> [<key> [<day>]].
publish() {
  local folder=$1 version=$2 key=${3:-test} day=${4:-2026-12-29} name sum
  name="rt-$version-linux-x64.tar.zst"
  mkdir -p "$folder" "$work/files/bin"
  printf '#!/bin/sh\necho "rt %s"\n' "$version" > "$work/files/bin/rt"
  chmod +x "$work/files/bin/rt"
  tar -cf - -C "$work/files" bin/rt | zstd -qf -o "$folder/$name"
  sum=$(sum_of "$folder/$name")
  printf '{\n  "version": "%s",\n  "date": "%s",\n  "key": "%s",\n  "archives": [\n    {"name": "%s", "sha256": "%s"}\n  ]\n}\n' \
    "$version" "$day" "$key" "$name" "$sum" > "$folder/manifest.json"
  sign "$work/key.pem" "$folder/manifest.json" "$folder/manifest.json.sig"
}

# Writes the bill of materials, and the statement of provenance of it and of an archive: <folder> <version> <sum>.
state() {
  local kind=application/vnd.in-toto+json text bill=rt-$2.cdx.json
  echo "{\"bomFormat\": \"CycloneDX\"}" > "$1/$bill"
  text="{\"name\": \"rt-$2-linux-x64.tar.zst\", \"digest\": {\"sha256\": \"$3\"}}"
  text+=", {\"name\": \"$bill\", \"digest\": {\"sha256\": \"$(sum_of "$1/$bill")\"}}"
  text="{\"subject\": [$text]}"
  printf 'DSSEv1 %s %s %s %s' "${#kind}" "$kind" "${#text}" "$text" > "$work/signed"
  sign "$work/key.pem" "$work/signed" "$work/signed.sig"
  printf '{"payloadType": "%s", "payload": "%s", "signatures": [{"keyid": "test", "sig": "%s"}]}\n' "$kind" \
    "$(printf '%s' "$text" | openssl base64 -A)" "$(openssl base64 -A -in "$work/signed.sig")" \
    > "$1/rt-$2.intoto.jsonl"
}

home=$work/home
# Runs the installer with a home, and leaves what it says in $said and its status in $status.
install() {
  mkdir -p "$home"
  said=$(HOME=$home TMPDIR=$work/tmp PATH=$work/bin:$PATH RT_RELEASES=file://$work/releases \
    sh "$work/install.sh" "$@" 2>&1)
  status=$?
}

# What has to fail: <name> <status> <words> [arguments of the installer].
refuses() {
  local name=$1 wanted=$2 words=$3
  shift 3
  home=$work/empty-home
  install "$@"
  [[ $status == "$wanted" && $said == *"$words"* ]] || fail "$name: $status: $said"
  [[ ! -e $home/.rt/bin/rt ]] || fail "$name: it installed something"
  [[ -z $(ls -A "$work/tmp") ]] || fail "$name: it left files in the temporary folder"
  rm -rf "$home"
  home=$work/home
}

releases=$work/releases
for version in 0.1.0 0.2.0 0.3.0-nightly.1; do publish "$releases/download/v$version" "$version"; done
# A channel has the manifest of its last release.
mkdir -p "$releases/latest/download" "$releases/download/nightly"
cp "$releases/download/v0.2.0/"manifest.json* "$releases/latest/download/"
cp "$releases/download/v0.3.0-nightly.1/"manifest.json* "$releases/download/nightly/"

install --version 0.1.0
[[ $status == 0 && $("$home/.rt/bin/rt") == "rt 0.1.0" ]] || fail "a version: $said"
[[ $said == *"export PATH=\"\$HOME/.rt/bin:\$PATH\""* ]] || fail "it does not say how to add rt to PATH: $said"
[[ ! -e $home/.rt/previous ]] || fail "the first installation has a version before it"
install
[[ $status == 0 && $("$home/.rt/bin/rt") == "rt 0.2.0" && $(<"$home/.rt/previous") == 0.1.0 ]] || fail "the last: $said"
install
[[ $status == 0 && $(<"$home/.rt/previous") == 0.1.0 ]] || fail "the same version twice: $said"
install --channel nightly
[[ $status == 0 && $("$home/.rt/bin/rt") == "rt 0.3.0-nightly.1" ]] || fail "the channel nightly: $said"
[[ $(readlink "$home/.rt/bin/rt") == ../0.3.0-nightly.1/bin/rt ]] || fail "the link is not relative"
[[ $(ls -A "$home/.rt") == $'0.1.0\n0.2.0\n0.3.0-nightly.1\nbin\nprevious' ]] || fail "other files: $(ls -A "$home/.rt")"
PATH=$home/.rt/bin:$PATH install
[[ $status == 0 && $said != *PATH* ]] || fail "it talks of a PATH that is right: $said"

# A disk that fails when the new files go to their place leaves those that were there.
mkdir "$work/failing"
printf "#!/bin/sh\ncase \$1 in */.new-*) exit 1 ;; esac\nexec %s \"\$@\"\n" "$(command -v mv)" > "$work/failing/mv"
chmod +x "$work/failing/mv"
PATH=$work/failing:$PATH install
[[ $status != 0 && $("$home/.rt/bin/rt") == "rt 0.2.0" ]] || fail "a disk that fails: $status: $said"
[[ $(ls -A "$home/.rt") == $'0.1.0\n0.2.0\n0.3.0-nightly.1\nbin\nprevious' ]] || fail "it left: $(ls -A "$home/.rt")"

folder=$work/folder
publish "$folder" 0.2.0
home=$work/other-home
install --from "$folder"
[[ $status == 0 && $("$home/.rt/bin/rt") == "rt 0.2.0" ]] || fail "from a folder: $said"
state "$folder" 0.2.0 "$(sum_of "$folder/rt-0.2.0-linux-x64.tar.zst")"
install --from "$folder" --verify-provenance
[[ $status == 0 ]] || fail "the provenance: $said"
home=$work/home
echo "{}" > "$folder/rt-0.2.0.cdx.json"
refuses "another bill of materials" 1 "the provenance is of another bill of materials" --from "$folder" --verify-provenance
cp "$folder/rt-0.2.0-linux-x64.tar.zst" "$folder/rt-0.2.0.cdx.json"
refuses "the archive as the bill of materials" 1 "the provenance is of another bill" --from "$folder" --verify-provenance
rm "$folder/rt-0.2.0.cdx.json"
refuses "a release without a bill of materials" 1 "has no \`rt-0.2.0.cdx.json\`" --from "$folder" --verify-provenance
state "$folder" 0.2.0 "$(printf '0%.0s' {1..64})"
refuses "the provenance of another archive" 1 "the provenance is of another archive" --from "$folder" --verify-provenance
sed 's/"sig": "./"sig": "+/' "$folder/rt-0.2.0.intoto.jsonl" > "$work/bad" && mv "$work/bad" "$folder/rt-0.2.0.intoto.jsonl"
refuses "a provenance with another signature" 1 "the signature of the provenance is wrong" --from "$folder" \
  --verify-provenance

# A release with one byte that is another one, whichever it is: the first, the last and one of each 16.
publish "$folder" 0.2.0
for file in rt-0.2.0-linux-x64.tar.zst manifest.json manifest.json.sig; do
  cp "$folder/$file" "$work/whole"
  size=$(wc -c < "$work/whole")
  for at in $(seq 0 16 $((size - 1))) $((size - 1)); do
    byte=$(od -An -tu1 -j "$at" -N 1 "$work/whole")
    printf %b "\\0$(printf %o $((byte ^ 1)))" | dd of="$folder/$file" bs=1 seek="$at" conv=notrunc 2>/dev/null
    refuses "the byte $at of $file" 1 "install.sh: " --from "$folder"
    cp "$work/whole" "$folder/$file"
  done
done
home=$work/other-home
install --from "$folder"
[[ $status == 0 ]] || fail "the release with its own bytes: $said"
home=$work/home

printf 'x' >> "$folder/rt-0.2.0-linux-x64.tar.zst"
refuses "a changed archive" 1 "is not the file of the manifest" --from "$folder"
publish "$folder" 0.2.0
sign "$work/other.pem" "$folder/manifest.json" "$folder/manifest.json.sig"
refuses "the signature of another key" 1 "the signature of the manifest is wrong" --from "$folder"
publish "$folder" 0.2.0
sed 's/0\.2\.0/0.2.1/g' "$folder/manifest.json" > "$work/bad" && mv "$work/bad" "$folder/manifest.json"
refuses "a changed manifest" 1 "the signature of the manifest is wrong" --from "$folder"
publish "$folder" 0.2.0 unknown
refuses "an unknown key" 1 "a key that this script does not know" --from "$folder"
publish "$folder" 0.2.0 old
refuses "a key out of its days" 1 "the key \`old\` does not sign releases of 2026-12-29" --from "$folder"
publish "$folder" 0.2.0 test today
refuses "a wrong date" 1 "the manifest has a wrong date" --from "$folder"
publish "$folder" 0.2.0
sed 's/"version": "0.2.0"/"version": ".."/' "$folder/manifest.json" > "$work/bad" && mv "$work/bad" "$folder/manifest.json"
sign "$work/key.pem" "$folder/manifest.json" "$folder/manifest.json.sig"
refuses "a version that leaves the folder" 1 "the manifest has a wrong version" --from "$folder"
rm "$folder/manifest.json.sig"
refuses "a folder without a signature" 1 "has no \`manifest.json.sig\`" --from "$folder"

publish "$releases/download/v0.9.0" 0.2.0
refuses "a release with the manifest of another" 1 "the release 0.9.0 has the manifest of 0.2.0" --version 0.9.0
refuses "a version that is not published" 1 "cannot download" --version 0.8.0
FAKE_MACHINE=aarch64 refuses "a machine without an archive" 1 "has nothing for linux-arm64"
FAKE_MACHINE=riscv64 refuses "another processor" 3 "this machine is riscv64"
FAKE_SYSTEM=Darwin refuses "another system" 3 "this system is Darwin"
refuses "an unknown option" 2 "usage:" --other
refuses "an option without its value" 2 "usage:" --version
refuses "an unknown channel" 2 "usage:" --channel beta

# A system with only the tools that a script needs, and the package manager of one of the distributions.
mkdir "$work/few"
for tool in sh sed head tr mktemp rm cat cp mkdir; do ln -s "$(command -v "$tool")" "$work/few/$tool"; done
cp "$work/bin/uname" "$work/few/uname"
lacks() {
  said=$(HOME=$work/none PATH=$work/few "$work/few/sh" "$work/install.sh" 2>&1)
  status=$?
  [[ $status == 3 && $said == *"run: $1"* ]] || fail "a system without tools: $status: $said"
}
lacks "install openssl zstd tar coreutils curl"
for manager in apk dnf apt-get; do printf '#!/bin/sh\n' > "$work/few/$manager"; done
chmod +x "$work/few/"{apk,dnf,apt-get}
lacks "apt-get update && apt-get install -y openssl"
rm "$work/few/apt-get"
lacks "dnf install -y openssl"
rm "$work/few/dnf"
lacks "apk add openssl zstd tar coreutils curl"
for tool in zstd tar sha256sum curl; do printf '#!/bin/sh\n' > "$work/few/$tool"; done
printf '#!/bin/sh\necho "LibreSSL 3.3.6"\n' > "$work/few/openssl"
chmod +x "$work/few/"{zstd,tar,sha256sum,curl,openssl}
said=$(HOME=$work/none PATH=$work/few "$work/few/sh" "$work/install.sh" 2>&1)
[[ $? == 3 && $said == *"this system has LibreSSL 3.3.6"* ]] || fail "another openssl: $said"

# A download that is cut runs nothing: the last line is the one that starts.
head -n -1 "$work/install.sh" > "$work/cut.sh" 2>/dev/null || sed '$d' "$work/install.sh" > "$work/cut.sh"
[[ -z $(HOME=$work/none sh "$work/cut.sh" 2>&1) && ! -e $work/none ]] || fail "a cut download runs"

[[ $failures == 0 ]] || exit 1
echo "install_test: ok"
