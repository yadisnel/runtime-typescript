# Contract: pinned tools, corpora and service images

Every outside program, test corpus and service that a task of this repository runs is pinned here once. Tools and
corpora are fetched by `scripts/fetch-pinned.sh` with their SHA-256 into the image of `docker/dev.Dockerfile` (FR-014)
or into `target/pinned/`; services run from `e2e/compose.yaml` with images pinned by digest (065). Each row names the
specifications that use it. A task that needs something missing from this table adds the row in the same change.

## Tools in the development image

| Tool | Used by | Pin |
| --- | --- | --- |
| Rust toolchain 1.98.0 with the musl targets | 001 | `rust-toolchain.toml` and SHA-256 |
| Rust `nightly-2026-08-26` with `miri` and `llvm-tools`, for `cargo xtask miri` and `cargo xtask coverage` only | 001, 002, 010, 011 | toolchain date |
| `sccache`, `shellcheck`, `actionlint` | 001 | release archive, SHA-256 |
| `qemu-user-static` | 001, 002, 013 | Debian package version |
| C and C++ compiler, CMake | 036 (SQLite), 052 (LLVM) | Debian package versions |
| LLVM sources at the major version of `rustc` | 001, 052 | release tarball, SHA-256 |
| Node.js 24 LTS | 003, 007, 014, 019, 020, 023, 042, 057 | release archive, SHA-256 |
| Official TypeScript compiler | 003, 007, 020 | package tarball, SHA-256 |
| Bun | 057 | release archive, SHA-256 |
| Python 3.12 | 001 (specification checks) | Debian package version |
| `gdb`, `lldb` | 017 | Debian package versions |
| `perf` | 017, 053 | Debian package version |
| `wrk`, `h2load` | 002, 014, 033, 057 | source tarball, SHA-256 |
| `h2spec` | 033 | release archive, SHA-256 |
| OpenSSL 3 command-line tool | 032, 046 | Debian package version |
| `redis-benchmark` | 037 | from the Redis image of the services |
| `zdump` | 028 | from the pinned tzdata release |
| Chromium and Firefox for tests | 043, 044, 047, 055, 065, 067, 068 | release archives, SHA-256 |
| Lighthouse and axe-core | 044, 045, 053, 055, 068 | package tarballs, SHA-256; run only by the test harness |
| Mozilla Observatory scanner | 056 | package tarball, SHA-256 |
| VS Code for the extension test | 064 | release archive, SHA-256 |

## Test corpora

| Corpus | Used by | Pin |
| --- | --- | --- |
| test262 | 004, 019, 052 | git commit, SHA-256 of the archive |
| Web Platform Tests | 021 | git commit, SHA-256 of the archive |
| Wycheproof, NIST CAVP | 021, 046 | git commit and release files, SHA-256 |
| JSONTestSuite | 026 | git commit, SHA-256 |
| General Decimal Arithmetic test cases | 022 | release archive, SHA-256 |
| RFC 4648 vectors, msgpack test suite, protobuf conformance | 027 | git commits, SHA-256 |
| Unicode conformance files and UCD, CLDR | 019, 025 | release archives, SHA-256 (`rt-cldrgen`) |
| IANA tzdata | 028 | release archive, SHA-256 (`rt-tzgen`) |
| CCADB root list | 032 | CSV, SHA-256 (`cargo xtask roots`) |
| CommonMark spec tests | 069 | release, SHA-256 |
| html5lib serializer tests | 042 | git commit, SHA-256 |
| Autobahn test suite | 035 | image digest |
| TypeScript conformance tests | 007 | the compiler's git commit, SHA-256 |

## Service images (`e2e/compose.yaml`)

| Service | Used by | Pin |
| --- | --- | --- |
| PostgreSQL 17, MySQL 8.4, MariaDB 11 | 036, 057, 065 | image digest |
| Redis 7, Valkey 8, NATS 2.10 | 030, 037, 044, 066 | image digest |
| MinIO | 051, 065 | image digest |
| Mailpit | 050, 065 | image digest |
| Pebble (ACME test server) | 032 | image digest |
| Dex (OpenID Connect test provider) | 047 | image digest |
| OpenTelemetry Collector | 053 | image digest |
| Error-report receiver speaking the Sentry envelope format | 053 | rt fixture in `e2e/fixtures/`, no image |
