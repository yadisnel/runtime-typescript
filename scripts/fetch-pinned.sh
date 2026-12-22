#!/usr/bin/env bash
# Downloads a pinned tool and checks its SHA-256 (001 FR-014, contract pinned-tools.md).
#
#   scripts/fetch-pinned.sh --list                 every row: name, version, architecture, SHA-256, URL
#   scripts/fetch-pinned.sh <name> <dir> [arch]    downloads <name> for arch (x86_64 or aarch64, default: this
#                                                  machine) into <dir>, checks its SHA-256 and prints the file path
#
# Exit status: 0 on success, 1 when the download fails or the SHA-256 differs, 2 on a usage error.
set -euo pipefail

# name|version|arch|sha256|url
PINNED=(
  "rustup-init|1.29.0|x86_64|4acc9acc76d5079515b46346a485974457b5a79893cfb01112423c89aeb5aa10|https://static.rust-lang.org/rustup/archive/1.29.0/x86_64-unknown-linux-gnu/rustup-init"
  "rustup-init|1.29.0|aarch64|9732d6c5e2a098d3521fca8145d826ae0aaa067ef2385ead08e6feac88fa5792|https://static.rust-lang.org/rustup/archive/1.29.0/aarch64-unknown-linux-gnu/rustup-init"
  "sccache|0.20.1|x86_64|c9f6c5a3ae84d9da0956b28c357a365827bda33f3383647fc0b67484c74a5ea9|https://github.com/mozilla/sccache/releases/download/v0.20.1/sccache-v0.20.1-x86_64-unknown-linux-musl.tar.gz"
  "sccache|0.20.1|aarch64|505324daad5fcbb1a3cab5d57d26ef42baf4d10b236df7de93a008196f1f2230|https://github.com/mozilla/sccache/releases/download/v0.20.1/sccache-v0.20.1-aarch64-unknown-linux-musl.tar.gz"
  "actionlint|1.7.12|x86_64|8aca8db96f1b94770f1b0d72b6dddcb1ebb8123cb3712530b08cc387b349a3d8|https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_amd64.tar.gz"
  "actionlint|1.7.12|aarch64|325e971b6ba9bfa504672e29be93c24981eeb1c07576d730e9f7c8805afff0c6|https://github.com/rhysd/actionlint/releases/download/v1.7.12/actionlint_1.7.12_linux_arm64.tar.gz"
  "llvm-project|22.1.8|x86_64|922f1817a0df7b1489272d18134ee0087a8b068828f87ac63b9861b1a9965888|https://github.com/llvm/llvm-project/releases/download/llvmorg-22.1.8/llvm-project-22.1.8.src.tar.xz"
  "llvm-project|22.1.8|aarch64|922f1817a0df7b1489272d18134ee0087a8b068828f87ac63b9861b1a9965888|https://github.com/llvm/llvm-project/releases/download/llvmorg-22.1.8/llvm-project-22.1.8.src.tar.xz"
  "typescript|7.0.2|x86_64|7ecad6f67377e831856367ab062ef394f21506a611405bf8ac0ff039348637d3|https://registry.npmjs.org/@typescript/typescript-linux-x64/-/typescript-linux-x64-7.0.2.tgz"
  "typescript|7.0.2|aarch64|c83d931ac9dd7549cde6e71246aa9d6a9812843023df3e277fe3b5dcf41dd0ea|https://registry.npmjs.org/@typescript/typescript-linux-arm64/-/typescript-linux-arm64-7.0.2.tgz"
  "node|24.24.0|x86_64|e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17|https://nodejs.org/dist/v24.24.0/node-v24.24.0-linux-x64.tar.xz"
  "node|24.24.0|aarch64|1d72b6c0f94bed300f455af7a57c373b1b899cf6768c51176b336a200db5de31|https://nodejs.org/dist/v24.24.0/node-v24.24.0-linux-arm64.tar.xz"
  "test262|022c08cbd30ff8936afc56e4dca5862fba8388af|x86_64|52314c6e1953738e36de3e59d51de675a8a25c71d69ce1223919bed5a93307af|https://codeload.github.com/tc39/test262/tar.gz/022c08cbd30ff8936afc56e4dca5862fba8388af"
  "test262|022c08cbd30ff8936afc56e4dca5862fba8388af|aarch64|52314c6e1953738e36de3e59d51de675a8a25c71d69ce1223919bed5a93307af|https://codeload.github.com/tc39/test262/tar.gz/022c08cbd30ff8936afc56e4dca5862fba8388af"
  "typescript-tests|1e4744d68260a7cb91b62b12edc3f6a2187faaf1|x86_64|be1332d444bf5fcd8ed78f36ceefa2885ef0fba104af0bfe083e15336830b07b|https://codeload.github.com/microsoft/TypeScript/tar.gz/1e4744d68260a7cb91b62b12edc3f6a2187faaf1"
  "typescript-tests|1e4744d68260a7cb91b62b12edc3f6a2187faaf1|aarch64|be1332d444bf5fcd8ed78f36ceefa2885ef0fba104af0bfe083e15336830b07b|https://codeload.github.com/microsoft/TypeScript/tar.gz/1e4744d68260a7cb91b62b12edc3f6a2187faaf1"
  "swc|da796772031ea404ba32940a8e03e7b8d12aa43c|x86_64|27f911edbe5f52569bb0d6c8d5ed0b82d90d6f3d9bac224872b70b51292f1e88|https://codeload.github.com/swc-project/swc/tar.gz/da796772031ea404ba32940a8e03e7b8d12aa43c"
  "swc|da796772031ea404ba32940a8e03e7b8d12aa43c|aarch64|27f911edbe5f52569bb0d6c8d5ed0b82d90d6f3d9bac224872b70b51292f1e88|https://codeload.github.com/swc-project/swc/tar.gz/da796772031ea404ba32940a8e03e7b8d12aa43c"
  "ucd|17.0.0|x86_64|2066d1909b2ea93916ce092da1c0ee4808ea3ef8407c94b4f14f5b7eb263d28e|https://www.unicode.org/Public/17.0.0/ucd/UCD.zip"
  "ucd|17.0.0|aarch64|2066d1909b2ea93916ce092da1c0ee4808ea3ef8407c94b4f14f5b7eb263d28e|https://www.unicode.org/Public/17.0.0/ucd/UCD.zip"
  "cldr|48-icu-78.2|x86_64|582968cf174c9498b2046b4f4e7f786def5f18222bd8d98432d7a29399c38c70|https://github.com/unicode-org/icu/releases/download/release-78.2/icu4c-78.2-data.zip"
  "cldr|48-icu-78.2|aarch64|582968cf174c9498b2046b4f4e7f786def5f18222bd8d98432d7a29399c38c70|https://github.com/unicode-org/icu/releases/download/release-78.2/icu4c-78.2-data.zip"
  "cldr-common|48|x86_64|06c7c698d6fd8d67cefac15a0206b0109b00e0ef1636f86f84449fa959561f74|https://www.unicode.org/Public/cldr/48/cldr-common-48.zip"
  "cldr-common|48|aarch64|06c7c698d6fd8d67cefac15a0206b0109b00e0ef1636f86f84449fa959561f74|https://www.unicode.org/Public/cldr/48/cldr-common-48.zip"
  "icu-collationtest|78.2|x86_64|5bb56ba843a54ed559008cc9254009bc0b61261ee183edc1af994626794458d6|https://raw.githubusercontent.com/unicode-org/icu/release-78.2/icu4c/source/test/testdata/collationtest.txt"
  "icu-collationtest|78.2|aarch64|5bb56ba843a54ed559008cc9254009bc0b61261ee183edc1af994626794458d6|https://raw.githubusercontent.com/unicode-org/icu/release-78.2/icu4c/source/test/testdata/collationtest.txt"
)

