# Origin of the code

This file records every line of code rt did not write from scratch: the copies of Upstream's engine and generic crates,
the copies of the company's common crates. It also records the code imported from reference implementations (D-046). `cargo xtask
check-deps` reads it and fails when a copied or imported file has no row here or `Cargo.lock` lists a package outside the
workspace.

## Copied code

Upstream's engine and its generic crates are copied into rt from one pinned commit, each file with its inventory row.

### The Upstream engine

| Field | Value |
| --- | --- |
| Source repository | `upstream` (local checkout in `../upstream/upstream`) |
| Source path | `crates/upstream-engine` |
| Source commit | `a89358192`; the last change to the engine before it is `14d55667c` of 20-11-2026 |
| Destination | `crates/rt-engine` |
| License | Apache-2.0 AND BSD-2-Clause, with the engine's `NOTICE` and `LICENSE-APACHE` |
| Upstream of the engine | Seastar 25.05.0, Apache-2.0, translated to Rust |
| Decision | D-005 |

The file inventory (source path, destination path, SHA-256 of the copied content, state: `kept`, `adapted`, `new` or
`removed`, and the 002 requirement of each change) is written by `cargo xtask import` in task T001 of 002 and kept
current by `cargo xtask origin --write`, in the generated section "File inventory" at the end of this file.

### The generic crates of Upstream

These crates are copied from the same commit `a89358192`, renamed and registered file by file like the engine (D-046).
Their tests come with them and must pass before any change, as for the engine in 002, and every later fix to them is
recorded in the fix log at the end of this file with whether Upstream has the same defect.

| Source crate | rt crate | Used by |
| --- | --- | --- |
| `upstream-types` | `rt-types` | the runtime and the compiler |
| `upstream-hash` | `rt-hash` | 011, 018, 046 |
| `upstream-crypto` | `rt-crypto` | 021, 032, 046, 047 |
| `upstream-tls` | `rt-tls` | 032, 033, 034, 032 |
| `upstream-x509` | `rt-x509` | 032, 046, 032 |
| `upstream-json` | `rt-json-core` | the toolchain (configuration, records, caches) |
| `upstream-http` | `rt-http-proto` | 033, 034 (HTTP/1.1 parsing, HTTP/2 and HPACK, SSE) |
| `upstream-compress` | `rt-compress` | 033 (copy), 045 (zstd) |
| `upstream-deflate` | `rt-deflate` | 021 (copy), 033, 045 (DEFLATE, zlib, gzip, PNG streams) |
| `upstream-lz4` | `rt-lz4` | 018 (cache entries) |
| `upstream-tz`, `tools/upstream-tzgen` | `rt-tz`, `rt-tzgen` | 028 |
| `upstream-collation` | `rt-collation` | 019, 049 |

The license of these crates is the owner's; they are relicensed MIT with rt (D-015).

### The common crates of the company

Copied from `common-crates` at commit `80a8d6f` (D-046), without their third-party dependencies. The parts that use
`reqwest`, `tokio`, `serde`, `thiserror` or the AWS SDK are rewritten over rt crates, and the tests of each copied
part come with it.

| Source crate | rt crate or use | Used by |
| --- | --- | --- |
| `common-encoding` | `rt-encoding-core` | 027 |
| `common-random` | `rt-random` | 021, 046 |
| `common-cron` | `rt-cron` | 044 |
| `common-otp` | `std/auth/totp.ts` over `rt-crypto` | 047 |
| `common-jwt` | JWT logic of `std/auth/jwt.ts` | 047 |
| `common-oidc` | OIDC logic of `std/auth/oauth.ts` | 047 |
| `common-password` | parameter handling of `password.hash` (Argon2id itself is written from RFC 9106) | 047 |
| `common-images` | limits and scaling of `rt-image` | 045, 051 |
| `common-safeurl` | public-address checks of the HTTP client and webhooks | 034 |
| `common-mail` | MIME and template encoding of `rt-mail` | 050 |

## Imported code

Code of reference implementations that neither Upstream nor the common crates have (D-046, D-051). Each import has a
pinned commit, its license files kept in the crate, its tests brought first, and a file inventory written by
`cargo xtask origin --write` when the import task runs.

| Original | rt crate | License | Used by |
| --- | --- | --- | --- |
| SWC: `swc_ecma_parser`, `swc_ecma_ast`, `swc_ecma_visit`, `swc_ecma_codegen`, `swc_ecma_minifier`, `swc_common` | `rtc-swc` | Apache-2.0 | 006, 043, 063 |
| Cranelift: `cranelift-codegen`, `-frontend`, `-module`, `-object`, with `regalloc2` and `target-lexicon` | `rtc-cranelift` | Apache-2.0 WITH LLVM-exception | 012, 015, 052 |
| `gimli`, `object` | `rt-dwarf`, `rt-object` | MIT OR Apache-2.0 | 012, 013, 017 |
| `wild` | `rt-link` | MIT OR Apache-2.0 | 013 |
| `regress` | `rt-regex` | MIT OR Apache-2.0 | 019, 025 |
| `brotli` | `rt-brotli` | BSD-3-Clause AND MIT | 021 (import), 033, 045 |
| `blake3` (portable and SIMD Rust paths) | `rt-blake3` | CC0-1.0 OR Apache-2.0 | 013, 044, 046 |
| `image-webp`, `zune-jpeg` | `rt-image` | MIT OR Apache-2.0 | 045, 051 |
| `rav1e`, `ravif` (no assembly) | `rt-avif` | BSD-2-Clause; BSD-3-Clause | 045, 051 |
| `subsetter`, `ttf-parser`, `rustybuzz` | `rt-font` | MIT OR Apache-2.0; MIT | 045, 068 |
| `resvg`, `usvg`, `tiny-skia` | `rt-raster` | MIT OR Apache-2.0; BSD-3-Clause | 068 |
| `syn`, `quote`, `proc-macro2` | `rt-export-syn` (used only by `rt-export`) | MIT OR Apache-2.0 | 060 |
| SQLite amalgamation | `rt-sqlite` (C source built with the toolchain) | public domain | 036 |
| Mozilla root store (CCADB CSV) | `rt-roots` (data generated by `cargo xtask roots`) | MPL-2.0 data, used unmodified as data | 032 |
| Unicode Character Database and CLDR JSON | `rt-cldr` (data generated by `rt-cldrgen`) | Unicode-3.0 | 019, 025, 049 |
| Docker's default seccomp profile (`moby/profiles` commit `9ee3204f`, `seccomp/default.json`) | `docker/seccomp-io-uring.json` (data, with the io_uring rule added) | Apache-2.0 | 001 |

## External component

LLVM is the one component that is not workspace code (D-052). This table records its version, how its sources are pinned
and how `rt` uses it, so that anyone can rebuild the release back end from the same sources and get the same `rt`.

| Component | Version and pin | License | How rt uses it |
| --- | --- | --- | --- |
| LLVM | 21, release sources pinned by SHA-256 in `scripts/fetch-pinned.sh` | Apache-2.0 WITH LLVM-exception | Built in the toolchain image with the X86 and AArch64 targets, linked statically into `rt`, called through `rtc-llvm-sys` (052) |

## File inventory

<!-- origin:inventory:start -->

Generated by `cargo xtask origin --write`. A `kept` file must keep its SHA-256 (`cargo xtask check-deps`); a change makes it `adapted` with the reason in the last column.

<!-- origin:inventory:end -->

## Fix log

Each fix to copied code has a row in this table with the file and the commit, the defect with its cause, and whether the
defect also exists in the source (`yes`, `no` or `not checked`). The table starts empty and gains a row with every fix
made to a copied file.

| File | Commit | Defect and cause | In the source |
| --- | --- | --- | --- |
