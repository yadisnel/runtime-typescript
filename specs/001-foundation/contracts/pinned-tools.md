# Contract: pinned tools, corpora and service images

Every outside program, test corpus and service that a task of this repository runs is pinned here once. Tools and
corpora are fetched by `scripts/fetch-pinned.sh` with their SHA-256 into the image of `docker/dev.Dockerfile` (FR-014)
or into `target/pinned/`; services run from `e2e/compose.yaml` with images pinned by digest (065). Each row names the
specifications that use it. A task that needs something missing from this table adds the row in the same change.
A row must be pinned from the moment one of the specifications that use it starts (`cargo xtask check-pinned`).

The last column says where `check-pinned` finds each pin: `fetch:<name>` is a row of `scripts/fetch-pinned.sh` with
a SHA-256 for both architectures; `toolchain:<name>` a `rustup toolchain install` of `docker/dev.Dockerfile`;
`apt:<package>` a package of that file's `apt-get install`, which reads one `snapshot.debian.org` date;
`image:<name>` an image pinned by `@sha256:` in that file or in `e2e/compose.yaml`; `none` needs no pin.

## Tools in the development image

| Tool | Used by | Pin | Key |
| --- | --- | --- | --- |
| Rust toolchain 1.98.0 with the musl targets | 001 | `rust-toolchain.toml` and SHA-256 | `toolchain:1.98.0` |
| Rust `nightly-2026-08-26` with `miri` and `llvm-tools`, for `cargo xtask miri` and `cargo xtask coverage` only | 001, 002, 010, 011 | toolchain date | `toolchain:nightly-2026-08-26` |
| `rustup-init` 1.29.0, `sccache` 0.20.1, `actionlint` 1.7.12 | 001 | release archive, SHA-256 | `fetch:rustup-init`, `fetch:sccache`, `fetch:actionlint` |
| Debian base image `trixie-slim` and the packages `shellcheck`, `qemu-user-static`, the C and C++ compilers with their cross compilers, Python 3 (3.13) with PyYAML for the drivers of the engine tests | 001, 002, 013 | image digest and `snapshot.debian.org` date | `image:debian`, `apt:shellcheck`, `apt:qemu-user-static`, `apt:build-essential`, `apt:gcc-x86-64-linux-gnu`, `apt:gcc-aarch64-linux-gnu`, `apt:python3`, `apt:python3-yaml` |
| CMake | 052 (LLVM) | Debian package, `snapshot.debian.org` date | `apt:cmake` |
| LLVM sources at the major version of `rustc` (22.1.8): `compiler-rt/lib/fuzzer` for `cargo xtask fuzz`, the whole tree for 052 | 001, 052 | release tarball, SHA-256 | `fetch:llvm-project` |
| Node.js 24 LTS | 003, 007, 014, 019, 020, 023, 042, 057 | release archive, SHA-256 | `fetch:node` |
| Official TypeScript compiler 7.0.2 (native packages `@typescript/typescript-linux-x64` and `-linux-arm64`) | 003, 007, 020 | package tarball, SHA-256 | `fetch:typescript` |
| Bun | 057 | release archive, SHA-256 | `fetch:bun` |
| `gdb`, `lldb` | 017 | Debian package versions | `apt:gdb`, `apt:lldb` |
| `perf` | 017, 053 | Debian package version | `apt:linux-perf` |
| `wrk`, `h2load` | 002, 014, 033, 057 | Debian packages, `snapshot.debian.org` date | `apt:wrk`, `apt:nghttp2-client` |
| `h2spec` | 033 | release archive, SHA-256; it exists for x86_64 only, and `qemu-x86_64-static` runs it on arm64 | `fetch:h2spec` |
| OpenSSL 3 command-line tool | 032, 046 | Debian package version | `apt:openssl` |
| `redis-benchmark` | 037 | from the Redis image of the services | `image:redis` |
| `zic` and `zdump` | 028 | source archive of the pinned tzdata release, SHA-256 | `fetch:tzcode` |
| Chromium (Chrome for Testing) and Firefox for tests | 043, 044, 047, 055, 065, 067, 068 | release archives, SHA-256 | `fetch:chromium`, `fetch:firefox` |
| Lighthouse and axe-core | 044, 045, 053, 055, 068 | package tarballs, SHA-256; run only by the test harness | `fetch:lighthouse`, `fetch:axe-core` |
| Mozilla Observatory scanner | 056 | package tarball, SHA-256 | `fetch:observatory` |
| VS Code for the extension test | 064 | release archive, SHA-256 | `fetch:vscode` |