usage() {
  sed -n '2,9p' "$0" >&2
  exit 2
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

[[ $# -ge 1 ]] || usage
if [[ $1 == "--list" ]]; then
  for row in "${PINNED[@]}"; do
    IFS='|' read -r name version arch sha url <<<"$row"
    printf '%s\t%s\t%s\t%s\t%s\n' "$name" "$version" "$arch" "$sha" "$url"
  done
  exit 0
fi
[[ $# -ge 2 && $# -le 3 ]] || usage
want=$1
dir=$2
arch=${3:-$(uname -m)}
[[ $arch == arm64 ]] && arch=aarch64
for row in "${PINNED[@]}"; do
  IFS='|' read -r name version row_arch sha url <<<"$row"
  [[ $name == "$want" && $row_arch == "$arch" ]] || continue
  mkdir -p "$dir"
  file="$dir/${url##*/}"
  if [[ -f $file && $(sha256_of "$file") == "$sha" ]]; then
    echo "$file"
    exit 0
  fi
  if ! curl -sSfL --retry 3 -o "$file" "$url"; then
    echo "fetch-pinned: download of $name $version failed" >&2
    exit 1
  fi
  got=$(sha256_of "$file")
  if [[ $got != "$sha" ]]; then
    echo "fetch-pinned: $name $version: SHA-256 $got differs from the pinned $sha" >&2
    rm -f "$file"
    exit 1
  fi
  echo "$file"
  exit 0
done
echo "fetch-pinned: no pinned row for $want on $arch" >&2
exit 2
