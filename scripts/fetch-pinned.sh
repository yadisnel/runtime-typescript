#!/usr/bin/env bash
# Downloads a pinned tool and checks its SHA-256.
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
  "html5lib-tests|c5495c539ca8a79c3c5107f5f14010bcff9a35d5|x86_64|b900a3c3c4b942498a8d272aebef3c113b81b2f5c4ba36eb0333a642e937f622|https://codeload.github.com/html5lib/html5lib-tests/tar.gz/c5495c539ca8a79c3c5107f5f14010bcff9a35d5"
  "html5lib-tests|c5495c539ca8a79c3c5107f5f14010bcff9a35d5|aarch64|b900a3c3c4b942498a8d272aebef3c113b81b2f5c4ba36eb0333a642e937f622|https://codeload.github.com/html5lib/html5lib-tests/tar.gz/c5495c539ca8a79c3c5107f5f14010bcff9a35d5"
  "typescript-tests|1e4744d68260a7cb91b62b12edc3f6a2187faaf1|x86_64|be1332d444bf5fcd8ed78f36ceefa2885ef0fba104af0bfe083e15336830b07b|https://codeload.github.com/microsoft/TypeScript/tar.gz/1e4744d68260a7cb91b62b12edc3f6a2187faaf1"
  "typescript-tests|1e4744d68260a7cb91b62b12edc3f6a2187faaf1|aarch64|be1332d444bf5fcd8ed78f36ceefa2885ef0fba104af0bfe083e15336830b07b|https://codeload.github.com/microsoft/TypeScript/tar.gz/1e4744d68260a7cb91b62b12edc3f6a2187faaf1"
  "swc|da796772031ea404ba32940a8e03e7b8d12aa43c|x86_64|27f911edbe5f52569bb0d6c8d5ed0b82d90d6f3d9bac224872b70b51292f1e88|https://codeload.github.com/swc-project/swc/tar.gz/da796772031ea404ba32940a8e03e7b8d12aa43c"
  "swc|da796772031ea404ba32940a8e03e7b8d12aa43c|aarch64|27f911edbe5f52569bb0d6c8d5ed0b82d90d6f3d9bac224872b70b51292f1e88|https://codeload.github.com/swc-project/swc/tar.gz/da796772031ea404ba32940a8e03e7b8d12aa43c"
  "ucd|17.0.0|x86_64|2066d1909b2ea93916ce092da1c0ee4808ea3ef8407c94b4f14f5b7eb263d28e|https://www.unicode.org/Public/17.0.0/ucd/UCD.zip"
  "ucd|17.0.0|aarch64|2066d1909b2ea93916ce092da1c0ee4808ea3ef8407c94b4f14f5b7eb263d28e|https://www.unicode.org/Public/17.0.0/ucd/UCD.zip"
  "idna-mapping|17.0.0|x86_64|87f05505dc026fdb2bff16132bdc68a8014675836882a9a2b1844540ad3be382|https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt"
  "idna-mapping|17.0.0|aarch64|87f05505dc026fdb2bff16132bdc68a8014675836882a9a2b1844540ad3be382|https://www.unicode.org/Public/17.0.0/idna/IdnaMappingTable.txt"
  "idna-test|17.0.0|x86_64|beb5d0be20e896189b03209a82fdc34f06351502bbd4b8e2523583fc2954d9cf|https://www.unicode.org/Public/17.0.0/idna/IdnaTestV2.txt"
  "idna-test|17.0.0|aarch64|beb5d0be20e896189b03209a82fdc34f06351502bbd4b8e2523583fc2954d9cf|https://www.unicode.org/Public/17.0.0/idna/IdnaTestV2.txt"
  "cldr|48-icu-78.2|x86_64|582968cf174c9498b2046b4f4e7f786def5f18222bd8d98432d7a29399c38c70|https://github.com/unicode-org/icu/releases/download/release-78.2/icu4c-78.2-data.zip"
  "cldr|48-icu-78.2|aarch64|582968cf174c9498b2046b4f4e7f786def5f18222bd8d98432d7a29399c38c70|https://github.com/unicode-org/icu/releases/download/release-78.2/icu4c-78.2-data.zip"
  "cldr-common|48|x86_64|06c7c698d6fd8d67cefac15a0206b0109b00e0ef1636f86f84449fa959561f74|https://www.unicode.org/Public/cldr/48/cldr-common-48.zip"
  "cldr-common|48|aarch64|06c7c698d6fd8d67cefac15a0206b0109b00e0ef1636f86f84449fa959561f74|https://www.unicode.org/Public/cldr/48/cldr-common-48.zip"
  "icu-collationtest|78.2|x86_64|5bb56ba843a54ed559008cc9254009bc0b61261ee183edc1af994626794458d6|https://raw.githubusercontent.com/unicode-org/icu/release-78.2/icu4c/source/test/testdata/collationtest.txt"
  "icu-collationtest|78.2|aarch64|5bb56ba843a54ed559008cc9254009bc0b61261ee183edc1af994626794458d6|https://raw.githubusercontent.com/unicode-org/icu/release-78.2/icu4c/source/test/testdata/collationtest.txt"
  "ccadb|2026-12-22|x86_64|43be94ffafaf9546df3d1a43eb98787aa6ce2835d422e71a4b9c71c29eeff538|https://ccadb.my.salesforce-sites.com/mozilla/IncludedCACertificateReportPEMCSV"
  "ccadb|2026-12-22|aarch64|43be94ffafaf9546df3d1a43eb98787aa6ce2835d422e71a4b9c71c29eeff538|https://ccadb.my.salesforce-sites.com/mozilla/IncludedCACertificateReportPEMCSV"
  "wycheproof|cb2308fa39a7451e03405ef4796d62dc9924d82d|x86_64|3ed3b67610083bc895eec0468fbf1cebfa12e7a2aa7607f0921187c30ebf8261|https://codeload.github.com/C2SP/wycheproof/tar.gz/cb2308fa39a7451e03405ef4796d62dc9924d82d"
  "wycheproof|cb2308fa39a7451e03405ef4796d62dc9924d82d|aarch64|3ed3b67610083bc895eec0468fbf1cebfa12e7a2aa7607f0921187c30ebf8261|https://codeload.github.com/C2SP/wycheproof/tar.gz/cb2308fa39a7451e03405ef4796d62dc9924d82d"
  "cavp-sha|shabytetestvectors|x86_64|929ef80b7b3418aca026643f6f248815913b60e01741a44bba9e118067f4c9b8|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/shabytetestvectors.zip"
  "cavp-sha|shabytetestvectors|aarch64|929ef80b7b3418aca026643f6f248815913b60e01741a44bba9e118067f4c9b8|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/shabytetestvectors.zip"
  "cavp-hmac|hmactestvectors|x86_64|418c3837d38f249d6668146bd0090db24dd3c02d2e6797e3de33860a387ae4bd|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/hmactestvectors.zip"
  "cavp-hmac|hmactestvectors|aarch64|418c3837d38f249d6668146bd0090db24dd3c02d2e6797e3de33860a387ae4bd|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/hmactestvectors.zip"
  "cavp-gcm|gcmtestvectors|x86_64|f9fc479e134cde2980b3bb7cddbcb567b2cd96fd753835243ed067699f26a023|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/gcmtestvectors.zip"
  "cavp-gcm|gcmtestvectors|aarch64|f9fc479e134cde2980b3bb7cddbcb567b2cd96fd753835243ed067699f26a023|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/mac/gcmtestvectors.zip"
  "cavp-aes-kat|KAT_AES|x86_64|a203b16c9246b2ebae31dee5de21a606be80cf78ceabaca37150236fa098eb60|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/aes/KAT_AES.zip"
  "cavp-aes-kat|KAT_AES|aarch64|a203b16c9246b2ebae31dee5de21a606be80cf78ceabaca37150236fa098eb60|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/aes/KAT_AES.zip"
  "cavp-aes-mmt|aesmmt|x86_64|12d1616f7a713e807714055973f04efc402f46a14e3d81869717c7ace4ecbaf0|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/aes/aesmmt.zip"
  "cavp-aes-mmt|aesmmt|aarch64|12d1616f7a713e807714055973f04efc402f46a14e3d81869717c7ace4ecbaf0|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/aes/aesmmt.zip"
  "cavp-ecdsa|186-4ecdsatestvectors|x86_64|fe47cc92b4cee418236125c9ffbcd9bb01c8c34e74a4ba195d954bcb72824752|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/dss/186-4ecdsatestvectors.zip"
  "cavp-ecdsa|186-4ecdsatestvectors|aarch64|fe47cc92b4cee418236125c9ffbcd9bb01c8c34e74a4ba195d954bcb72824752|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/dss/186-4ecdsatestvectors.zip"
  "cavp-rsa|186-3rsatestvectors|x86_64|8405aeb3572a4f98ed4b1a3ccb3f2f49e725462dd28ec4759d6a15d88855d19c|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/dss/186-3rsatestvectors.zip"
  "cavp-rsa|186-3rsatestvectors|aarch64|8405aeb3572a4f98ed4b1a3ccb3f2f49e725462dd28ec4759d6a15d88855d19c|https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/dss/186-3rsatestvectors.zip"
  "jsontestsuite|1ef36fa01286573e846ac449e8683f8833c5b26a|x86_64|32ab2fb37cc26679dbd9164dbb7053bcef10134643d53cb0cef45de7680dcdcc|https://codeload.github.com/nst/JSONTestSuite/tar.gz/1ef36fa01286573e846ac449e8683f8833c5b26a"
  "jsontestsuite|1ef36fa01286573e846ac449e8683f8833c5b26a|aarch64|32ab2fb37cc26679dbd9164dbb7053bcef10134643d53cb0cef45de7680dcdcc|https://codeload.github.com/nst/JSONTestSuite/tar.gz/1ef36fa01286573e846ac449e8683f8833c5b26a"
  "twitter-json|a5b13babe65c1bba7186b41b43d4cbdc20a5c470|x86_64|30721e496a8d73cfc50658923c34eb2c0fbe15ee6835005e43ee624d8dedf200|https://raw.githubusercontent.com/simdjson/simdjson-data/a5b13babe65c1bba7186b41b43d4cbdc20a5c470/jsonexamples/twitter.json"
  "twitter-json|a5b13babe65c1bba7186b41b43d4cbdc20a5c470|aarch64|30721e496a8d73cfc50658923c34eb2c0fbe15ee6835005e43ee624d8dedf200|https://raw.githubusercontent.com/simdjson/simdjson-data/a5b13babe65c1bba7186b41b43d4cbdc20a5c470/jsonexamples/twitter.json"
  "msgpack-test-suite|e04f6edeaae589c768d6b70fcce80aa786b7800e|x86_64|88d0c5f7bde72802239970540ec4a528a2de48e48f1d26338e792d8fe77f8679|https://codeload.github.com/kawanet/msgpack-test-suite/tar.gz/e04f6edeaae589c768d6b70fcce80aa786b7800e"
  "msgpack-test-suite|e04f6edeaae589c768d6b70fcce80aa786b7800e|aarch64|88d0c5f7bde72802239970540ec4a528a2de48e48f1d26338e792d8fe77f8679|https://codeload.github.com/kawanet/msgpack-test-suite/tar.gz/e04f6edeaae589c768d6b70fcce80aa786b7800e"
  "protobuf-conformance|cd9ea386b0feb3983d4e9ea59bd5c07bd36f8183|x86_64|9c1e23ecba0762c0226a44896d4ea30ceb65c38863d62a475e91c90afc9f6733|https://codeload.github.com/protocolbuffers/protobuf/tar.gz/cd9ea386b0feb3983d4e9ea59bd5c07bd36f8183"
  "protobuf-conformance|cd9ea386b0feb3983d4e9ea59bd5c07bd36f8183|aarch64|9c1e23ecba0762c0226a44896d4ea30ceb65c38863d62a475e91c90afc9f6733|https://codeload.github.com/protocolbuffers/protobuf/tar.gz/cd9ea386b0feb3983d4e9ea59bd5c07bd36f8183"
  # The archive of WPT has the names of the refs of its commit in tools/third_party/attrs/.git_archival.txt, so its
  # SHA-256 changes when a branch or a tag moves. Pin a commit that is no longer the head of `master`.
  "wpt|cd9b3c1510654277cd27fa5ed8ee9637ee0f61a2|x86_64|8f3b66cfa8262dad9a2ac8d093c0b00694018948802f231709665d043789f37f|https://codeload.github.com/web-platform-tests/wpt/tar.gz/cd9b3c1510654277cd27fa5ed8ee9637ee0f61a2"
  "wpt|cd9b3c1510654277cd27fa5ed8ee9637ee0f61a2|aarch64|8f3b66cfa8262dad9a2ac8d093c0b00694018948802f231709665d043789f37f|https://codeload.github.com/web-platform-tests/wpt/tar.gz/cd9b3c1510654277cd27fa5ed8ee9637ee0f61a2"
  "vscode|1.151.1|x86_64|c1deb877948ed2fc6245ed022871e965c75111387ca7a379006008d5386e8255|https://vscode.download.prss.microsoft.com/dbazure/download/stable/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d/code-stable-x64-1797643138.tar.gz"
  "vscode|1.151.1|aarch64|29b3a13fb1e730602330c96406a97a3afb57f95c9ec5d20e9fb59acd4b639404|https://vscode.download.prss.microsoft.com/dbazure/download/stable/5333c1dd678257d8b3d71cbd683e0923ad2d3d0d/code-stable-arm64-1797642897.tar.gz"
  "h2spec|2.6.0|x86_64|157ee0de702e01ad40e752dbf074b366027e550c8e7504f9450da2809e279318|https://github.com/summerwind/h2spec/releases/download/v2.6.0/h2spec_linux_amd64.tar.gz"
  "h2spec|2.6.0|aarch64|157ee0de702e01ad40e752dbf074b366027e550c8e7504f9450da2809e279318|https://github.com/summerwind/h2spec/releases/download/v2.6.0/h2spec_linux_amd64.tar.gz"
  "chromium|159.0.8154.112|x86_64|6b10f4a9d82f26bff4c2ad4884f3ff955245de7cd8c9ec0745eee485fdd2f4eb|https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/linux64/chrome-linux64.zip"
  "chromium|159.0.8154.112|aarch64|e843c235a8544e90d5db31d8113d49b3cffc40e57e3701280791a455c2994b5d|https://storage.googleapis.com/chrome-for-testing-public/159.0.8154.112/linux-arm64/chrome-linux-arm64.zip"
  "firefox|162.0.2|x86_64|3d49013a713e8b3d17782bfc691fc1990f8a29b95c6548b6916b9c7a15106a31|https://releases.mozilla.org/pub/firefox/releases/162.0.2/linux-x86_64/en-US/firefox-162.0.2.tar.xz"
  "firefox|162.0.2|aarch64|de62283e2f965c2e25a55d51e65842b96da354445abaa22417a1eceee81d5dac|https://releases.mozilla.org/pub/firefox/releases/162.0.2/linux-aarch64/en-US/firefox-162.0.2.tar.xz"
  "lighthouse|13.9.1|x86_64|1d3762485e839cc5dea835db5a0b49bb1c1f8e031ea9987f235f1bffdf6af7a3|https://registry.npmjs.org/lighthouse/-/lighthouse-13.9.1.tgz"
  "lighthouse|13.9.1|aarch64|1d3762485e839cc5dea835db5a0b49bb1c1f8e031ea9987f235f1bffdf6af7a3|https://registry.npmjs.org/lighthouse/-/lighthouse-13.9.1.tgz"
  "axe-core|4.14.1|x86_64|e6b0ce02b84d892e2e33e403485e7f3d6c29e2be6df65daf44d89ba564139745|https://registry.npmjs.org/axe-core/-/axe-core-4.14.1.tgz"
  "axe-core|4.14.1|aarch64|e6b0ce02b84d892e2e33e403485e7f3d6c29e2be6df65daf44d89ba564139745|https://registry.npmjs.org/axe-core/-/axe-core-4.14.1.tgz"
  "commonmark-spec|0.31.2|x86_64|d431b29d97b6f73e69d547109cf5081578fac931e72afe95639ebe766c1b2a20|https://spec.commonmark.org/0.31.2/spec.json"
  "commonmark-spec|0.31.2|aarch64|d431b29d97b6f73e69d547109cf5081578fac931e72afe95639ebe766c1b2a20|https://spec.commonmark.org/0.31.2/spec.json"
  "oha|1.17.0|x86_64|85c6eb98066b8c8bd513b2dd96fafd8f9863249ea653606bae1ca2e3a75c43d2|https://github.com/hatoo/oha/releases/download/v1.17.0/oha-linux-amd64"
  "oha|1.17.0|aarch64|0b360c858f6277a5fca691d38adbd2dbc8c344d049ddf1a12fee8a762351ea24|https://github.com/hatoo/oha/releases/download/v1.17.0/oha-linux-arm64"
  "bun|1.5.0|x86_64|a88270d43012c3dd0bf41f1977af753851c383b179c889ae1dba822c43533b8e|https://github.com/oven-sh/bun/releases/download/bun-v1.5.0/bun-linux-x64.zip"
  "bun|1.5.0|aarch64|24f0230bcb70747cf48920197a22ba4e057d67636381a3a764b6a77f7062f159|https://github.com/oven-sh/bun/releases/download/bun-v1.5.0/bun-linux-aarch64.zip"
  "tzdata|2026f|x86_64|01b4a91cec5167ed48c11e8ab78f2048cead78ce94b0cafcad0ae8c5a3044d3d|https://data.iana.org/time-zones/releases/tzdata2026f.tar.gz"
  "tzdata|2026f|aarch64|01b4a91cec5167ed48c11e8ab78f2048cead78ce94b0cafcad0ae8c5a3044d3d|https://data.iana.org/time-zones/releases/tzdata2026f.tar.gz"
  "tzcode|2026f|x86_64|5a18da01393679ef2559214dc687563f7f3d05691f6f58b7fbc0166f3e796cd6|https://data.iana.org/time-zones/releases/tzcode2026f.tar.gz"
  "tzcode|2026f|aarch64|5a18da01393679ef2559214dc687563f7f3d05691f6f58b7fbc0166f3e796cd6|https://data.iana.org/time-zones/releases/tzcode2026f.tar.gz"
  "ajv-dist|8.21.0|x86_64|0c6688233c05095f7d8f05fe12f53e03ca96ecdd104c900f169b8b7282e8f1d5|https://registry.npmjs.org/ajv-dist/-/ajv-dist-8.21.0.tgz"
  "ajv-dist|8.21.0|aarch64|0c6688233c05095f7d8f05fe12f53e03ca96ecdd104c900f169b8b7282e8f1d5|https://registry.npmjs.org/ajv-dist/-/ajv-dist-8.21.0.tgz"
  "ajv-formats|3.0.1|x86_64|f4d6980fd367381fd29199066911e863db8d97496613b6c2c5b91563a150acc5|https://registry.npmjs.org/ajv-formats/-/ajv-formats-3.0.1.tgz"
  "ajv-formats|3.0.1|aarch64|f4d6980fd367381fd29199066911e863db8d97496613b6c2c5b91563a150acc5|https://registry.npmjs.org/ajv-formats/-/ajv-formats-3.0.1.tgz"
  "observatory|1.7.2|x86_64|538d00277f2a6a807d7bf9b22424702b669ddbd47ce6adc92a9b6ea236c73867|https://registry.npmjs.org/@mdn/mdn-http-observatory/-/mdn-http-observatory-1.7.2.tgz"
  "observatory|1.7.2|aarch64|538d00277f2a6a807d7bf9b22424702b669ddbd47ce6adc92a9b6ea236c73867|https://registry.npmjs.org/@mdn/mdn-http-observatory/-/mdn-http-observatory-1.7.2.tgz"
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
  # Several processes may ask for the file at once: each downloads its own and gives it the name when it is whole.
  part=$(mktemp "$file.XXXXXX")
  trap 'rm -f "$part"' EXIT
  if ! curl -sSfL --retry 3 -o "$part" "$url"; then
    echo "fetch-pinned: download of $name $version failed" >&2
    exit 1
  fi
  got=$(sha256_of "$part")
  if [[ $got != "$sha" ]]; then
    echo "fetch-pinned: $name $version: SHA-256 $got differs from the pinned $sha" >&2
    exit 1
  fi
  chmod 644 "$part"
  mv -f "$part" "$file"
  echo "$file"
  exit 0
done
echo "fetch-pinned: no pinned row for $want on $arch" >&2
exit 2