## Test corpora

| Corpus | Used by | Pin | Key |
| --- | --- | --- | --- |
| test262 | 004, 019, 052 | git commit, SHA-256 of the archive | `fetch:test262` |
| The test cases of TypeScript (`tests/cases` of `microsoft/TypeScript` at v7.0.2), from which `rtc-swc` takes the files that reach code SWC's fixtures do not | 006 | git commit, SHA-256 of the archive | `fetch:typescript-tests` |
| SWC at the commit `rtc-swc` imports, whose own output is the reference of the copy | 006 | git commit, SHA-256 of the archive | `fetch:swc` |
| Web Platform Tests | 021 | git commit, SHA-256 of the archive | `fetch:wpt` |
| Wycheproof | 021, 046 | git commit, SHA-256 of the archive | `fetch:wycheproof` |
| NIST CAVP: SHA, HMAC, AES (known answers, several blocks and GCM), ECDSA and RSA | 021, 046 | release files, SHA-256 | `fetch:cavp-sha`, `fetch:cavp-hmac`, `fetch:cavp-gcm`, `fetch:cavp-aes-kat`, `fetch:cavp-aes-mmt`, `fetch:cavp-ecdsa`, `fetch:cavp-rsa` |
| JSONTestSuite | 026 | git commit, SHA-256 | `fetch:jsontestsuite` |
| General Decimal Arithmetic test cases | 022 | release archive, SHA-256 | `fetch:dectest` |
| msgpack test suite, conformance tests of Protocol Buffers v37.1 (`conformance/` of its sources) | 027 | git commits, SHA-256 | `fetch:msgpack-test-suite`, `fetch:protobuf-conformance` |
| Unicode conformance files and UCD, CLDR, the mapping table and the tests of UTS #46 | 019, 021, 025 | release files, SHA-256 (`rt-cldrgen`) | `fetch:ucd`, `fetch:idna-mapping`, `fetch:idna-test`, `fetch:cldr`, `fetch:cldr-common`, `fetch:icu-collationtest` |
| IANA tzdata | 028 | release archive, SHA-256 (`rt-tzgen`) | `fetch:tzdata` |
| CCADB root list | 032 | CSV, SHA-256 (`cargo xtask roots`); the address serves the latest report, so the pinned one is kept in `crates/rt-roots/data/` (D-069) | `fetch:ccadb` |
| CommonMark spec tests | 069 | release, SHA-256 | `fetch:commonmark-spec` |
| html5lib serializer tests | 042 | git commit, SHA-256 | `fetch:html5lib-tests` |
| Autobahn test suite | 035 | image digest | `image:crossbario/autobahn-testsuite` |
| TypeScript conformance tests | 007 | the compiler's git commit, SHA-256 | `fetch:typescript-tests` |

## Service images (`e2e/compose.yaml`)

| Service | Used by | Pin | Key |
| --- | --- | --- | --- |
| PostgreSQL 17, MySQL 8.4, MariaDB 11 | 036, 057, 065 | image digest | `image:postgres`, `image:mysql`, `image:mariadb` |
| Redis 7, Valkey 8, NATS 2.10 | 030, 037, 044, 066 | image digest | `image:redis`, `image:valkey/valkey`, `image:nats` |
| MinIO, from the last image that Bitnami built: its authors archived the project in 2026 and took their own images down | 051, 065 | image digest | `image:bitnamilegacy/minio` |
| Mailpit | 050, 065 | image digest | `image:axllent/mailpit` |
| Pebble (ACME test server) | 032 | image digest | `image:ghcr.io/letsencrypt/pebble` |
| Dex (OpenID Connect test provider) | 047 | image digest | `image:ghcr.io/dexidp/dex` |
| OpenTelemetry Collector | 053 | image digest | `image:otel/opentelemetry-collector` |
| Error-report receiver speaking the Sentry envelope format | 053 | rt fixture in `e2e/fixtures/`, no image | `none` |
