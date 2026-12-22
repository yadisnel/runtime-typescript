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
| `upstream-json` | `rt-json-core` | 006 (JSON modules), the toolchain (configuration, records, caches) |
| `upstream-http` | `rt-http-proto` | 033, 034 (HTTP/1.1 parsing, HTTP/2 and HPACK, SSE) |
| `upstream-compress` | `rt-compress` | 033 (copy), 045 (zstd) |
| `upstream-deflate` | `rt-deflate` | 021 (copy), 033, 045 (DEFLATE, zlib, gzip, PNG streams) |
| `upstream-lz4` | `rt-lz4` | 018 (cache entries) |
| `upstream-tz`, `tools/upstream-tzgen` | `rt-tz`, `rt-tzgen` | 028 |
| `upstream-collation` | `rt-collation` | 019, 049 |
| `upstream-js` (`number.rs`, `bigint.rs`) | `rt-jsnum` | 004, 010 (D-058) |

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
| Cranelift of Wasmtime v52.0.0 (`78604e5c`): `cranelift-codegen`, `-frontend`, `-module`, `-object` and the crates they use, with the versions that commit pins of `regalloc2` (0.15.4), `target-lexicon` (0.13.5) and `rustc-hash` (2.1.1) (D-063) | `rtc-cranelift` | Apache-2.0 WITH LLVM-exception; Apache-2.0 OR MIT for `rustc-hash` | 012, 015, 052 |
| The code generators of the same Cranelift: `cranelift-isle`, `-srcgen`, `-codegen-meta`, `-assembler-x64-meta` (D-063) | `rtc-cranelift-gen` | Apache-2.0 WITH LLVM-exception | 012 |
| `gimli` 0.34.0, `object` 0.40.0: the writers with 012, the readers with 013 (D-063) | `rt-dwarf`, `rt-object` | MIT OR Apache-2.0 | 012, 013, 017 |
| `wild` | `rt-link` | MIT OR Apache-2.0 | 013 |
| `regress` | `rt-regex` | MIT OR Apache-2.0 | 019, 025 |
| `brotli` | `rt-brotli` | BSD-3-Clause AND MIT | 021 (import), 033, 045 |
| `blake3`: the reference implementation and the test vectors of `BLAKE3-team/BLAKE3` at 1.8.9 (`3d2992d4`); the portable and SIMD Rust paths with 046 (D-060) | `rt-blake3` | CC0-1.0 OR Apache-2.0 | 006, 013, 044, 046 |
| `toml_parser` 1.1.6 of `toml-rs/toml` (`9270d2e7`), with the test suite of TOML 1.1 of `toml-lang/toml-test` (`96fd0884`) in `tests/toml-test/` | `rt-toml` | MIT OR Apache-2.0; MIT | 040, 059, 016 |
| `image-webp`, `zune-jpeg` | `rt-image` | MIT OR Apache-2.0 | 045, 051 |
| `rav1e`, `ravif` (no assembly) | `rt-avif` | BSD-2-Clause; BSD-3-Clause | 045, 051 |
| `subsetter`, `ttf-parser`, `rustybuzz` | `rt-font` | MIT OR Apache-2.0; MIT | 045, 068 |
| `resvg`, `usvg`, `tiny-skia` | `rt-raster` | MIT OR Apache-2.0; BSD-3-Clause | 068 |
| `syn`, `quote`, `proc-macro2` | `rt-export-syn` (used only by `rt-export`) | MIT OR Apache-2.0 | 060 |
| SQLite amalgamation | `rt-sqlite` (C source built with the toolchain) | public domain | 036 |
| Mozilla root store (CCADB CSV) | `rt-roots` (data generated by `cargo xtask roots`) | MPL-2.0 data, used unmodified as data | 032 |
| Unicode Character Database and CLDR JSON | `rt-cldr` (data generated by `rt-cldrgen`) | Unicode-3.0 | 019, 025, 049 |
| test262 at `022c08cb` (the pinned commit of `contracts/pinned-tools.md` of 001): the 282 files that reach code of `rtc-swc` that SWC's fixtures do not, chosen by libFuzzer's merge | `crates/rtc-swc/tests/found/test262/` (fixtures of the reference test, with `tests/data/test262.LICENSE`) | BSD-3-Clause | 006 |
| The test cases of TypeScript (`tests/cases` of `microsoft/TypeScript` at v7.0.2, `1e4744d6`, pinned as `fetch:typescript-tests`): the 176 files that reach code of `rtc-swc` that the other fixtures do not, chosen by libFuzzer's merge | `crates/rtc-swc/tests/found/typescript/` (fixtures of the reference test, with `tests/data/typescript.LICENSE`) | Apache-2.0 | 006 |
| The JavaScript and TypeScript inputs of the other crates' tests of the pinned SWC (`da79677`): the 97 files that reach code of `rtc-swc` that the other fixtures do not, chosen by libFuzzer's merge | `crates/rtc-swc/tests/found/swc/` (fixtures of the reference test, under the crate's `LICENSE`) | Apache-2.0 | 006 |
| The 500 most downloaded npm packages (`wooorm/npm-high-impact` commit `caacc114`, the first 500 names of `lib/top-download.js`) | `crates/rtc-resolve/data/npm-top.txt` (data, with `npm-top.LICENSE`) | MIT | 006 |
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

### `crates/rt-blake3` from `BLAKE3` at `3d2992d`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-blake3/Cargo.toml` | — | new | |
| `LICENSE_A2` | `crates/rt-blake3/LICENSE_A2` | `00fcc7a934ddbc9ece2a7cc063ac788e284b703b1d705ccbba72d462aa97921e` | kept | |
| `LICENSE_A2LLVM` | `crates/rt-blake3/LICENSE_A2LLVM` | `a5695f57ea0c221e0e8b7d784ff774c35e88c3d3270353646a925880bb3492cc` | kept | |
| `LICENSE_CC0` | `crates/rt-blake3/LICENSE_CC0` | `a2010f343487d3f7618affe54f789f5487602331c0a8d03f49e9a7c547cf0499` | kept | |
| — | `crates/rt-blake3/NOTICE` | — | new | |
| — | `crates/rt-blake3/rustfmt.toml` | — | new | |
| — | `crates/rt-blake3/src/lib.rs` | — | new | |
| `reference_impl/reference_impl.rs` | `crates/rt-blake3/src/reference_impl.rs` | `6e89a18be72e3c4d838644e1796e04d896cb4a16bd7bb803d4380d7a363fbfd2` | adapted | the doc example names `rt_blake3`; three findings of clippy's default groups fixed: `as_chunks` for `chunks_exact(4)`, `zip` for a loop counter, `Default` for `Hasher` (D-060) |
| `test_vectors/test_vectors.json` | `crates/rt-blake3/tests/test_vectors.json` | `dcb91ea8accc77e6d6e632af7cdc1a99a9f3ae78cf648da595c7d064db32f624` | kept | |
| — | `crates/rt-blake3/tests/vectors.rs` | — | new | |

### `crates/rt-dwarf` from `gimli` at `86df12a`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-dwarf/Cargo.toml` | — | new | |
| `LICENSE-APACHE` | `crates/rt-dwarf/LICENSE-APACHE` | `a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2` | kept | |
| `LICENSE-MIT` | `crates/rt-dwarf/LICENSE-MIT` | `7b63ecd5f1902af1b63729947373683c32745c16a10e8e6292e2e2dcd7e90ae0` | kept | |
| — | `crates/rt-dwarf/NOTICE` | — | new | |
| — | `crates/rt-dwarf/rustfmt.toml` | — | new | |
| `src/arch.rs` | `crates/rt-dwarf/src/arch.rs` | `dc925de521bee3125d9a5d45160ab96bd9545644f5ea45840658473b2fa5f9c1` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/common.rs` | `crates/rt-dwarf/src/common.rs` | `fd82118632761c79cd7e153f1f3c03ed3a00acb3cee190fc7f25c0d9205bf8b2` | kept | |
| `src/constants.rs` | `crates/rt-dwarf/src/constants.rs` | `383d777aa423236fc42af44687962fb80774df0b0232922462d3c6eabf0d39be` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/endianity.rs` | `crates/rt-dwarf/src/endianity.rs` | `98df6ee6bd56ce8dcf0c489e804962872d964a6ace0b22dcd6e4ffaf4353bb3d` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/leb128.rs` | `crates/rt-dwarf/src/leb128.rs` | `29541165b78e43a360fcfb3eb9d52157c115e18be1de1149bf5fa3ede89495c2` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; only the writer, with tests of its own |
| `src/lib.rs` | `crates/rt-dwarf/src/lib.rs` | `d0335f3f525b9955faead0614f854e79672d8aa0e7e9544c3daf8e0dd2389b5a` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; only the modules of the call frame writer |
| `src/write/cfi.rs` | `crates/rt-dwarf/src/write/cfi.rs` | `307a94b006c45835ba3da27ce7b24cd19bb3421bb572c29b51d4ef2e6da621c9` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; a `Vec` in place of `indexmap`; an expression is given as its encoded bytes, and the instruction that computes the CFA with one is left out; tests of the bytes written |
| `src/write/endian_vec.rs` | `crates/rt-dwarf/src/write/endian_vec.rs` | `ab233fac29cd7a50f682abf5c4b43a81726378f98b567d149981581c6fa75c15` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/write/mod.rs` | `crates/rt-dwarf/src/write/mod.rs` | `8a8506573013da73235fb8b3e23b1306e39d5df516faf21f721b4c7659b6b256` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; only the modules of the call frame writer |
| `src/write/relocate.rs` | `crates/rt-dwarf/src/write/relocate.rs` | `a5d6f7f2cd527926a8e5a121c7fe077d45ad8fcec642b01296cd3cfba9bee968` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/write/section.rs` | `crates/rt-dwarf/src/write/section.rs` | `29465871174b6b7b17ee6007e6c68c6a219736b9385d94ab588e5faddf9f93bf` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; only the sections of call frame information |
| `src/write/writer.rs` | `crates/rt-dwarf/src/write/writer.rs` | `f30fec1a5c948804c10b44600d49a57f1d8854bbcc35497d53ad32ae72550d6c` | adapted | the features evaluated with only the writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |

### `crates/rt-engine` from `upstream` at `a89358192`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| `.gitignore` | `crates/rt-engine/.gitignore` | `44c92e3a70ad3307b7056871c2bdb096d8bfa9373f5bf06a79bb6324a20ff2fb` | kept | |
| `Cargo.toml` | `crates/rt-engine/Cargo.toml` | `93e5778b374c4ff8bb1d6b82a15602960cce69c6a1afa66c7515808150dfd2af` | adapted | renamed to `rt-engine`; code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); uses no function that only glibc has, so it links into a static musl executable (002 FR-004) |
| `LICENSE-APACHE` | `crates/rt-engine/LICENSE-APACHE` | `0d542e0c8804e39aa7f37eb00da5a762149dc682d7829451287e11b938e94594` | kept | |
| `NOTICE` | `crates/rt-engine/NOTICE` | `4ea1ffd5b3070da8569d379dce933e800761e5134bcf535a32d123f1e17eac55` | kept | |
| `benches/allocator_perf.rs` | `crates/rt-engine/benches/allocator_perf.rs` | `7e0f60b47582d512f6f790defe251fdaace40d065d520ae3dc91fc9322add6b3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/common/perf_tests.rs` | `crates/rt-engine/benches/common/perf_tests.rs` | `cd6164cd0a5b54717c0149cbf34819d500c27bf48518d80948d559557b390efa` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `benches/container_perf.rs` | `crates/rt-engine/benches/container_perf.rs` | `824edb3df33c2fa376b23005ecf99136c687c820b35e2635eebeb618af9b3ce3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/coroutine_perf.rs` | `crates/rt-engine/benches/coroutine_perf.rs` | `ade017ac37435dda9c41b30e6ee8c2e04bf8fdec5bf855b350b7b440b4978854` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/entry/allocator_perf.rs` | `crates/rt-engine/benches/entry/allocator_perf.rs` | `1174ef40d013518946b55e27589f9d520c725a5c7b7b38798ab6cd0d6e35122b` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/container_perf.rs` | `crates/rt-engine/benches/entry/container_perf.rs` | `67101137720f1909349070be09987a5b22a59414f5d0279a9d4367e8d63e7501` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/coroutine_perf.rs` | `crates/rt-engine/benches/entry/coroutine_perf.rs` | `e5870584cd283158a869fc2950db5d83d1442c9ca2ee852efb8813309d7c5842` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/fair_queue_perf.rs` | `crates/rt-engine/benches/entry/fair_queue_perf.rs` | `b47e80ddd17a58afb1e1b40aed4291d8b12a33486d1384de647fabbd0255d6a3` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/fstream_perf.rs` | `crates/rt-engine/benches/entry/fstream_perf.rs` | `441680b8fb2dc1f84758b3098eca1f92e3da518bddb994847d87db506ec3a0bc` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/future_util_perf.rs` | `crates/rt-engine/benches/entry/future_util_perf.rs` | `b5255b2b367fef030f4e651acd912a9ef997b8ef0b5ada1147fb967076ac2ca3` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/http_client_perf.rs` | `crates/rt-engine/benches/entry/http_client_perf.rs` | `286360265f4d034502cf8247194eb3b387aea2b3ec641a3ce58c0e0a81f7e85a` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/perf_tests_perf.rs` | `crates/rt-engine/benches/entry/perf_tests_perf.rs` | `f6319c18d303a2eb97ea962c88410c469f108280669147692a38c4775467f10a` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/rpc_perf.rs` | `crates/rt-engine/benches/entry/rpc_perf.rs` | `d0b46c408e16a50f28d59699c698e41ec7e78f0b3406de052e21a4b4617f014f` | removed | |
| `benches/entry/shared_token_bucket.rs` | `crates/rt-engine/benches/entry/shared_token_bucket.rs` | `ff2f6576cacf946525893449f653f1963be669f6242aa4e470ab3acb85589e73` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/smp_submit_to_perf.rs` | `crates/rt-engine/benches/entry/smp_submit_to_perf.rs` | `86124c690ba126c52e99334140daff39f9705a94339e3fe7f3c89793146bfa99` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/entry/syscall_handoff_perf.rs` | `crates/rt-engine/benches/entry/syscall_handoff_perf.rs` | `2e224a303e8a5fb2e3aba2359b7d4f029902bcf56fcfd05cfdebda7ac39b3d7f` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `benches/fair_queue_perf.rs` | `crates/rt-engine/benches/fair_queue_perf.rs` | `0bd80dd028716c4bfcd82bc492407aa85ce5a1831160b97fa283812fd2074aeb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/fstream_perf.rs` | `crates/rt-engine/benches/fstream_perf.rs` | `7f945e041c199b97f30e6776ca1360894cf0bb2aeb6ea96395e5e06762d6c7d1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/future_util_perf.rs` | `crates/rt-engine/benches/future_util_perf.rs` | `2f4ce6d294aef32772868f2ea3b2caa90a481ba54230444a98dda067bd1b1886` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/http_client_perf.rs` | `crates/rt-engine/benches/http_client_perf.rs` | `ee4117105e831dee51c1cee063f8db32a052e9bb4d45b61c985d09cf4f5cda2d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/perf_tests_perf.rs` | `crates/rt-engine/benches/perf_tests_perf.rs` | `88513d04723f9f23d1a7769671bba42da1be6d82258c6cc01470d3937253f19a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/rpc_perf.rs` | `crates/rt-engine/benches/rpc_perf.rs` | `6b88f9083443e874534761dc07c88dad17945910d476b7bd04dabe83bf023135` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/shared_token_bucket.rs` | `crates/rt-engine/benches/shared_token_bucket.rs` | `214f20e1370a627e2ecd24e69ce858fa167c82fdc26b67c4388c7856cb9df996` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/smp_submit_to_perf.rs` | `crates/rt-engine/benches/smp_submit_to_perf.rs` | `5fe0d9b8c5b570af03261959044cd3e2a5294ad3c8f5516347ccd86efc0a1301` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/syscall_handoff_perf.rs` | `crates/rt-engine/benches/syscall_handoff_perf.rs` | `73a9768e8d51cf9ea14dc2b195407f4e59aa4198d0c710b3d4350de2f643c53a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `build.rs` | `crates/rt-engine/build.rs` | `ab9b2ab543ea510df359a0e9930856ca17cd5dfce60498ac1e090c88cfe86d68` | adapted | thread stack guard pages on in builds with debug assertions (fix log); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| — | `crates/rt-engine/clippy.toml` | — | new | |
| — | `crates/rt-engine/examples/echo.rs` | — | new | |
| — | `crates/rt-engine/examples/entry/echo.rs` | — | new | |
| `examples/entry/hello_world.rs` | `crates/rt-engine/examples/entry/hello_world.rs` | `013874bdc8423f382716594f9317424ea574d52f399c2fca4a4896a1d47ea28c` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `examples/entry/lz4_compare.rs` | `crates/rt-engine/examples/entry/lz4_compare.rs` | `2cb7cd59a5a02fe0249fa1d9254ea178711641393fd94855b1e8a0d7326bd1f3` | removed | |
| — | `crates/rt-engine/examples/entry/unwind_count.rs` | — | new | |
| `examples/hello_world.rs` | `crates/rt-engine/examples/hello_world.rs` | `73698639bfbfd1d5c659f35184ad48dd683a9c5fc12f04b65a4aff953a3cc70d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056); documentation no longer says the example links C libraries (002 FR-004) |
| `examples/lz4_compare.rs` | `crates/rt-engine/examples/lz4_compare.rs` | `b87e53c12d396a676b30fa68cc90602f437e5c38950c41b71c4e821157462444` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| — | `crates/rt-engine/examples/unwind_count.rs` | — | new | |
| — | `crates/rt-engine/rustfmt.toml` | — | new | |
| `scripts/sanitize/batch.sh` | `crates/rt-engine/scripts/sanitize/batch.sh` | `ea37d16fc2b845c8f79633faefda578a3e2d6e56f0a523c75651e23086d87569` | kept | |
| `scripts/sanitize/inner.sh` | `crates/rt-engine/scripts/sanitize/inner.sh` | `a1687a901717322eee61162d892a2946ba2ffa7ba33984e689a291e5205c3df7` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `scripts/sanitize/lsan.supp` | `crates/rt-engine/scripts/sanitize/lsan.supp` | `0b961317c0677cb8cb86b9440e65d655e92c2e37cd89c49ece7f05e130a0e383` | kept | |
| `scripts/sanitize/miri.sh` | `crates/rt-engine/scripts/sanitize/miri.sh` | `28ef2c9951e364c1426c8be04bf3a44b54c33e6586fc08a9632859a1be880f3f` | kept | |
| `src/engine/core/abort_on_ebadf.rs` | `crates/rt-engine/src/engine/core/abort_on_ebadf.rs` | `8b9c4ccb7996d2e123ac1d5fa51e0614616e7b1d326ab56b943a7fda924a40a1` | kept | |
| `src/engine/core/abort_on_expiry.rs` | `crates/rt-engine/src/engine/core/abort_on_expiry.rs` | `42cbbee366d2e1a4f7e4ec333879ff945a66e744b6c0e2b193bdc6340f08313e` | kept | |
| `src/engine/core/abort_source.rs` | `crates/rt-engine/src/engine/core/abort_source.rs` | `61d1b045677dab2b77d2745c699acebecd98025d365fef4e0f00dec88f7ba76a` | kept | |
| `src/engine/core/abortable_fifo.rs` | `crates/rt-engine/src/engine/core/abortable_fifo.rs` | `9d16d80a4d7f44d862fc9f530ee7e594d117e39b5fd0befebda5905d33ecd310` | kept | |
| `src/engine/core/alien.rs` | `crates/rt-engine/src/engine/core/alien.rs` | `1c30b70f750561f6ac22b59039535f7ca41259cff15da68fbad78fd798582272` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/align.rs` | `crates/rt-engine/src/engine/core/align.rs` | `f0168440c729ef6525db90c26059175e2d41335b58bec7660138b9556538ed91` | kept | |
| `src/engine/core/aligned_buffer.rs` | `crates/rt-engine/src/engine/core/aligned_buffer.rs` | `4073850e879f8d9829121ed72e393b084e6a20a56b03962e356daf165e331ba2` | kept | |
| `src/engine/core/api.rs` | `crates/rt-engine/src/engine/core/api.rs` | `a6f4afb9a0a5a5c022497383f8b4797d245f96ae2397dd0ae555ffe8ee2ffb01` | kept | |
| `src/engine/core/app_template.rs` | `crates/rt-engine/src/engine/core/app_template.rs` | `33ec0e8b0d7301f1c6cca34f7a7f64f08d40dfaea7b4d3b3d3673323e99f3dc4` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/array_map.rs` | `crates/rt-engine/src/engine/core/array_map.rs` | `be2f61a9f0ee46c3001ebcf5bd3c84f85228533fe8bcd7c2170d94da7bf27e6f` | kept | |
| `src/engine/core/bitops.rs` | `crates/rt-engine/src/engine/core/bitops.rs` | `9cc4bcff2228e503f42352fa145ee7cd9f81c857c729ebe5f56e765524f5a13c` | kept | |
| `src/engine/core/bitset_iter.rs` | `crates/rt-engine/src/engine/core/bitset_iter.rs` | `2d2b459716b65468fc776307668fc45e6890d9018216430589072fbb271948b4` | kept | |
| `src/engine/core/byteorder.rs` | `crates/rt-engine/src/engine/core/byteorder.rs` | `0b3ec2af1988e1e78b9fa1766f1ca5c1e2130642c70b7338ae1489d5430bb54e` | kept | |
| `src/engine/core/cacheline.rs` | `crates/rt-engine/src/engine/core/cacheline.rs` | `13c64be833ce2bb0df886c83005223961f91e2929f2dbbc63ffdd39c87b08014` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/cgroup.rs` | `crates/rt-engine/src/engine/core/cgroup.rs` | `18ad74889ab04a590d4a2db5867b697d61be257f72b920093ce2d9486fc2fc47` | kept | |
| `src/engine/core/checked_ptr.rs` | `crates/rt-engine/src/engine/core/checked_ptr.rs` | `8cb3b2475a0d1b165ba7b3fddc0367e79a80150e9fb9fedb24834ac808e4e872` | kept | |
| `src/engine/core/chunked_fifo.rs` | `crates/rt-engine/src/engine/core/chunked_fifo.rs` | `149f50216c8ecfd1e5f085b0fe57ce5e80e987e42f5da164e2c88382194e8410` | kept | |
| `src/engine/core/circular_buffer.rs` | `crates/rt-engine/src/engine/core/circular_buffer.rs` | `4e11d1bd1bc3b35ba622860422e8304670911521719e5497d1cd2eff686f2ff9` | kept | |
| `src/engine/core/circular_buffer_fixed_capacity.rs` | `crates/rt-engine/src/engine/core/circular_buffer_fixed_capacity.rs` | `6774e7d3784146f9628bd9fba765458087f43fdc8fffb93ef2a365b1536c437d` | kept | |
| `src/engine/core/condition_variable.rs` | `crates/rt-engine/src/engine/core/condition_variable.rs` | `97dbdb877b2e9823cfab18144b5c09bb0d1a9dd7592e675124a821122505a0ed` | kept | |
| `src/engine/core/coroutine.rs` | `crates/rt-engine/src/engine/core/coroutine.rs` | `a74fac1c556e7989337a5b57caed1ae505ad5bad9b3cbb86d6824908e5285c88` | kept | |
| `src/engine/core/deleter.rs` | `crates/rt-engine/src/engine/core/deleter.rs` | `e3b7bede7858a5219feadb51968b0398a943ddff51210c52d26c0367257eabd3` | adapted | `Drop` of `Deleter` walks the chain in a loop instead of recursing (fix log) |
| `src/engine/core/distributed.rs` | `crates/rt-engine/src/engine/core/distributed.rs` | `247c34076dfd3776e5d3dfccca4c3a67d4a180cd9d28a8bcd8e2a0742c8e2520` | kept | |
| `src/engine/core/do_with.rs` | `crates/rt-engine/src/engine/core/do_with.rs` | `e087df37f4eb791ce090a9021c59c324cec574f9f1b3bf7f70ad9c35a843d8b8` | kept | |
| `src/engine/core/dpdk_rte.rs` | `crates/rt-engine/src/engine/core/dpdk_rte.rs` | `b482ff070938fa3dc4b5567943ca1ee6a19756bb6cb5791fb1ef7018b09b7f8b` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/core/enum_.rs` | `crates/rt-engine/src/engine/core/enum_.rs` | `9e0f7c7c6f8d9d09316fe7f7df00ae428c2a5f11b1a889e68e3d321bf2602206` | kept | |
| `src/engine/core/exception_hacks.rs` | `crates/rt-engine/src/engine/core/exception_hacks.rs` | `40d20ee79913a6b84236467586d6aa19173e44e57d1a1d156f3d4e1de0a60f5b` | adapted | uses no function that only glibc has, so it links into a static musl executable (002 FR-004) |
| `src/engine/core/execution_stage.rs` | `crates/rt-engine/src/engine/core/execution_stage.rs` | `0cce655c60335ca9c54644d8ecf70b682b5c7622b86f199688684dad51334e35` | kept | |
| `src/engine/core/expiring_fifo.rs` | `crates/rt-engine/src/engine/core/expiring_fifo.rs` | `c8abc374d36f7e2726d49a33cf6248ba30249d39c3f818d757af1b2e9e991481` | kept | |
| `src/engine/core/fair_queue.rs` | `crates/rt-engine/src/engine/core/fair_queue.rs` | `91d192b25c0fc10ea3b3bfc82bddbdbecdeabf4d93de4b6268d14b8ad9f91534` | kept | |
| `src/engine/core/file.rs` | `crates/rt-engine/src/engine/core/file.rs` | `d27796d68f2b943d662e8050473b2ae5b1830299f7a173adc7a31c11b9519ad7` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/file_impl.rs` | `crates/rt-engine/src/engine/core/file_impl.rs` | `3bcae5602ef5c8639afe8727ac0ad5dc68501cb952d9fbc008215fd0cd6fb967` | kept | |
| `src/engine/core/file_types.rs` | `crates/rt-engine/src/engine/core/file_types.rs` | `c9739ccae9c8c3c70c03b3cbe1cd7982701c80ba2769eb1e4a54be5f2ed68221` | kept | |
| `src/engine/core/format.rs` | `crates/rt-engine/src/engine/core/format.rs` | `4edd3fe19c412d17aa357d26ee10c531e838af6d66efc7566cd23510aac2f62d` | kept | |
| `src/engine/core/fsnotify.rs` | `crates/rt-engine/src/engine/core/fsnotify.rs` | `2c1c9b28fb32df5b41507022297d788e36fa7659129dfb7bfdb3be538fc9a2fb` | kept | |
| `src/engine/core/fsqual.rs` | `crates/rt-engine/src/engine/core/fsqual.rs` | `9fa9f414607daadac04f928a83cbea5be26669c5ccfb6df028216431a5102842` | kept | |
| `src/engine/core/fstream.rs` | `crates/rt-engine/src/engine/core/fstream.rs` | `1fc4d4a4a7e128ec54db8bf537d1f94fbd17eabfdc5fd04453cce990284d41b9` | kept | |
| `src/engine/core/function_traits.rs` | `crates/rt-engine/src/engine/core/function_traits.rs` | `300e0ac8d7051b7cbb25e3a1ad7df4fba79547a41b921fd6c03269d1b76f5a57` | kept | |
| `src/engine/core/future.rs` | `crates/rt-engine/src/engine/core/future.rs` | `b458355d3101c53447c1d5fef30fab31daf6cee7194c2678c1a02bc362e843c2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/future_util.rs` | `crates/rt-engine/src/engine/core/future_util.rs` | `7216760619066a664b1bc3507eba32ca070a7b4325078d35641de7763bb5fc3a` | kept | |
| `src/engine/core/gate.rs` | `crates/rt-engine/src/engine/core/gate.rs` | `868ee21b90751f6bacef28cfa618234cc2b4f719345079c0ec9ae9470f0b963d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/idle_cpu_handler.rs` | `crates/rt-engine/src/engine/core/idle_cpu_handler.rs` | `772a795a57c6c9cbeb4b55542e50075fa0f944e4d9f1af7c4fb90c3e4b13b043` | kept | |
| `src/engine/core/internal/api_level.rs` | `crates/rt-engine/src/engine/core/internal/api_level.rs` | `27008cfba72a04c6ac86902316c8b416f94e2dd49a9b56ef7c1cb2af894d678f` | kept | |
| `src/engine/core/internal/buffer_allocator.rs` | `crates/rt-engine/src/engine/core/internal/buffer_allocator.rs` | `7264cae23bf99262d84b63c116fcf65e6504d78d0662904dfef9e5f515c3da95` | kept | |
| `src/engine/core/internal/estimated_histogram.rs` | `crates/rt-engine/src/engine/core/internal/estimated_histogram.rs` | `ac8796edb0aceed6e5b561b3d3e56b1819567c0c0856ba0342833624364acd08` | kept | |
| `src/engine/core/internal/io_desc.rs` | `crates/rt-engine/src/engine/core/internal/io_desc.rs` | `bd7d8711ec01a0b8c84edd361f2bf86112033f1e735c3f44781dc0fedbf0702c` | kept | |
| `src/engine/core/internal/io_intent.rs` | `crates/rt-engine/src/engine/core/internal/io_intent.rs` | `8d9e609ed2465a47093e73b5925bdde5c6b641f2d5f08fdfa5bf177384a0ea79` | kept | |
| `src/engine/core/internal/io_request.rs` | `crates/rt-engine/src/engine/core/internal/io_request.rs` | `177b92313eb9e96d8cb3afe54a861072bf79344e7722ec907331169bf27c7dd1` | adapted | the splice request for `sendfile` on io_uring (002 FR-015) |
| `src/engine/core/internal/io_sink.rs` | `crates/rt-engine/src/engine/core/internal/io_sink.rs` | `ecc9458c44d45ee72f2f85dfa58beb44444638d786d6525ae1dbf350195032cb` | kept | |
| `src/engine/core/internal/linux_abi.rs` | `crates/rt-engine/src/engine/core/internal/linux_abi.rs` | `be714c12f0918a642e0d82a0a64e1f24a04a7b0b227a67204070fe90984b1471` | kept | |
| `src/engine/core/internal/mod.rs` | `crates/rt-engine/src/engine/core/internal/mod.rs` | `8f9a2b56ff565caeb1d6b90aef9ce44a66a213639c39c1be4d6c401ebb64c74c` | kept | |
| `src/engine/core/internal/poll.rs` | `crates/rt-engine/src/engine/core/internal/poll.rs` | `4ec283c639fc016e429c22ee50c718c4edb440bf8088b10686673bda177abdf4` | kept | |
| `src/engine/core/internal/pollable_fd.rs` | `crates/rt-engine/src/engine/core/internal/pollable_fd.rs` | `c30c26aa6e991f5245eb0dd11ab946472fcce491a20063442e82c32aecf51493` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/internal/read_state.rs` | `crates/rt-engine/src/engine/core/internal/read_state.rs` | `a4c708354e8da0c829d0bbd97f5d6fc210ea6de026a250f0762e35fe38c5b98c` | kept | |
| `src/engine/core/internal/run_in_background.rs` | `crates/rt-engine/src/engine/core/internal/run_in_background.rs` | `0f20e16d0bc3ca1f20de322d2a7353f296e3f5dd5f3285a282e841230ec191d7` | kept | |
| `src/engine/core/internal/stall_detector.rs` | `crates/rt-engine/src/engine/core/internal/stall_detector.rs` | `0662e882463cd7e6c21701f7bc7e82ee896d5acd94ddc1d04cf961b75371884f` | kept | |
| `src/engine/core/internal/uname.rs` | `crates/rt-engine/src/engine/core/internal/uname.rs` | `164588b05180ba64b34aff57c031bacd641ad1bcbd4cbae32b1f1a63b8fc1054` | kept | |
| `src/engine/core/io_intent.rs` | `crates/rt-engine/src/engine/core/io_intent.rs` | `59f4707fea2831ad0d22ec00266368533b1c38d3097fde5cb1166eafd7095df1` | kept | |
| `src/engine/core/io_priority_class.rs` | `crates/rt-engine/src/engine/core/io_priority_class.rs` | `7136643f7868a702f5733f6779fb073702d2ccbee9bacaec9bcb00313dc9a589` | kept | |
| `src/engine/core/io_queue.rs` | `crates/rt-engine/src/engine/core/io_queue.rs` | `3053a7cfcb29110cf8626363b88db19dd5be3b9584e6315c48292408800d2419` | adapted | the name of the splice request (002 FR-015) |
| `src/engine/core/iostream.rs` | `crates/rt-engine/src/engine/core/iostream.rs` | `ea2f96e4510308b7a670065e5b899910ff89579dbb9a083d6c5690ff219a4c6f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/iostream_impl.rs` | `crates/rt-engine/src/engine/core/iostream_impl.rs` | `17f62fe803af90f094ae3ccf2807c29e73c68dc0168692108932fb68e6aa130b` | kept | |
| `src/engine/core/layered_file.rs` | `crates/rt-engine/src/engine/core/layered_file.rs` | `c8a3c9c84d8e4576c27b6c1bd8a55c04bc4e6528388c5ae8a03ee13fb26ac0c9` | kept | |
| `src/engine/core/linux_aio.rs` | `crates/rt-engine/src/engine/core/linux_aio.rs` | `7fcac6f4b9c914e6f9d05ff4deb4f3f1e2278617a02482ce68bfd199c20a552f` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/loop_.rs` | `crates/rt-engine/src/engine/core/loop_.rs` | `c52b790980d0c5b01d9ca973204614fac4d38ad18d4eb632a6266a73d61b7a18` | kept | |
| `src/engine/core/lowres_clock.rs` | `crates/rt-engine/src/engine/core/lowres_clock.rs` | `dfa1b87c2680d9fab8e1831305593f98e7239b48c77c62b9926601596afdfd5c` | kept | |
| `src/engine/core/make_task.rs` | `crates/rt-engine/src/engine/core/make_task.rs` | `c50babaa3dfb554c2656728c8244261cb51be3364006b5059373f2dbdbf1e15f` | kept | |
| `src/engine/core/manual_clock.rs` | `crates/rt-engine/src/engine/core/manual_clock.rs` | `b3370741682d45814f346a6a1170486636aa81bb2e015bf6bd9febcb8a24f6ac` | kept | |
| `src/engine/core/map_reduce.rs` | `crates/rt-engine/src/engine/core/map_reduce.rs` | `05f0e7f2e93faf953cefac4bb16e2ef0f2e8479ac08b8a6731e8bbe93657457d` | kept | |
| `src/engine/core/memory.rs` | `crates/rt-engine/src/engine/core/memory.rs` | `ed88743522cd0c2e59b8a931dad69a7f464619de7d4932a6f34f6ddebea2bcb4` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/metrics.rs` | `crates/rt-engine/src/engine/core/metrics.rs` | `84aa41a9d5ddda255b41e8453f6c34ad234cd8cac3ac213a47192157b4b57124` | kept | |
| `src/engine/core/metrics_api.rs` | `crates/rt-engine/src/engine/core/metrics_api.rs` | `273a28695362078f5daa8c399182bfa038fb8c3ae828d595d3876d344439496b` | kept | |
| `src/engine/core/metrics_registration.rs` | `crates/rt-engine/src/engine/core/metrics_registration.rs` | `9c1b2156045b39ea7c69cef0421cbf3365d81d78a82905f62659e08ba82ed405` | kept | |
| `src/engine/core/metrics_types.rs` | `crates/rt-engine/src/engine/core/metrics_types.rs` | `a87a2a09ec05b1ddec05653cf2016f39746ea6d3dbe4a44efeb4c83df38a4340` | kept | |
| `src/engine/core/mod.rs` | `crates/rt-engine/src/engine/core/mod.rs` | `e2a99af36416e1df4af09c9127474cb7f6589c832880224aa528f4862ce51516` | adapted | native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/on_internal_error.rs` | `crates/rt-engine/src/engine/core/on_internal_error.rs` | `b20dc36cead6dd7ebd07c019fbbf2960390ca24ad77941ad548df731fee481c8` | kept | |
| `src/engine/core/parser_support.rs` | `crates/rt-engine/src/engine/core/parser_support.rs` | `fa84686dfe7c0dc85202d08e7192e7ae4dc77855e9a7240cc2bfe3f52d331fbb` | kept | |
| `src/engine/core/pipe.rs` | `crates/rt-engine/src/engine/core/pipe.rs` | `966cad968c6976863819399e7fc65f09f8383032f341251bf1f39913ea5def7d` | kept | |
| `src/engine/core/polymorphic_temporary_buffer.rs` | `crates/rt-engine/src/engine/core/polymorphic_temporary_buffer.rs` | `d6400791243cec06da4dfe0f813bb8acdfb3772b3077941f3fb2d1c06e51a192` | kept | |
| `src/engine/core/posix.rs` | `crates/rt-engine/src/engine/core/posix.rs` | `ff60d9fff526d55ba596615f52edf0ed001704cadcab4d195be464c7b95ea1fa` | adapted | uses no function that only glibc has, so it links into a static musl executable (002 FR-004); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/preempt.rs` | `crates/rt-engine/src/engine/core/preempt.rs` | `54bbc679a6b943615a6033807afad82e2ce962ebb3455c62413136deda74be18` | adapted | the C symbol `rt_need_preempt` for compiled code (002 FR-019, D-057) |
| `src/engine/core/prefault.rs` | `crates/rt-engine/src/engine/core/prefault.rs` | `b03e10a011b89799177f9a823616ac2881487ca87754a4a455c8fcc9c29f1245` | kept | |
| `src/engine/core/prefetch.rs` | `crates/rt-engine/src/engine/core/prefetch.rs` | `956e57694be90aebc41efc2d7203b71da4d550de8743302bcdbc62c4fc309ed7` | kept | |
| `src/engine/core/print.rs` | `crates/rt-engine/src/engine/core/print.rs` | `e8988d95caaef9c7a9a5eb4af1ab49b29f488558303c5777f087b326987f0c01` | kept | |
| `src/engine/core/program_options.rs` | `crates/rt-engine/src/engine/core/program_options.rs` | `8309c4266fe7b0d7e329cef0779c62fc9be64336af0478ec643a631061212eec` | kept | |
| `src/engine/core/prometheus.rs` | `crates/rt-engine/src/engine/core/prometheus.rs` | `62163fd4616890d59dd296db8d6501e8f8d69fc91309266c4a952a2e0ac5bc35` | adapted | every query parameter not starting with `__` filters by label, whatever labels the serving shard knows (see the fix log) |
| `src/engine/core/queue.rs` | `crates/rt-engine/src/engine/core/queue.rs` | `d1fdef69a4f856d19d5d4728b0603f195c4c3c64690db8fe69d38cdcb9991722` | kept | |
| `src/engine/core/reactor.rs` | `crates/rt-engine/src/engine/core/reactor.rs` | `434871f3e0a22846dc6d5d76120a005ec0072ccfde5302ad8b70a9b1949ca0fe` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); uses no function that only glibc has, so it links into a static musl executable (002 FR-004); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/reactor_backend.rs` | `crates/rt-engine/src/engine/core/reactor_backend.rs` | `aa7525b13a44247f44a7f1c60c553a0ae09137f22176c469573cc312dadafaef` | adapted | works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/core/reactor_config.rs` | `crates/rt-engine/src/engine/core/reactor_config.rs` | `1d3f90cbbbf1d735c81970870d24cbacdff4f14f6bdb2949efe41607d921343f` | kept | |
| `src/engine/core/relabel_config.rs` | `crates/rt-engine/src/engine/core/relabel_config.rs` | `9ba00f082a0c701f0cea63cfc4db80c0069fc591f740f2840351f8e141c7320c` | kept | |
| `src/engine/core/report_exception.rs` | `crates/rt-engine/src/engine/core/report_exception.rs` | `75aa109a339a870a52d05fa2a84630ac13a36fa5590b6a73399f2e8a12ad8987` | kept | |
| `src/engine/core/resource.rs` | `crates/rt-engine/src/engine/core/resource.rs` | `9784d80d5629c65405b19a8aea263989019d92775c61d76c1676dce2b2c9ee03` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/rwlock.rs` | `crates/rt-engine/src/engine/core/rwlock.rs` | `026c57386b2db479e3c0b0927a52d9a5e331d8ebf972810b83ac99c5de131e4c` | kept | |
| `src/engine/core/scattered_message.rs` | `crates/rt-engine/src/engine/core/scattered_message.rs` | `9e65435f03619f77f9ac5d966185e23de78a709e493f53ca4c3e93d33bca1167` | kept | |
| `src/engine/core/scheduling.rs` | `crates/rt-engine/src/engine/core/scheduling.rs` | `d5685c36be79ef109556dd47625f759c6b4990c76e7e6b4e57548259a0c4a0fa` | kept | |
| `src/engine/core/scheduling_specific.rs` | `crates/rt-engine/src/engine/core/scheduling_specific.rs` | `461063a23c1e50d2aa79908c28ba4b270d654731b2e3a964d27b6de56ae74432` | kept | |
| `src/engine/core/scollectd.rs` | `crates/rt-engine/src/engine/core/scollectd.rs` | `0edcb8c06ce0a387362bf984e9bef028b83dd38e3a979c7bc074bd14006ea2b5` | removed | |
| `src/engine/core/scollectd_api.rs` | `crates/rt-engine/src/engine/core/scollectd_api.rs` | `3c7fc04eb87b8bebc76fb00571723fb496aea10687e511bd0e6492c689ef2964` | removed | |
| `src/engine/core/scollectd_impl.rs` | `crates/rt-engine/src/engine/core/scollectd_impl.rs` | `121f4d734030a023a78a35d450205a3f0893aff98e4ef335a85b7b1ba4a9153f` | removed | |
| `src/engine/core/semaphore.rs` | `crates/rt-engine/src/engine/core/semaphore.rs` | `2fd2063f916f6763a1da840a61c3f94a38ee9997ce5f6f1399352cf5078494c7` | kept | |
| — | `crates/rt-engine/src/engine/core/sendfile.rs` | — | new | |
| `src/engine/core/shard_id.rs` | `crates/rt-engine/src/engine/core/shard_id.rs` | `4e7cec91dbac637b0dd2eb6ed5d52acf8d7ef8655e75591923583303a7867d21` | kept | |
| `src/engine/core/sharded.rs` | `crates/rt-engine/src/engine/core/sharded.rs` | `6dddf20c19e9b866ea0a69a1f4b0ef6b8b79c6ee1e8e50d155fcf516cae37abb` | kept | |
| `src/engine/core/shared_future.rs` | `crates/rt-engine/src/engine/core/shared_future.rs` | `c9eb599d4af674e477ef073bbcce01d06b43ed467b7beef779818c0a68e9557f` | kept | |
| `src/engine/core/shared_mutex.rs` | `crates/rt-engine/src/engine/core/shared_mutex.rs` | `8d5b73f908b4f6a56e336d195a1ea76dac13837ed07f9412b54739cc4b9e3867` | kept | |
| `src/engine/core/shared_ptr.rs` | `crates/rt-engine/src/engine/core/shared_ptr.rs` | `fcd456ae86699580b188d4bf6943bbfb3e439876a7a8193f6bbca866c1b7aeb8` | kept | |
| `src/engine/core/shared_ptr_debug_helper.rs` | `crates/rt-engine/src/engine/core/shared_ptr_debug_helper.rs` | `f442f366fc0b4d92fb5650c2d8753397e54b24318732f26a9fb6c37f79fe10c5` | kept | |
| `src/engine/core/shared_ptr_incomplete.rs` | `crates/rt-engine/src/engine/core/shared_ptr_incomplete.rs` | `99fc63dd9098bde4fdd312eadc7485fd3a4c4d3511e1ed3957e2358adb12b200` | kept | |
| `src/engine/core/signal.rs` | `crates/rt-engine/src/engine/core/signal.rs` | `049560bebb940757a6a7ae79186ccce273ae5a103b3b3a125b7c72f7c0a75258` | kept | |
| `src/engine/core/simple_stream.rs` | `crates/rt-engine/src/engine/core/simple_stream.rs` | `b2b77958b72be392ead1a850eec153eb8ede87ca48414c08783e9d6eb391600a` | kept | |
| `src/engine/core/slab.rs` | `crates/rt-engine/src/engine/core/slab.rs` | `123de581dbd02428b8150970d12b84c2180596c84f755e216e00845e453062c9` | kept | |
| `src/engine/core/sleep.rs` | `crates/rt-engine/src/engine/core/sleep.rs` | `e5fe942e0aa9cc8a7f55798393b1501398701bfdbe7054c805e65bc6f1b9c340` | kept | |
| `src/engine/core/smp.rs` | `crates/rt-engine/src/engine/core/smp.rs` | `92f2e9c9f532837aac7bf7e74ea37425debb98771e4f050f292088da09b4d77d` | kept | |
| `src/engine/core/smp_options.rs` | `crates/rt-engine/src/engine/core/smp_options.rs` | `5eeab13770108829ebc9ed716119170aeadf48bc1d7b495e642d1e7c58feaa89` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/sstring.rs` | `crates/rt-engine/src/engine/core/sstring.rs` | `3c3c3f8a25960bd06950020ed78bd18dfbb5bb64ebed202a3d0600ca7aa5e290` | kept | |
| `src/engine/core/stall_sampler.rs` | `crates/rt-engine/src/engine/core/stall_sampler.rs` | `61747a492009f698ac21fd0b3d79194b61172133acef7aec4ba76358a0a2ce4d` | kept | |
| `src/engine/core/stream.rs` | `crates/rt-engine/src/engine/core/stream.rs` | `aef54790c84cbc37522ffbce8ac1851880f8868d1664c192fa00bdf25c591755` | kept | |
| `src/engine/core/syscall_result.rs` | `crates/rt-engine/src/engine/core/syscall_result.rs` | `511e751c3ec6555278d92bae0c529627930769b5242d43813fd0507af16e3495` | kept | |
| `src/engine/core/syscall_work_queue.rs` | `crates/rt-engine/src/engine/core/syscall_work_queue.rs` | `0cc17cdb37967a2a0267ba9e33bf71e90a15cb2943c88c3ce753c4f9a88da727` | kept | |
| `src/engine/core/systemwide_memory_barrier.rs` | `crates/rt-engine/src/engine/core/systemwide_memory_barrier.rs` | `4c82006917959255587bddb29022d3a6d12a0b99f7a0b1d4d20c79208b8b5471` | kept | |
| `src/engine/core/task.rs` | `crates/rt-engine/src/engine/core/task.rs` | `82de11775f61e7766f5b60e4525e3611e31188aa62567d2e47edc794703962c3` | kept | |
| `src/engine/core/temporary_buffer.rs` | `crates/rt-engine/src/engine/core/temporary_buffer.rs` | `b602219dbcf1bcbc117adba0e8bcb3eeeda8dc5af0845edff5299cbcffbac991` | kept | |
| `src/engine/core/thread.rs` | `crates/rt-engine/src/engine/core/thread.rs` | `3f1b0473adecc17261530bb3b430ba0021afa3d8f8ebcefc145a3743faf336e0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/thread_cputime_clock.rs` | `crates/rt-engine/src/engine/core/thread_cputime_clock.rs` | `4c895b55f6c8bf435a765d598537e6db89995ae8eb271e83a3fbc4b1581c1077` | kept | |
| `src/engine/core/thread_impl.rs` | `crates/rt-engine/src/engine/core/thread_impl.rs` | `f6a49461e4e922d3298d6af9e06fe19d80dfcf06b2c968a5b8c25a2ff03cd9c0` | kept | |
| `src/engine/core/thread_pool.rs` | `crates/rt-engine/src/engine/core/thread_pool.rs` | `587790e169c5b5be5fe0930889822ff7883891429625edd345505f02087e39eb` | kept | |
| `src/engine/core/timed_out_error.rs` | `crates/rt-engine/src/engine/core/timed_out_error.rs` | `111b343b8a36ce80a16436fe9669e9b5d18cb4966c9d451b83b164dcc9fa570b` | kept | |
| `src/engine/core/timer.rs` | `crates/rt-engine/src/engine/core/timer.rs` | `103f7d3826b87ad106922e319ffc3c6f89a0a16d8bfd75204077d7db36194e6b` | kept | |
| `src/engine/core/timer_set.rs` | `crates/rt-engine/src/engine/core/timer_set.rs` | `6d300d31df7058cc32d78f684e785e84ffe02231ba296e3661717554609942fa` | kept | |
| `src/engine/core/transfer.rs` | `crates/rt-engine/src/engine/core/transfer.rs` | `c10b1dd4e59dc91d173ff03c789e1f1400e0649b522d92bbcbece0ac0dee6a13` | kept | |
| `src/engine/core/unaligned.rs` | `crates/rt-engine/src/engine/core/unaligned.rs` | `94692209703a5f4b0d5802dbfda809d95766cb6fe56240a61838e2a74ec9a474` | kept | |
| `src/engine/core/uname.rs` | `crates/rt-engine/src/engine/core/uname.rs` | `cbef8b1807b3161efb30bd8a77a117730389f676ac16b3ac5813678009d81c57` | kept | |
| `src/engine/core/units.rs` | `crates/rt-engine/src/engine/core/units.rs` | `673aa3ed1424c0a492c891daa2269b461d7c6a99aceedc6da2e2d7343e31046d` | kept | |
| `src/engine/core/vector_data_sink.rs` | `crates/rt-engine/src/engine/core/vector_data_sink.rs` | `21fec42192a847d6b19a259abb2e203ecc80a1abf5a77ba55cef3760aaf5fd50` | kept | |
| `src/engine/core/vla.rs` | `crates/rt-engine/src/engine/core/vla.rs` | `23f19da9a7d22ad0dd807c626e44fbd49115e628114bc76132c3363acb4faf0b` | kept | |
| `src/engine/core/weak_ptr.rs` | `crates/rt-engine/src/engine/core/weak_ptr.rs` | `0e1cfb4e2e1d048d3fa0cd9355d8df99d1667f4b08d06bcbf66504bb6b6ecc52` | kept | |
| `src/engine/core/when_all.rs` | `crates/rt-engine/src/engine/core/when_all.rs` | `01723e7f4aea60b2dc1e10297d25ac7ab09d1b10c12fc0010f4e93daefc28102` | kept | |
| `src/engine/core/when_any.rs` | `crates/rt-engine/src/engine/core/when_any.rs` | `651665b820c60307ba9a0c9b1b491a602d298170aff26e22917e8e63330b9683` | kept | |
| `src/engine/core/with_scheduling_group.rs` | `crates/rt-engine/src/engine/core/with_scheduling_group.rs` | `35c6a4f5be2b4ed688b9006392553cc216aa9972df4591eb00769a54e892c95b` | kept | |
| `src/engine/core/with_timeout.rs` | `crates/rt-engine/src/engine/core/with_timeout.rs` | `e2adcf7e9950032dcc5e926bfd7fd95f8a758a720c3287fc9c84aa6a7c8b969d` | kept | |
| `src/engine/coroutine/all.rs` | `crates/rt-engine/src/engine/coroutine/all.rs` | `530a37b0553db878be12d1d1e870c8b459f873232c3f158fa988049d8be9762b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/as_future.rs` | `crates/rt-engine/src/engine/coroutine/as_future.rs` | `8559a29e5c024b19ec2aaf19de767f3683b4875e6e94f0b011c6d03c066e9546` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/exception.rs` | `crates/rt-engine/src/engine/coroutine/exception.rs` | `995d0bc4034946f51f48754681e5ab3173e4923aba4a92163b8b1735fa3fc9c5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/generator.rs` | `crates/rt-engine/src/engine/coroutine/generator.rs` | `e023d77ed05208037c0b43927849c55fbfdae4820f0e1fea99dc7395803cd2e5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/maybe_yield.rs` | `crates/rt-engine/src/engine/coroutine/maybe_yield.rs` | `7b1722597192f58ab87b852f4f5c439ea71a805e4397adfc1109175ebb70d30c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/mod.rs` | `crates/rt-engine/src/engine/coroutine/mod.rs` | `ec2aade2d88c64634df361e6aaa9cc53566472cc44373c514765686d45b48332` | kept | |
| `src/engine/coroutine/parallel_for_each.rs` | `crates/rt-engine/src/engine/coroutine/parallel_for_each.rs` | `7c8fdd09a3434d7dd219a787edd208308dc4bd9b54d6d42e7246d82aab74d99a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/coroutine/switch_to.rs` | `crates/rt-engine/src/engine/coroutine/switch_to.rs` | `e272bcf6442da5427ca4acb06f77f23371a26ab9f68aa3426f8a331f2e384541` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/engine_main.rs` | `crates/rt-engine/src/engine/engine_main.rs` | `c7a0de5be15aca6012791eca86c84174ce5c0260d08e2d78d251db02ea825514` | kept | |
| `src/engine/http/api_docs.rs` | `crates/rt-engine/src/engine/http/api_docs.rs` | `f73a906c98ff9b0195d9523eb1d8374f3eb3581907b2ce0cac249d512b16aacd` | kept | |
| `src/engine/http/chunk_parsers.rs` | `crates/rt-engine/src/engine/http/chunk_parsers.rs` | `fb92b9d083c2867daaa2ff89abb2f41bcdbf2216c7b7d9884dba7ab6ecd5d7b5` | kept | |
| `src/engine/http/client.rs` | `crates/rt-engine/src/engine/http/client.rs` | `cbba01cd9fc2a3f0cc4dbfe17ab6ae12fd847b34ae2f05a32597d0d96e054480` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/http/common.rs` | `crates/rt-engine/src/engine/http/common.rs` | `38e098e74812cd574b70aac559632c48989d805f85552fda10d01f49431e7605` | kept | |
| `src/engine/http/connection_factory.rs` | `crates/rt-engine/src/engine/http/connection_factory.rs` | `d20d4b90b334491960727676f1da86192f9abe698a26b4eff9fad7f550a08615` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/http/exception.rs` | `crates/rt-engine/src/engine/http/exception.rs` | `03f556c4639d836b56cc5cb5a626238008ecdf5f588c4c1ca9851a2f2546f341` | kept | |
| `src/engine/http/file_handler.rs` | `crates/rt-engine/src/engine/http/file_handler.rs` | `d2503a2e37a9f658b1c35a9d0da15846aa66d2654d1abf72c75c03c831205c12` | kept | |
| `src/engine/http/function_handlers.rs` | `crates/rt-engine/src/engine/http/function_handlers.rs` | `b17e31699d67b7cabbdc91ff540dda9dbfa1e2ed96a008e0e63277876a462e58` | kept | |
| `src/engine/http/handlers.rs` | `crates/rt-engine/src/engine/http/handlers.rs` | `468143a9e040cc5cce51d8b0e3289b221271d66c3dbcc58bf1b3db01632a7219` | kept | |
| `src/engine/http/httpd.rs` | `crates/rt-engine/src/engine/http/httpd.rs` | `2941e95bbcc81150a59e4714154b45cab13d51c56e34e133b30d1ea864fb9827` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/http/internal/content_source.rs` | `crates/rt-engine/src/engine/http/internal/content_source.rs` | `8afb712943c9514fd71781df4e7dd6061f153d6422f6a746be181050f5468ab4` | kept | |
| `src/engine/http/internal/mod.rs` | `crates/rt-engine/src/engine/http/internal/mod.rs` | `5ad2038c01c8ffa6f3516b8477600a38ca705291952b2592d0abc4a29ea56d03` | kept | |
| `src/engine/http/json_path.rs` | `crates/rt-engine/src/engine/http/json_path.rs` | `8b58d1aeb47a015768f9817ddcc256cbfbf4f3b1265eef1e0663a51ad96ed08b` | kept | |
| `src/engine/http/matcher.rs` | `crates/rt-engine/src/engine/http/matcher.rs` | `532740ae636ee122bd22d62e98fce717a240157f14829f1850f0996025da2dca` | kept | |
| `src/engine/http/matchrules.rs` | `crates/rt-engine/src/engine/http/matchrules.rs` | `cc236323d731c9fa0154079833822fb2b17d08f9b3ce32b8cfd1a894827ae18b` | kept | |
| `src/engine/http/mime_types.rs` | `crates/rt-engine/src/engine/http/mime_types.rs` | `5d3bdfaa78e20bacf19c9063d8a76b6700e8d75b2b73d990c3da5e0cf45f4b5b` | kept | |
| `src/engine/http/mod.rs` | `crates/rt-engine/src/engine/http/mod.rs` | `07893c62e58e06afc005f0aa15a86b84a4a641474f35744abf707ed367952789` | kept | |
| `src/engine/http/reply.rs` | `crates/rt-engine/src/engine/http/reply.rs` | `e5d00e050250348e89d00251e251e85989e55bfb3d441f277a6af4c0621ff647` | kept | |
| `src/engine/http/request.rs` | `crates/rt-engine/src/engine/http/request.rs` | `574f1e5aaeac199cf1589fba41d2667e4db3017f19e3db6ffb4042a22ca39bbc` | kept | |
| `src/engine/http/request_parser.rs` | `crates/rt-engine/src/engine/http/request_parser.rs` | `8325eb83877abbad178054cb83b529639afdabe8027ea88e380c003867b09c6a` | kept | |
| `src/engine/http/response_parser.rs` | `crates/rt-engine/src/engine/http/response_parser.rs` | `bd85e58a366e83a8c780e464554831f1336fde1821cb065c6951f1267bb7e3ef` | kept | |
| `src/engine/http/routes.rs` | `crates/rt-engine/src/engine/http/routes.rs` | `394e37e57cb7f37f7f085bdeba724151881f729bbfd28f02d078dfddd8b4a257` | kept | |
| `src/engine/http/short_streams.rs` | `crates/rt-engine/src/engine/http/short_streams.rs` | `32b766c671acb4beedb3a0e5f0c1448528f083ab3bc774c70ad6fab026f69eeb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/http/transformers.rs` | `crates/rt-engine/src/engine/http/transformers.rs` | `56aa49dfd838d775465d32497aa08544b0630bea8de3355599a8eefbfdf3200b` | kept | |
| `src/engine/http/url.rs` | `crates/rt-engine/src/engine/http/url.rs` | `b500c5f60543472843eb8f8d550e5a240668712d51dc154b711aa021713ed851` | kept | |
| `src/engine/json/formatter.rs` | `crates/rt-engine/src/engine/json/formatter.rs` | `8fc43c1ff441501c2346464fa9311eed942e55efbfbdab4ccc85801fa6e4185a` | kept | |
| `src/engine/json/json_elements.rs` | `crates/rt-engine/src/engine/json/json_elements.rs` | `6468be9f03b5b47038135b2d74f5452f85e17066b77101b315bb497304227338` | kept | |
| `src/engine/json/mod.rs` | `crates/rt-engine/src/engine/json/mod.rs` | `7711fa1ece656dc9cab2a0e8f636f69ab17b331901051ae051286f188705b25a` | kept | |
| `src/engine/lz4.rs` | `crates/rt-engine/src/engine/lz4.rs` | `93b38237cdf79436ce57cb3bf3f1e3be6761c85eabc20f7afc1807c71cd93367` | removed | |
| `src/engine/lz4/pieces.rs` | `crates/rt-engine/src/engine/lz4/pieces.rs` | `795b3144bf423073804b1d0a1b0e6a025c5ded018fa274b916fd6af2330da655` | removed | |
| `src/engine/mod.rs` | `crates/rt-engine/src/engine/mod.rs` | `7d3db9443fc0b526617f5ea61526e51f6df1ecd37dc3b89e1f791c53ed8ddc6d` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/net/api.rs` | `crates/rt-engine/src/engine/net/api.rs` | `8f97afb6395c26f52a23ef2f27cd51689a894a9932f0ec0185075bae3dc13dd9` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/net/arp.rs` | `crates/rt-engine/src/engine/net/arp.rs` | `b795c1ef687d9dc9a47d72ae96e16b1c34f554978434dceaedd87ccfe95854a8` | removed | |
| `src/engine/net/byteorder.rs` | `crates/rt-engine/src/engine/net/byteorder.rs` | `5323c57fddaf3d1c28199eed7f4b27f99f699382644cc6ff3d9042e13d4c1186` | kept | |
| `src/engine/net/config.rs` | `crates/rt-engine/src/engine/net/config.rs` | `39679cbfbf3ab4cc79e8dabeccdabc121eba303d2f85fbc1a03726ebd1eeaf10` | kept | |
| `src/engine/net/const_.rs` | `crates/rt-engine/src/engine/net/const_.rs` | `6e421af442760559e711d4e363fa311a7809afec121ae25dece7095f2b7c20dc` | kept | |
| `src/engine/net/dhcp.rs` | `crates/rt-engine/src/engine/net/dhcp.rs` | `59fd7470b003ec8c0aa07c5f8a20500790ca7121226a1125048449ca1c341774` | removed | |
| `src/engine/net/dns.rs` | `crates/rt-engine/src/engine/net/dns.rs` | `d12c2be5f924bff3e4f386722323dbf8dfd0e173e372d905dc5dc6290c8a67f5` | removed | |
| `src/engine/net/dpdk.rs` | `crates/rt-engine/src/engine/net/dpdk.rs` | `2beb0868e70b54966a87e7f9072f2be2c2cd7c68a9c302f87b0e13d74bb77d9f` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/dpdk_rte.rs` | `crates/rt-engine/src/engine/net/dpdk_rte.rs` | `e7872d3bbb7a25431dfe5f4d6d61fdd2d00aa7586c6d5496bf0fa014eef79186` | removed | |
| `src/engine/net/ethernet.rs` | `crates/rt-engine/src/engine/net/ethernet.rs` | `b87ba02f741e5d66ccd333959345480a5ec9d463f31330c32fe42750fbe8156f` | removed | |
| — | `crates/rt-engine/src/engine/net/fd_passing.rs` | — | new | |
| `src/engine/net/hash.rs` | `crates/rt-engine/src/engine/net/hash.rs` | `3b3b019e6e70b1a94c94d0d50b197166acbca576f707c52cd0688160d97f492e` | kept | |
| `src/engine/net/inet_address.rs` | `crates/rt-engine/src/engine/net/inet_address.rs` | `78692e1ee1aa1b9298d5a8f63fa5fea22f849d3d5fd916be4f3cfa342a9b7638` | kept | |
| `src/engine/net/ip.rs` | `crates/rt-engine/src/engine/net/ip.rs` | `8b3adfa076af350fec877f3d19fd286df31e3d40728e710fca0495d1ba46d8f5` | removed | |
| `src/engine/net/ip_checksum.rs` | `crates/rt-engine/src/engine/net/ip_checksum.rs` | `3b61cd2dba3eb8d87b1a1f98a588717ac9361ef8845466d021cfd6b7303eb852` | removed | |
| `src/engine/net/ipv4_address.rs` | `crates/rt-engine/src/engine/net/ipv4_address.rs` | `50183d011573370c13457aaf690743c84ee5cf9201788ca3970ac5274a724293` | kept | |
| `src/engine/net/ipv6_address.rs` | `crates/rt-engine/src/engine/net/ipv6_address.rs` | `b85f89d858164febaa46960d11020f4f34e5da884c0bfbb8d35bc94cfb198c69` | kept | |
| `src/engine/net/md5.rs` | `crates/rt-engine/src/engine/net/md5.rs` | `63f329b02a5ba8a64b8a6af7905780fe6ac7ad015bf65c7629efe83bb84f5983` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/mod.rs` | `crates/rt-engine/src/engine/net/mod.rs` | `0120847eb65abc5f069ebef9a05792a65b522e79af36449047e29d9e9246c57d` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/net/native_stack.rs` | `crates/rt-engine/src/engine/net/native_stack.rs` | `87c98ded8425373f4038c3aaa7ea2f85df04adb396c2b30a9508d798cf610057` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/native_stack_impl.rs` | `crates/rt-engine/src/engine/net/native_stack_impl.rs` | `56177f92dc301e5076eaadc368e8a3e2dbb738670b076a52293c001ec9b384e8` | removed | |
| `src/engine/net/net.rs` | `crates/rt-engine/src/engine/net/net.rs` | `1113aa8aae432497f207f3cfbca635c0e9a0b296aed461cc0b6973f99a7f975b` | removed | |
| `src/engine/net/node_ptr.rs` | `crates/rt-engine/src/engine/net/node_ptr.rs` | `20240a19800098351c8680195d00fc59eff64631b6550685ff233da4e0ff60dd` | adapted | native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/net/packet.rs` | `crates/rt-engine/src/engine/net/packet.rs` | `7d574053f5a6d3e55768c3d3f9772a5db4cabe651fe72345f557f947db33e6a8` | kept | |
| `src/engine/net/packet_data_source.rs` | `crates/rt-engine/src/engine/net/packet_data_source.rs` | `e116462616317f150cdc210fb1252c2e485fa1ff1bee083d0917e650a19f0170` | kept | |
| `src/engine/net/packet_util.rs` | `crates/rt-engine/src/engine/net/packet_util.rs` | `ec1551d24a789db7cce4634e800e5232b8d21eeb5d2ce8dba2c9d78bae4de1a4` | removed | |
| `src/engine/net/posix_stack.rs` | `crates/rt-engine/src/engine/net/posix_stack.rs` | `f00df53a68ae52e0f24af993f751f08c30bd7173ba1769e5ec5fc943f890fbca` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/net/proxy.rs` | `crates/rt-engine/src/engine/net/proxy.rs` | `ce38694896b40186d68ce95495229d4b0016a5a6208a5d4acc5ddbc9e30532be` | removed | |
| `src/engine/net/socket_address.rs` | `crates/rt-engine/src/engine/net/socket_address.rs` | `7a322cba162bc307c0147303c4002fec7b2a45a217517e8a7c2b78a363e92784` | kept | |
| `src/engine/net/socket_defs.rs` | `crates/rt-engine/src/engine/net/socket_defs.rs` | `a31ecdcc037685dbca71896372f8d10be7d3cc824abac8ce7cfbf5f3dbe8a533` | adapted | the constructors of `Ipv4Addr` and `make_address_v4` moved here from `net/net.rs`, the native stack's device layer, which was removed; the POSIX stack uses them (002 FR-003) |
| `src/engine/net/stack.rs` | `crates/rt-engine/src/engine/net/stack.rs` | `27af64054bbaa659f323718044ee1f6cd05e411c60f014ccfd054687a42a6517` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `src/engine/net/tcp.rs` | `crates/rt-engine/src/engine/net/tcp.rs` | `effcdb5824eddb1d7fd666949a7e7543c1fc2a39a272c061789ead072403a58a` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/tcp_stack.rs` | `crates/rt-engine/src/engine/net/tcp_stack.rs` | `657dacd7f332a1f4fb9bc840ba6a171e621ec56c123c2c20a6a6bfb93ef3151d` | removed | |
| `src/engine/net/tls.rs` | `crates/rt-engine/src/engine/net/tls.rs` | `150f23874e02d0ab356c10b289076a64df1ec6b2b10047127f96337dea2ffcfa` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/toeplitz.rs` | `crates/rt-engine/src/engine/net/toeplitz.rs` | `cfeafc05a185b649e294c4c3a2066e1fc396963f50633854a33323401ab9770a` | removed | |
| `src/engine/net/udp.rs` | `crates/rt-engine/src/engine/net/udp.rs` | `92638c05b40fe56a4930ea42431cc431677ddfdf017cfec2b8c207f9b4451b8d` | removed | |
| `src/engine/net/unix_address.rs` | `crates/rt-engine/src/engine/net/unix_address.rs` | `b53d78dd6b98d8461738482dad35c565d997737fdad5b6acaee1c9ce1210f1bc` | kept | |
| `src/engine/net/virtio.rs` | `crates/rt-engine/src/engine/net/virtio.rs` | `c86e01ec515eed889ea24b9ab802abe478840601ae1a96ada636805a18ed77f8` | removed | |
| `src/engine/net/virtio_interface.rs` | `crates/rt-engine/src/engine/net/virtio_interface.rs` | `feebb7d1c978f038841600c8423d15199f8b3fd13250765184fbb9a0ee7d10bc` | removed | |
| `src/engine/rpc/lz4_compressor.rs` | `crates/rt-engine/src/engine/rpc/lz4_compressor.rs` | `4cf82d244779040c69dc9193f186a9a0fa28f3ebdba2d306c27eb46e14d92d7d` | removed | |
| `src/engine/rpc/lz4_fragmented_compressor.rs` | `crates/rt-engine/src/engine/rpc/lz4_fragmented_compressor.rs` | `955e6cddff973d7246f6fd6e1883c7262194c1685c0cc9ef49b7702392d1dae4` | removed | |
| `src/engine/rpc/mod.rs` | `crates/rt-engine/src/engine/rpc/mod.rs` | `0fa0d542080947ffbfe534d149b62954f76efb12d86e4c0573516c1ae46d477c` | removed | |
| `src/engine/rpc/multi_algo_compressor_factory.rs` | `crates/rt-engine/src/engine/rpc/multi_algo_compressor_factory.rs` | `6878d5be1ba2dcc438ae84dfcdc6c9cf141392ba21233bbd7a37a7c574433e19` | removed | |
| `src/engine/rpc/rpc.rs` | `crates/rt-engine/src/engine/rpc/rpc.rs` | `f564765b03fb9ee434e5591031c34277ba5b9cfc8d20c47aa380277c1dc029e4` | removed | |
| `src/engine/rpc/rpc_impl.rs` | `crates/rt-engine/src/engine/rpc/rpc_impl.rs` | `286f88f2728d32f515d398a2a83042fde2d82353e9d4036ef7ed54c354d8867e` | removed | |
| `src/engine/rpc/rpc_types.rs` | `crates/rt-engine/src/engine/rpc/rpc_types.rs` | `fbafd0ccae9e265fbed9923c6e4c683cf68116802b0fc806c635ef50f5109e0b` | removed | |
| `src/engine/testing/engine_test.rs` | `crates/rt-engine/src/engine/testing/engine_test.rs` | `588419659ac08df74957f4f411be44b587fa5eeb74340c9b463d31f39600b07a` | kept | |
| `src/engine/testing/entry_point.rs` | `crates/rt-engine/src/engine/testing/entry_point.rs` | `82fbe6713bb43afdda2d524bcd62be0a7d8b369efb1adaf9a912d5bb0c688dd3` | kept | |
| `src/engine/testing/exchanger.rs` | `crates/rt-engine/src/engine/testing/exchanger.rs` | `614b1749ddfaeb2fcc315d58ff4f8e129ad3309561207c14b4720c868f2e2ad8` | kept | |
| `src/engine/testing/linux_perf_event.rs` | `crates/rt-engine/src/engine/testing/linux_perf_event.rs` | `ecb204662432442b17937598654dc55ebcec7760d5c2f56f18a1c80ce2948da0` | kept | |
| `src/engine/testing/mod.rs` | `crates/rt-engine/src/engine/testing/mod.rs` | `4036dde4c12f276dfdd1ba1e91ac8d6f3bf3f76f784af0677d2d01491b15ec3e` | kept | |
| `src/engine/testing/on_internal_error.rs` | `crates/rt-engine/src/engine/testing/on_internal_error.rs` | `d14ad16def7dea7bae70ad89b647f1e4214a085e83efc04f97449b35622904a3` | kept | |
| `src/engine/testing/perf_tests.rs` | `crates/rt-engine/src/engine/testing/perf_tests.rs` | `e2ec2b58e29e8c86d658177f1844ba900f24164e593a0e0a4ff875c7d7570fc6` | kept | |
| `src/engine/testing/random.rs` | `crates/rt-engine/src/engine/testing/random.rs` | `fe5e9aaae387bab02e0cf77cf7b2b5856643b8c777ad491e25e8a3491f2a9944` | kept | |
| `src/engine/testing/test_case.rs` | `crates/rt-engine/src/engine/testing/test_case.rs` | `3825bb3d243477beb2fe28eeda96652e7fc503eb32ba866664d2c435ca9d529e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/testing/test_runner.rs` | `crates/rt-engine/src/engine/testing/test_runner.rs` | `b748d636fded2cbf896f978ed8709298f80e1505ea171bd179b9d38424572d0a` | kept | |
| `src/engine/testing/thread_test_case.rs` | `crates/rt-engine/src/engine/testing/thread_test_case.rs` | `13971524ff3ac665757438a4a6145757d52e69fc75abd6213f95d0ea1c2eca84` | kept | |
| `src/engine/util/alloc_failure_injector.rs` | `crates/rt-engine/src/engine/util/alloc_failure_injector.rs` | `2bc8893afc184a26a4540603ec187defd13d747c45d62b7827580c01f5d81a7c` | kept | |
| `src/engine/util/assert.rs` | `crates/rt-engine/src/engine/util/assert.rs` | `a519de5beae6d8298ba9e98f0262f9fa7d044aa63f22f10490de7850bd56d6bf` | kept | |
| `src/engine/util/backtrace.rs` | `crates/rt-engine/src/engine/util/backtrace.rs` | `aa40bb8f683eed9366026e5dea927b59c17994629033f337fbd09b6c3f5bc93c` | adapted | uses no function that only glibc has, so it links into a static musl executable (002 FR-004) |
| `src/engine/util/bool_class.rs` | `crates/rt-engine/src/engine/util/bool_class.rs` | `09a0f91fb70c5abcc7196da0ea77a4141d57188fda86e965d28b54997d168c68` | kept | |
| `src/engine/util/closeable.rs` | `crates/rt-engine/src/engine/util/closeable.rs` | `8bc4de07dc4be661f800f950fd31d1ad781ff8f3489a350d0443f2f51228a956` | kept | |
| `src/engine/util/concepts.rs` | `crates/rt-engine/src/engine/util/concepts.rs` | `1a3656a4b78c8fbce42a4121df39a7c06878052c65663274a6b6015657ffa345` | kept | |
| `src/engine/util/conversions.rs` | `crates/rt-engine/src/engine/util/conversions.rs` | `40e03fb49bdd8e867a48d277b53f01afe7ffab9fe30f3322f607dc3b5a00b5b3` | kept | |
| `src/engine/util/critical_alloc_section.rs` | `crates/rt-engine/src/engine/util/critical_alloc_section.rs` | `82d70d052e8ba1418136d85b26742a9389707a1c2715dacd28048cf44939e7bb` | kept | |
| `src/engine/util/defer.rs` | `crates/rt-engine/src/engine/util/defer.rs` | `cce2c9f768a0d04fb7febd81e3562e9963605cd1c3e12d0cbb6227e642c67faf` | kept | |
| `src/engine/util/eclipse.rs` | `crates/rt-engine/src/engine/util/eclipse.rs` | `d8b03801a78c3ec2010c2cca435129d8fb5cd08ef689401859a62767da4ea687` | kept | |
| `src/engine/util/exceptions.rs` | `crates/rt-engine/src/engine/util/exceptions.rs` | `dfea8d5342efc8098021f0cfd1b4aba7e7c45576507bb0cdf6814f7ae04b623b` | kept | |
| `src/engine/util/file.rs` | `crates/rt-engine/src/engine/util/file.rs` | `a168c31ca1abc994a46dd81ed359b463401694e159c2860494a4a4936778d620` | kept | |
| `src/engine/util/function_input_iterator.rs` | `crates/rt-engine/src/engine/util/function_input_iterator.rs` | `31208e2713e3a864fb26e9458925721431a342c1e206dbac1b071787acb38294` | kept | |
| `src/engine/util/indirect.rs` | `crates/rt-engine/src/engine/util/indirect.rs` | `a6a63119ee559275465e069f4dbcb41e325ddce698acfafb7ee5e5e31fb1369a` | kept | |
| `src/engine/util/initial_exec_tls.rs` | `crates/rt-engine/src/engine/util/initial_exec_tls.rs` | `9ad1a81da81e224726ec36995ebe64cc951a4404c4c7fe779ea79e377ca6f46f` | kept | |
| `src/engine/util/internal/iovec_utils.rs` | `crates/rt-engine/src/engine/util/internal/iovec_utils.rs` | `73f5ac7a472939dc43f57582159c02db6508525976c57910a84d6a9efda29ff0` | kept | |
| `src/engine/util/internal/magic.rs` | `crates/rt-engine/src/engine/util/internal/magic.rs` | `4d9a4f34b3b8dc0939b29f11631ee5c19d5ffc53fe3cc5ee54f384b1b14fb631` | kept | |
| `src/engine/util/internal/mod.rs` | `crates/rt-engine/src/engine/util/internal/mod.rs` | `7f175c40ee495ad32c46811a6e595442e8af0c260c86874c481f5a7b1bd6ba8b` | kept | |
| `src/engine/util/iostream.rs` | `crates/rt-engine/src/engine/util/iostream.rs` | `eca2ff4cce5e7ecb3fc411f55787ce786762cf8e779890c1b90285da161979e7` | kept | |
| `src/engine/util/is_smart_ptr.rs` | `crates/rt-engine/src/engine/util/is_smart_ptr.rs` | `843816cb23cf5246f9df88ccf6866eb1e9c2450999c98abcee9106bac3c28f2e` | kept | |
| `src/engine/util/later.rs` | `crates/rt-engine/src/engine/util/later.rs` | `c01097f2b33ca505d043e2439b01e8afe87088d667ec5809e75b10323bff5831` | kept | |
| `src/engine/util/lazy.rs` | `crates/rt-engine/src/engine/util/lazy.rs` | `ded6337c80150f16fb23417117a0716823bc21906a01adc6e78eb1eb0779377b` | kept | |
| `src/engine/util/log.rs` | `crates/rt-engine/src/engine/util/log.rs` | `b8436e3655d1b19bf399db9a7c97339af248e9a0ea7e41aee2efb61c24f921b4` | kept | |
| `src/engine/util/log_cli.rs` | `crates/rt-engine/src/engine/util/log_cli.rs` | `782c96b88488fd6ec6422000f065994089a60e484a55232a2ed37f57c08a7052` | kept | |
| `src/engine/util/log_impl.rs` | `crates/rt-engine/src/engine/util/log_impl.rs` | `ee2ad7d7f4c99c5ad37e91e35e92ae79954abfd9f517963035b48bd078fcfa22` | kept | |
| `src/engine/util/memory_diagnostics.rs` | `crates/rt-engine/src/engine/util/memory_diagnostics.rs` | `6c577f8975c5975af5cf17cadf6bcd330b7fea753472814709fd340e4e0f2c53` | kept | |
| `src/engine/util/mod.rs` | `crates/rt-engine/src/engine/util/mod.rs` | `58ec8ba27e3827aeff913f5bdad22e83e67c81e81eccd3c684c390d5503c9b13` | kept | |
| `src/engine/util/modules.rs` | `crates/rt-engine/src/engine/util/modules.rs` | `8fb67bfd971bb6a12ec9b344c5a6386362b31b2da4450513414ee083a510ed35` | kept | |
| `src/engine/util/noncopyable_function.rs` | `crates/rt-engine/src/engine/util/noncopyable_function.rs` | `9f6c4e0d10f75b3ea890fdf91bbbdc1544028d26f3e684a3fd87af94e450c170` | kept | |
| `src/engine/util/optimized_optional.rs` | `crates/rt-engine/src/engine/util/optimized_optional.rs` | `ade9392a14fc43d6bba5009d3a5bd608c2373d7496d65aea61f5f973650c131c` | kept | |
| `src/engine/util/print_safe.rs` | `crates/rt-engine/src/engine/util/print_safe.rs` | `59e7e70efc1cfd86ded2bf97cf40a24e0c3e16d39d8d2332d11561730f4ba26d` | kept | |
| `src/engine/util/process.rs` | `crates/rt-engine/src/engine/util/process.rs` | `11531189a889488cb5646b489900cd1b4735cbd7b5c628e792e047118a9ea3bc` | kept | |
| `src/engine/util/program_options.rs` | `crates/rt-engine/src/engine/util/program_options.rs` | `c5acd5fceed4848777421f597ff091e8fad0fc0714e3d731ebbbbc37893e9bba` | kept | |
| `src/engine/util/read_first_line.rs` | `crates/rt-engine/src/engine/util/read_first_line.rs` | `297deafe969dcfee9d5d46c76e0b9f04b02c63cd1a1e6070e914ed0b7763b90e` | kept | |
| `src/engine/util/reference_wrapper.rs` | `crates/rt-engine/src/engine/util/reference_wrapper.rs` | `72f79842825be3980fa4bbc7f9675862c2c373f49c1252d9a051a980ef1425ca` | kept | |
| `src/engine/util/sampler.rs` | `crates/rt-engine/src/engine/util/sampler.rs` | `e785b0610c84a06d50ff1dd81c8e2d4f74f1b83c26bf451c83c789c26eda1dba` | kept | |
| `src/engine/util/shared_token_bucket.rs` | `crates/rt-engine/src/engine/util/shared_token_bucket.rs` | `1c9d27afeeeca2b37e3f29be7a1f8b3f86392330342bf2e8100a5e9787715c01` | kept | |
| `src/engine/util/short_streams.rs` | `crates/rt-engine/src/engine/util/short_streams.rs` | `790fcf7485594e407b3d75c53ea0bf30170f24a9355b62230acfa0405efe365a` | kept | |
| `src/engine/util/source_location_compat.rs` | `crates/rt-engine/src/engine/util/source_location_compat.rs` | `dee8aaa6a81b87d2cc3681f0faf355e8e169487510e5ddc07d4390c542f24688` | kept | |
| `src/engine/util/spinlock.rs` | `crates/rt-engine/src/engine/util/spinlock.rs` | `807e636f2a5b01b80c74f1e3ad34cdbfd02360cd1c88768a74a8c90854e5ddac` | kept | |
| `src/engine/util/std_compat.rs` | `crates/rt-engine/src/engine/util/std_compat.rs` | `dfff784a7fbdf199ee6207adcecf735c5223a98bf1a4e9337ab40514ceca90ad` | kept | |
| `src/engine/util/string_utils.rs` | `crates/rt-engine/src/engine/util/string_utils.rs` | `f3177b9112aeff49ebbc5367e8efcf1823503c60557e5a05bb5c9fa39beddc9e` | kept | |
| `src/engine/util/tmp_file.rs` | `crates/rt-engine/src/engine/util/tmp_file.rs` | `0865918167a8ea9a20dc4660dbda04a8871e8d73b060127647b352cc517c972f` | kept | |
| `src/engine/util/transform_iterator.rs` | `crates/rt-engine/src/engine/util/transform_iterator.rs` | `05cfc0b62f3439c9c9225021c306d9e4a3d4761a7399f7d009deeadf129b7e78` | kept | |
| `src/engine/util/tuple_utils.rs` | `crates/rt-engine/src/engine/util/tuple_utils.rs` | `1c411a8420d202f0ab91bc8e16793fd34f0ed6a1450fdf90494f2e456be3ad7a` | kept | |
| `src/engine/util/used_size.rs` | `crates/rt-engine/src/engine/util/used_size.rs` | `6bc15f63f657de7cffa08e0d39abcf0fcecc4dce4403747a0c294dd58af037dc` | kept | |
| `src/engine/util/variant_utils.rs` | `crates/rt-engine/src/engine/util/variant_utils.rs` | `05ede3e1d7430443a1810d88da6e422f6bf1fabe04e0aeb6c190e4d558f75cd4` | kept | |
| `src/engine/websocket/common.rs` | `crates/rt-engine/src/engine/websocket/common.rs` | `c026049df3e2a270bff86d2fc02c09e59247bdb5cfe53e4514ac681c8507889b` | adapted | the handshake's SHA-1 (RFC 3174) and base64 (RFC 4648) written in Rust instead of gnutls, so the WebSocket server stays without the feature tls (002 FR-003, FR-025); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/websocket/mod.rs` | `crates/rt-engine/src/engine/websocket/mod.rs` | `894a4bcf9faf6002db4b9846a261505eb32223292dbf619841428a3d5df4b70e` | kept | |
| `src/engine/websocket/parser.rs` | `crates/rt-engine/src/engine/websocket/parser.rs` | `d9294dc94a537bc07e8becc0f7817d1c94e2c06bf466158c25dea2aabe04c3d3` | kept | |
| `src/engine/websocket/server.rs` | `crates/rt-engine/src/engine/websocket/server.rs` | `bfabf163e3684ed70b4f24bd494537c9f0d1988fd10c654d6e695c7c22fc754a` | kept | |
| `src/lib.rs` | `crates/rt-engine/src/lib.rs` | `b7be05e959050f42af19f86bc7df5980f225f632521830e757289790a8fd5b9c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/abort_source_test.rs` | `crates/rt-engine/tests/abort_source_test.rs` | `7a988e73587f93444c487d8f134fa1f98c7a89ce46da96411681ca45b7d2eda0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/abortable_fifo_test.rs` | `crates/rt-engine/tests/abortable_fifo_test.rs` | `656ae198c4f9e248fb41895a98bc1c378e74f8d93603005ae2634406b1aa9881` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/alien_test.rs` | `crates/rt-engine/tests/alien_test.rs` | `16dc3afdcd10ddf14f90f55150289c0946ad2d81a9bac8c45f9bbb195818f177` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/alloc_test.rs` | `crates/rt-engine/tests/alloc_test.rs` | `68c3225d58a7c126f56a4c2d163591f5416ba5256a95cb573fc732b79ec2603c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/allocator_test.rs` | `crates/rt-engine/tests/allocator_test.rs` | `4a338df032cbc57d9258ae719d63f756927354047965ff73b5dbc06628c93abb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/app_template_test.rs` | `crates/rt-engine/tests/app_template_test.rs` | `f85aa48be43e2926436765affc386024cdf282a81481d19faec77b2f153454bb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| — | `crates/rt-engine/tests/c_allocator_glibc_test.rs` | — | new | |
| `tests/checked_ptr_test.rs` | `crates/rt-engine/tests/checked_ptr_test.rs` | `91a028281f275087a6dca250234f2a09fcd476dcde1db6ece73b896f90e075c9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/chunk_parsers_test.rs` | `crates/rt-engine/tests/chunk_parsers_test.rs` | `061bb02ab01fba1c8414faadaf79fcc27b2b0ac2345bb04a1b56e169b867570e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/chunked_fifo_test.rs` | `crates/rt-engine/tests/chunked_fifo_test.rs` | `9840eabd56f0467c4da323e5c67affbeef604cf76ce5b91a0eca12291e766f0a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); the comment and documentation of a benchmark that never compiled in the source were removed; per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/circular_buffer_fixed_capacity_test.rs` | `crates/rt-engine/tests/circular_buffer_fixed_capacity_test.rs` | `99eb7cdb0ef19116bb193d7a25447a234fc55df3e654f3b573ea9b57389cb6e0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/circular_buffer_test.rs` | `crates/rt-engine/tests/circular_buffer_test.rs` | `95c40535729d0a7263d52f456701e462ceb24fd90eca8156b06d18bfb49200d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/closeable_test.rs` | `crates/rt-engine/tests/closeable_test.rs` | `a0f95d330f9894a2d9a665a1edb36b657cf5cceefbbe98e188e6f9f1049c0deb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/common/api_json.rs` | `crates/rt-engine/tests/common/api_json.rs` | `6b78969e3cd31ea1ad94f76ee4b2cc738465537d3f68f35881aa8ab138c7b06a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/closers.rs` | `crates/rt-engine/tests/common/closers.rs` | `d452bf17be3eadfd794d7a2a084b116fe63dc5ec7c3eb2aaf97ac11162e7a7e5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/cov_net_tcp_session.rs` | `crates/rt-engine/tests/common/cov_net_tcp_session.rs` | `5f4821a9af8351c53b5c6fcb4d1e0ba7104cca4229c33422f55c64d05ad29aab` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/cov_net_wire.rs` | `crates/rt-engine/tests/common/cov_net_wire.rs` | `6516e17932f9136a27d365eb6b7efad04bef59991384d970f461eb17d40c9441` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/expected_exception.rs` | `crates/rt-engine/tests/common/expected_exception.rs` | `ced54d6c0bb02d523f7f8518ccc1e0a8b8d7816d723d71ff42f2705fa82a7f3d` | kept | |
| `tests/common/fault_program.rs` | `crates/rt-engine/tests/common/fault_program.rs` | `f33bc08d3c16f730fcac88f9ccf01ded1672b975d5e4bc5f39ddeb982e558b43` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/fs_kind.rs` | `crates/rt-engine/tests/common/fs_kind.rs` | `afdb22c7544da44be52a092f8c0b866c5df04c120467718fcc1bc11f40f5e2f6` | kept | |
| `tests/common/loopback_socket.rs` | `crates/rt-engine/tests/common/loopback_socket.rs` | `81d1c70c30c85cdea72bb103ecc8357f7e51ff0c7cc513fdb9539ce6826920f4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/minstd.rs` | `crates/rt-engine/tests/common/minstd.rs` | `21c62ef4c967cc2f7a501432a162314dd122b4a4676127a91daf37521b58f485` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/mock_file.rs` | `crates/rt-engine/tests/common/mock_file.rs` | `43defd1f4205e5db0971d5211b234a71fb8b22570ef58bfb2033ab6c0335ee80` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/stop_signal.rs` | `crates/rt-engine/tests/common/stop_signal.rs` | `2c3e2e4758b60bcc8e7d61b83d6ce939328d7795853d346dacee6bd7a34d3be6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/syscall_faults.rs` | `crates/rt-engine/tests/common/syscall_faults.rs` | `b4d8ac2475fdd192a90d8427a1a04cbcc7a44e44df77a4100304854672590fad` | kept | |
| `tests/common/tl_generator.rs` | `crates/rt-engine/tests/common/tl_generator.rs` | `59ae3100bfba3bce537c5c0959abd5e43b1a21c2eb60b8fc784826d756414509` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/tls_certs.rs` | `crates/rt-engine/tests/common/tls_certs.rs` | `5135daa9fdc1aa17a83b6d77c0666b0ce92dbbd4fbe334c8aed65c4ad6f88e3d` | kept | |
| `tests/common/tmpdir.rs` | `crates/rt-engine/tests/common/tmpdir.rs` | `3a9194f98f7f3e72041f7adbe230fe6158c63d39b2645a39f02149b2aa396836` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/common/ws_raw_client.rs` | `crates/rt-engine/tests/common/ws_raw_client.rs` | `0db85cf23ab03379412762f6a9e76a4224ecd6d82419ee9d3cf6b9397f480ed5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/condition_variable_test.rs` | `crates/rt-engine/tests/condition_variable_test.rs` | `34045491eb3eadabf10a014c652de89c3012e6da6b7db9b626dd6624a0e6a754` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/connect_test.rs` | `crates/rt-engine/tests/connect_test.rs` | `c939516cb072a0f09c0bd694c3dc178cac6b7949aa3d7b2a68cdd18368fe119d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/content_source_test.rs` | `crates/rt-engine/tests/content_source_test.rs` | `489c575d0b878a936e267a0f8fc7be6e865c0f483cdcf620cad0f11fb79eb570` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/coroutines_test.rs` | `crates/rt-engine/tests/coroutines_test.rs` | `3f33ebe28cc084a359d9eab681a37a2ac292edc3d5d268499c64e0f50cc5e6d1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_blockdev_xfs_test.rs` | `crates/rt-engine/tests/cov2_blockdev_xfs_test.rs` | `71fa11fa9a438ca40de3ef39931fd29803b7ec087e15896fd4a938c93efeb497` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_dns_test.rs` | `crates/rt-engine/tests/cov2_dns_test.rs` | `15cef5352179ded0f67ea6ff7627db1b699e16f1f0eab171147973b3101512f9` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_eventfd_test.rs` | `crates/rt-engine/tests/cov2_eventfd_test.rs` | `c614d04adabf35ba396df2a2e822c5bc3c88b2da8723e67955262e7124f8e665` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_execution_stage_test.rs` | `crates/rt-engine/tests/cov2_execution_stage_test.rs` | `15da1c0a86c9e38bc29fd608e448200079449979f5916dd34c61046c061a982f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_http_parsers_test.rs` | `crates/rt-engine/tests/cov2_http_parsers_test.rs` | `30c367a59492eb23da7862aee4b3ed600a8c5385920209092864c7f9f27eec08` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_metrics_api_test.rs` | `crates/rt-engine/tests/cov2_metrics_api_test.rs` | `9be645525047e3cdcb178d1fc07e05d6a4240a1e5f5d5fc55c4d572ced09349a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_parser_support_test.rs` | `crates/rt-engine/tests/cov2_parser_support_test.rs` | `7f603c45f92cb5863b23922f1b63a2812f49c34c2075e8bd6a440b642a7bafe1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_pipe_ticket_buffer_test.rs` | `crates/rt-engine/tests/cov2_pipe_ticket_buffer_test.rs` | `53cb83114dadea027311e8bee6c67928cc72c4abd6e59eeeb7c1a5d32dcfc39e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_pollable_fd_test.rs` | `crates/rt-engine/tests/cov2_pollable_fd_test.rs` | `ebc2825d8dbb6015717a52b78a9acdeecc35b411dde2b1f2f06afdd7f78f8196` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_posix_sockets_test.rs` | `crates/rt-engine/tests/cov2_posix_sockets_test.rs` | `7f236180661486e79c78576ffbf246e758d448aa94a44734bd5a52d2fa800c1d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_semaphore_test.rs` | `crates/rt-engine/tests/cov2_semaphore_test.rs` | `d1d2a0e20c4b9fbb5af487330dbd9511e9e51b6a146749595e073d7a6f57bf8a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_shared_ptr_test.rs` | `crates/rt-engine/tests/cov2_shared_ptr_test.rs` | `02e231b19834a0d4d66a9194ab97f8fc31367e046ad01a75b99f9b2905601501` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_sstring_test.rs` | `crates/rt-engine/tests/cov2_sstring_test.rs` | `fcef10ac41e021d6a76b2cd33a38d1dcaec944f9453ada7d1e07165c2d9ddf29` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov2_tls_test.rs` | `crates/rt-engine/tests/cov2_tls_test.rs` | `5ffd72abf2560f0a7600e67269fe97af6aeec8a7172b98d8ea898555501ed49d` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_uname_config_test.rs` | `crates/rt-engine/tests/cov2_uname_config_test.rs` | `7013a2688484fa42722485d1cfd6a9a711d8ba4352d85586e279cebacf551155` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_containers_test.rs` | `crates/rt-engine/tests/cov3_core_containers_test.rs` | `62a5642f428eb60b2cd70d7c7e6542d7fbb2c71d12f78e308a56b264e43a04ae` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_disk_config_test.rs` | `crates/rt-engine/tests/cov3_core_disk_config_test.rs` | `8be1b92aeef43d246b9d591833170ca8ac266cb2e1a5a310cd98b18469bb6f4e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_fair_queue_test.rs` | `crates/rt-engine/tests/cov3_core_fair_queue_test.rs` | `ca2f1068800d155a89a5b171c1b312d528dea1830b8d7f6030789568d55c2557` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_future_test.rs` | `crates/rt-engine/tests/cov3_core_future_test.rs` | `cb72f999ef6b6f7307560ccf4f216d09d72462919661561ca68eb994c5d792d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_io_metrics_test.rs` | `crates/rt-engine/tests/cov3_core_io_metrics_test.rs` | `46361830924ccc5b5b771bc46921fbfa9d983538950449e29493d5ef38b94cff` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_iostream_test.rs` | `crates/rt-engine/tests/cov3_core_iostream_test.rs` | `3475fa8c02261363e2e93123f5991d5607d8982fd116348fdac2e8aeffccc542` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_metrics_test.rs` | `crates/rt-engine/tests/cov3_core_metrics_test.rs` | `768e137d6531f303cc7ab0d7557a12ea385ded141581511a51672e86dcf1189a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_pollable_test.rs` | `crates/rt-engine/tests/cov3_core_pollable_test.rs` | `9de3805b2539115bfd20fda6614b79927c108bfdba52504e99f0a85fef2a8c63` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_reactor_test.rs` | `crates/rt-engine/tests/cov3_core_reactor_test.rs` | `24efd26d34e96cfa953d4fcb3484ec9e0baa4546a79e2d9a7e6ac015f895916b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_sg_specific_test.rs` | `crates/rt-engine/tests/cov3_core_sg_specific_test.rs` | `b52f2cfb89abf5e39d3ffe1a396d72f7e4f3482c236a0d932bb6a17139b8431f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_stall_detector_test.rs` | `crates/rt-engine/tests/cov3_core_stall_detector_test.rs` | `40f4240786054c63ecd3b33edd3adbcb8d786c93399a72178f585dec7335791a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_core_startup_options_test.rs` | `crates/rt-engine/tests/cov3_core_startup_options_test.rs` | `7a5ebd3ce4a1fc2ff432a8f106118625b77ddd696be478b63e8da412eb538a61` | adapted | no longer expects the `scollectd` logger, removed with collectd (002 FR-003) |
| `tests/cov3_core_yaml_test.rs` | `crates/rt-engine/tests/cov3_core_yaml_test.rs` | `56048c672dea1ad4e8fd63fa8d30943f5f8604a5fec50fc41de2696a1d8f5406` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_http_content_source_test.rs` | `crates/rt-engine/tests/cov3_http_content_source_test.rs` | `d9951b7f24413d06b2a8cd5d7995edecfbcb24c5d612d1c590cd53c20c64b4bf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_http_parsers_test.rs` | `crates/rt-engine/tests/cov3_http_parsers_test.rs` | `d7629a31091cc451d4d71a29b635d4ec7cb643254bcfd5ab1feb18e92835094b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_net_dns_test.rs` | `crates/rt-engine/tests/cov3_net_dns_test.rs` | `9cda4188f458f8b27e21c18e6704c7356790949f8b94d48fb56212ce7273d108` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_native_virtio_test.rs` | `crates/rt-engine/tests/cov3_net_native_virtio_test.rs` | `6352d1e80cfab8c12fbe1215d973bbae105f262c0213a9a78bc51c1421021b38` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_net_posix_test.rs` | `crates/rt-engine/tests/cov3_net_posix_test.rs` | `06c4b4251269578ae7054af8ef84c2693d51c5cc2e2b2ad21ce0bfbbd8ed262a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_net_tcp_giveup_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_giveup_test.rs` | `a52ba3daecb21b5501f4b5d838423a9f7ca85a0ec450fbcb81b6db6e07f49d82` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tcp_one_shard_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_one_shard_test.rs` | `9f20c3eaafa731443d24da173cc9d8f596b60872de4a3f8a46b77abe87d36f8d` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tcp_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_test.rs` | `10e0dfb71f2ab990f86a22ac7e3a1607e046cdd22c04b6ae2e6d6e923179b57e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tls_test.rs` | `crates/rt-engine/tests/cov3_net_tls_test.rs` | `c9a89ee6d5d408497cf9ef6c1ac550d9fd02a0627bcd56d602e3c804d0ebbd29` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_types_test.rs` | `crates/rt-engine/tests/cov3_net_types_test.rs` | `00e76842985c270b9adb3cac5b2209dcccc4053cf45650422033b1ef5b8ea721` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov3_net_virtio_test.rs` | `crates/rt-engine/tests/cov3_net_virtio_test.rs` | `9b0823de012936bf2fb9a7efbd6552ddc4e8ba1805b33e347b0446dbf93a5246` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_rpc_lz4_test.rs` | `crates/rt-engine/tests/cov3_rpc_lz4_test.rs` | `77e63be8d8b9f58233e09c4e571c85f319481e45e0a87889e2a9ecda3c293ed2` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_websocket_test.rs` | `crates/rt-engine/tests/cov3_websocket_test.rs` | `3efb7481db132640062f5bff9783e27a5f966394b1780cde912feecc869d6afd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_err_disk_test.rs` | `crates/rt-engine/tests/cov4_err_disk_test.rs` | `58fe05f51769783f02f283c714dee47e8294411cb72a458e5460ba07c23c3330` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_dns_test.rs` | `crates/rt-engine/tests/cov4_err_dns_test.rs` | `9c9fd3ca4b232f3f2815cb9a20cc65cc2be853f07c99d571617be003c844c0e5` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_net_test.rs` | `crates/rt-engine/tests/cov4_err_net_test.rs` | `87e29a7db65ff094f9eb2f278a1e1a4b00d29dccc8e89722c755071c7847628d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_tls_test.rs` | `crates/rt-engine/tests/cov4_err_tls_test.rs` | `5321f1d566f5880c63cfd91ccb94db763a3fde23ebc4e194b26cfb7003fda3a3` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_alien_test.rs` | `crates/rt-engine/tests/cov4_rest_alien_test.rs` | `812f858677798c8db8f6e952f9db331f187839549111c324c59c6758c36e5d19` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_app_test.rs` | `crates/rt-engine/tests/cov4_rest_app_test.rs` | `1fed77b682f3edef82ad265bb2b7134bbaa1263f3c19e4b813c7aeb61ed16c14` | adapted | the case of an invalid collectd address left with collectd (002 FR-003) |
| `tests/cov4_rest_containers_test.rs` | `crates/rt-engine/tests/cov4_rest_containers_test.rs` | `e7bc2f5f2dfd78178827aec043f089324b9fb875cdda07564c472a5411cce1dd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_content_source_test.rs` | `crates/rt-engine/tests/cov4_rest_content_source_test.rs` | `cbee277a249ef967ecb77bf295b373584af6e0167a62471d34b4c377fdfd6082` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_coroutine_test.rs` | `crates/rt-engine/tests/cov4_rest_coroutine_test.rs` | `a69626827a793ebf7d68b6c86a1b273701811d6833f5a426c8a28c608a0be14e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_expiring_fifo_test.rs` | `crates/rt-engine/tests/cov4_rest_expiring_fifo_test.rs` | `6cfc19f1044119f42b02df89ecf5641b2a8d5bf2cc8cb6b6d816598ad22b7429` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_file_test.rs` | `crates/rt-engine/tests/cov4_rest_file_test.rs` | `ec7a8493995c252d4916304117a2b9a887dca6e39bd4b7a4fcc7a33f80ce8acc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_fsnotify_test.rs` | `crates/rt-engine/tests/cov4_rest_fsnotify_test.rs` | `1af4061d8104b92066ee07c08ed68455fd867a5b9ec4f5f76ce1b411d0ed877f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_fstream_test.rs` | `crates/rt-engine/tests/cov4_rest_fstream_test.rs` | `921541be0e315dfdfe067361775ada2cf3cdc86c491882a650e06e74b2079f18` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_gate_weak_test.rs` | `crates/rt-engine/tests/cov4_rest_gate_weak_test.rs` | `d541bfce262cbb906b7bcff84ee369954b56242084d6a790e60671d9321bd615` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_io_group_test.rs` | `crates/rt-engine/tests/cov4_rest_io_group_test.rs` | `136d01f3e9283b53c2281eac53a42003bcfae2ee5bcd5cad994d13e51011e3d9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_io_intent_test.rs` | `crates/rt-engine/tests/cov4_rest_io_intent_test.rs` | `f1bb5aed1607c131ffb916464cceddf8352b895e1d659247a54c5c0038e9d079` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_regex_test.rs` | `crates/rt-engine/tests/cov4_rest_regex_test.rs` | `ce71e3d4095a12bcaaea36e090d7cf2a6345b2ae985573bfef0e0133b04e647f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_sched_test.rs` | `crates/rt-engine/tests/cov4_rest_sched_test.rs` | `9c8db89516f552e9f2b0f60da4a50760896c7f66ff5142b9b659512a2e1216b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_short_streams_test.rs` | `crates/rt-engine/tests/cov4_rest_short_streams_test.rs` | `2e9af04434f1bd3d5b397c0ad731666555d157526b8ac0bc88e7adc33e0c47f6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_small_utils_test.rs` | `crates/rt-engine/tests/cov4_rest_small_utils_test.rs` | `09c347ef078217ec5e6370436550c6003ed4fe8da448cdd911860a0515a51698` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_thread_test.rs` | `crates/rt-engine/tests/cov4_rest_thread_test.rs` | `fac16bd4aaacd596227b5ab6374c932ccec81d5bc204fbd626faa080bc89ddde` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov4_rest_websocket_test.rs` | `crates/rt-engine/tests/cov4_rest_websocket_test.rs` | `fb6eefd4acc42f94b3c33f49589f74f79e22c3b6dd440844bf8c3d6c7c0b0fbe` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_core_bits_test.rs` | `crates/rt-engine/tests/cov_core_bits_test.rs` | `c2d706f1c7a03b6177389a068ab181108b9587a7ab704e78cfa9bda12a8467a8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_core_small_test.rs` | `crates/rt-engine/tests/cov_core_small_test.rs` | `b9f139243e5972302bad1c04b591c7dff45eccd3e575582e75d088e315686ce3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_file_test.rs` | `crates/rt-engine/tests/cov_file_test.rs` | `2f807bd3c9fcb82e7f162105b57e897b0f568c49f9d02488bb8972d8a79c39e1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_future_test.rs` | `crates/rt-engine/tests/cov_future_test.rs` | `2f303421c5211ce136816f54934f029d6ad124c57b3cf8ba1ec7afde30221936` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_httpc_client_test.rs` | `crates/rt-engine/tests/cov_httpc_client_test.rs` | `179e8566308608c68ad425cb81fe890117785fa36457a7a390a87ed2f39f06a6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_httpc_server_test.rs` | `crates/rt-engine/tests/cov_httpc_server_test.rs` | `273043963a630e48a52053d628373e7544e4bf48e8e30d2c5470fc405ea4d08f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_io_queue_test.rs` | `crates/rt-engine/tests/cov_io_queue_test.rs` | `2c3126e12443bcbe3ccc4d7f918e36643c743e47a7ea8b8b1269b8b76abb73f0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_log_test.rs` | `crates/rt-engine/tests/cov_log_test.rs` | `4f28fc23ef382e621ccbf1342eae106b2077cccd6a52817ce98769b1974d0b9a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); the registry test holds the output lock that the settings test holds (fix log); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_memory_controls_test.rs` | `crates/rt-engine/tests/cov_memory_controls_test.rs` | `6943b6a67ab096af96777a55427e88a22c4d5758c3c2ece2aea8648ddb2011ad` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_memory_entry_points_test.rs` | `crates/rt-engine/tests/cov_memory_entry_points_test.rs` | `b92c5e8eab564d823d3d5caa0846e3f47248511422cc7f9dc3ee52adbc05eefc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_memory_test.rs` | `crates/rt-engine/tests/cov_memory_test.rs` | `14798b9f357f34c69f28a1f56a0a1e8db0461d8e4447e07ec526efda86d2592a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_callables_test.rs` | `crates/rt-engine/tests/cov_misc_callables_test.rs` | `09d6d534408f8ca3a2b0935e9ffefb1b8135922fbdbc975dfc9595b66b6613c4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_coroutine_test.rs` | `crates/rt-engine/tests/cov_misc_coroutine_test.rs` | `87207a0c9d37c0caca84f0ac9dca8392977a8fb488fd1475f97c3ebe86647ab0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_http_routes_test.rs` | `crates/rt-engine/tests/cov_misc_http_routes_test.rs` | `73869f93b8747c41142f1272393a25ee66e27a0c16e048618f827de00fb12870` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_http_server_test.rs` | `crates/rt-engine/tests/cov_misc_http_server_test.rs` | `554e6eb209156df627245fa99655f815bbb0fbff34650067ac2e0dd843b415a8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_json_test.rs` | `crates/rt-engine/tests/cov_misc_json_test.rs` | `258da7f7ae43ed6a5f2bf9e09d4a3035709ea6eb5de084cd0375218c784fe3c1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_rpc_types_test.rs` | `crates/rt-engine/tests/cov_misc_rpc_types_test.rs` | `c0aa30ea47f209c153352eafe8d01187be9b1cabfe784bdfc805f954b8807ce0` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_testing_test.rs` | `crates/rt-engine/tests/cov_misc_testing_test.rs` | `ac21d987906ac19d941facaf4ac10d24ed28b39575c222360411d1e812062b3e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_util_io_test.rs` | `crates/rt-engine/tests/cov_misc_util_io_test.rs` | `9c350a25117aa8aaf0b0a50b06d145ad521366db84687e20c78c8f7c61446ac1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_util_test.rs` | `crates/rt-engine/tests/cov_misc_util_test.rs` | `3847e04a5ce0d6f24d198cea587b2c9e38518314650714f1a77f126f30ed369d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_misc_websocket_test.rs` | `crates/rt-engine/tests/cov_misc_websocket_test.rs` | `250680b8de9f2f114c66039b851f998cc5bad6110754d13612242a563a11123f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_net_dns_test.rs` | `crates/rt-engine/tests/cov_net_dns_test.rs` | `cac62368681bca912b6291b3b08c58b8844ddcf6ff1d701ad05ee2648ad589bc` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_inet_test.rs` | `crates/rt-engine/tests/cov_net_inet_test.rs` | `219680a71f7e3e208a5d50ebee59ddfd000ecac9b68fce8bac901dea2f6fe3ef` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_net_ip_test.rs` | `crates/rt-engine/tests/cov_net_ip_test.rs` | `4945ad248a9556a99ed7049fa9947ae9547530ee6f10b6ffcf836de375343bb3` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_native_stack_test.rs` | `crates/rt-engine/tests/cov_net_native_stack_test.rs` | `f2a460b4ed03fc0e9a7f6cd0db24d4db2d30d4dc530b04cb5b5e29970c6eb01c` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov_net_tcp_test.rs` | `crates/rt-engine/tests/cov_net_tcp_test.rs` | `4e4b48bd18753beba6d59a73838928d7f903bff4aa24f2526caec0ea76441979` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_tls_test.rs` | `crates/rt-engine/tests/cov_net_tls_test.rs` | `621c23fd6532102fcfb3dcb46d42acf6a5cb0f9b5fde0e35dc2ada2341fed27c` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_types_test.rs` | `crates/rt-engine/tests/cov_net_types_test.rs` | `03af6f662ad22faffbb11664a8bb6ac6d1092febf288119141b162230e1230a3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_net_udp_dhcp_test.rs` | `crates/rt-engine/tests/cov_net_udp_dhcp_test.rs` | `81063af068c60aae67b0f2e172f8ff33a5b74fdeb0f958bbc4fc13b4af227467` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_virtio_test.rs` | `crates/rt-engine/tests/cov_net_virtio_test.rs` | `ab45bbfc97186f34a132e2dc2b90764642ec4c5224b12303d949055e4f2a34e5` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_posix_test.rs` | `crates/rt-engine/tests/cov_posix_test.rs` | `f0b655b40e488c53009817a4cd26489301ee8cb08a2f49287bc227d488b3b1c3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_program_options_test.rs` | `crates/rt-engine/tests/cov_program_options_test.rs` | `d7902bf3cb8370279d4d9fe0c995232fdf3292266f81f442ae4266ad3584445d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_prometheus_test.rs` | `crates/rt-engine/tests/cov_prometheus_test.rs` | `1efbec594da827736253e0277e39d7557a67c406a8660dc3e2092cb8c161e7ea` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_reactor_api_test.rs` | `crates/rt-engine/tests/cov_reactor_api_test.rs` | `f2348e9fc04efa61abe3e11527e3650eba5cebb7140ed87b6f38a28d5fd08fa3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_reactor_files_test.rs` | `crates/rt-engine/tests/cov_reactor_files_test.rs` | `755367a1d5eaba82106e6ee1f74968b36f67d192de068952f0c26d8682b247a0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_reactor_options_test.rs` | `crates/rt-engine/tests/cov_reactor_options_test.rs` | `6522553c25f794eac440e211dceab756f32dbd9df03cf5f80ea8f28787b2a351` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `tests/cov_regex_test.rs` | `crates/rt-engine/tests/cov_regex_test.rs` | `3192180a1a711ec6080873845bd54ade555ed64d328d996f3d80ab09f0f5846e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_resource_test.rs` | `crates/rt-engine/tests/cov_resource_test.rs` | `1d7fc1bb0176c45d34dd30f9adaeca1cee8316bb747167ed7a405fb537283799` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_rpc_streams_test.rs` | `crates/rt-engine/tests/cov_rpc_streams_test.rs` | `c8d8e7f6f8517a0dab278ee876a4409283436cd1967002cf30b7800453969344` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_tcp_test.rs` | `crates/rt-engine/tests/cov_rpc_tcp_test.rs` | `8f37aef35ba51eba872f89ec6ac57ad47fb6c202dd36c0e4e2c7194c8dcc4a97` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_units_test.rs` | `crates/rt-engine/tests/cov_rpc_units_test.rs` | `916e71596d6f526e7a1e88256ba88fbe1ed8f89e1b85e125609e64b622769830` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_wire_test.rs` | `crates/rt-engine/tests/cov_rpc_wire_test.rs` | `ca16bb6b5a829441e4d1ba748766abe5c3f590a626332eea058666314376c287` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_sched_io_test.rs` | `crates/rt-engine/tests/cov_sched_io_test.rs` | `249e3acf6ce105b866ee3168f7ea36277d016708e913ef4393941861df51932e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_scollectd_test.rs` | `crates/rt-engine/tests/cov_scollectd_test.rs` | `b34c8da2bf9b7b4e63fb8ab7d8f6df4c14900f0e75e29c6a55ec1a5774c71673` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_sharded_test.rs` | `crates/rt-engine/tests/cov_sharded_test.rs` | `57390f1369608da8a754195d56eca360164bf74ad224ebc58051e32f0e60310b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_simple_stream_test.rs` | `crates/rt-engine/tests/cov_simple_stream_test.rs` | `b3f5616c79ff513ea145964d826155fbdfe12f0758df076d8cddb7296d7d5efd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_slab_test.rs` | `crates/rt-engine/tests/cov_slab_test.rs` | `6c9d4eea50e708d65004e60ac7bdf43eec96e18a3b41404ee69f2956d929c984` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_small_utils_test.rs` | `crates/rt-engine/tests/cov_small_utils_test.rs` | `b1189583bd6940e03a2fa0e3a00cdfad9783976d59ee3f26052b36602b394a88` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_smp_resource_test.rs` | `crates/rt-engine/tests/cov_smp_resource_test.rs` | `aba47f5613fb4dc4a172bc6f48c392d5559364fcfa44f3db74021b7fed0434db` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_smp_test.rs` | `crates/rt-engine/tests/cov_smp_test.rs` | `ca031a76066490a882fc65f96b25763ef9176a5796c66494abc110c2d5bd2ff8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cov_yaml_test.rs` | `crates/rt-engine/tests/cov_yaml_test.rs` | `7575a44af03468ab1a4208b93ceb99c733fb21fae16f0a85e5f4b2209321ecda` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/cross_shard_churn_test.rs` | `crates/rt-engine/tests/cross_shard_churn_test.rs` | `e2119ab86ba64d8a131864dd031458204d9fab58462ec3a7a4670c7f69878550` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/data/api.json` | `crates/rt-engine/tests/data/api.json` | `18f024dfc9059a2455a6fa1871e7a4e721ab67b907d432c815146c8ab20ae12d` | kept | |
| `tests/data/cert.cfg.in` | `crates/rt-engine/tests/data/cert.cfg.in` | `c694a1ffea7f4f49ec3a1a229a998d3ce36077677199cf3101f24b40a75bfd44` | kept | |
| `tests/data/conf-example.yaml` | `crates/rt-engine/tests/data/conf-example.yaml` | `5bac04512ae6f640b20004837d13b0b4b226b635cbf245d55b76f46a77f18229` | kept | |
| `tests/data/dh-params.der` | `crates/rt-engine/tests/data/dh-params.der` | `39b142763b76e0111a89ba5bcfe8c3dbde794a4bc943886399f09995261783ff` | kept | |
| `tests/data/https-server.py` | `crates/rt-engine/tests/data/https-server.py` | `333592e7d554e5a1ee49b6cc653fc5f5a1f0a44043a0b9867e7e2c44b5690e61` | kept | |
| `tests/data/json2code_test.py` | `crates/rt-engine/tests/data/json2code_test.py` | `7566b524a4067800eade3d8fc027f22faab7765aacf705b932f45f1f2ba363a2` | kept | |
| `tests/data/prometheus_test.py` | `crates/rt-engine/tests/data/prometheus_test.py` | `63e89d18b9ea8cb71b1b55b96e80662acb7b03c44f20c2d60e5592398762fccb` | adapted | a free port per run and a wait for the exporter; the case that needed an external Prometheus removed (see the fix log) |
| `tests/data/tls-ca-bundle.pem` | `crates/rt-engine/tests/data/tls-ca-bundle.pem` | `1ec41b0ddbe8c6a7e1d9b4f6abbadcac6a6ec7c7e3373016762f3af8aa14ef22` | kept | |
| — | `crates/rt-engine/tests/defect_aio_eagain_message.rs` | — | new | |
| — | `crates/rt-engine/tests/defect_aio_hot_polling_starves_dio.rs` | — | new | |
| — | `crates/rt-engine/tests/defect_alien_stats_shared_bucket.rs` | — | new | |
| `tests/defect_alloc_failure_nested.rs` | `crates/rt-engine/tests/defect_alloc_failure_nested.rs` | `5afce56f1693469d9e39f4358dcf488d65dbf39ca713798510feb7d97351032c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_content_replace_sink.rs` | `crates/rt-engine/tests/defect_content_replace_sink.rs` | `50a49040273feaa55373049767a7ad5d4efb92d0567420bf51f680bc616a2bda` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_convert_decimal_bufsz.rs` | `crates/rt-engine/tests/defect_convert_decimal_bufsz.rs` | `4b4ce6e9975b86956bbb656bd67c378d8a1d138e09e1bb7020209422c861aea2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_datagram_source_length.rs` | `crates/rt-engine/tests/defect_datagram_source_length.rs` | `62fef05905f5077d167a30002e38a9694e4d4f22acf56706a77148b18836a10c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/defect_deleter_chain_recursion.rs` | — | new | |
| `tests/defect_dh_params_der_file.rs` | `crates/rt-engine/tests/defect_dh_params_der_file.rs` | `8809a16ab8bb9c3a6793357d223f41ebd1e03c9c7de733023db08bbf96f019fb` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_dhcp_reply_checks.rs` | `crates/rt-engine/tests/defect_dhcp_reply_checks.rs` | `6fb3072a64ebac1d2d41fc5e6203863b32c66911d8bfc4757fcf7f25a9b8e26e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_directory_handler_traversal.rs` | `crates/rt-engine/tests/defect_directory_handler_traversal.rs` | `188abf239c0e51f40c92129ce504bf7596a0d475dc0a6b350784e260306e2d8e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_engine_test_abort_scope.rs` | `crates/rt-engine/tests/defect_engine_test_abort_scope.rs` | `e34eac44f653e6b7c939a62b6d3cf37950ddd8906fe03c42137c55fc1a3515a4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_epoll_error_spin.rs` | `crates/rt-engine/tests/defect_epoll_error_spin.rs` | `a1455c1ba90e4233689ced0a246e59dcb235cfc2f126d5bd5875c2e56a565971` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_execution_stage_group_rename.rs` | `crates/rt-engine/tests/defect_execution_stage_group_rename.rs` | `3dec7fd4f8951871d34e6a0000009cf9b908f33aa6db758529114e3c78fa61b4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_file_handler_redirect_query.rs` | `crates/rt-engine/tests/defect_file_handler_redirect_query.rs` | `e6463f1c3ab6b418143426dda3e0ee09709d1bd5b3e68b336b4e01b40ee82ed4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_file_iov_read_at_size.rs` | `crates/rt-engine/tests/defect_file_iov_read_at_size.rs` | `6c1ae1df6575c9086ae505e24b786c039d292c64ce28a2aa90356cacc8f23c8f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_file_zero_range_per_fs.rs` | `crates/rt-engine/tests/defect_file_zero_range_per_fs.rs` | `7e0e3de81467d9636e774965655db2b834c0ea05f6762f5076d8caed2db5d6a7` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_filesystem_error2.rs` | `crates/rt-engine/tests/defect_filesystem_error2.rs` | `49e6231b1505bd1086740e49fb0020a131db93a3e4be12b599a871ccb01837b9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_forwarded_connection_no_listener.rs` | `crates/rt-engine/tests/defect_forwarded_connection_no_listener.rs` | `092f9598ace89434c21c9cf0a5a1b495b1217e19334ddd192c80d5e48693ed76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_fstream_short_write.rs` | `crates/rt-engine/tests/defect_fstream_short_write.rs` | `e810a302645dee53e7816683f608bfebaf3d21dc6575d1a710cf60b0ec1fb5dc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_highres_timer_cancel_in_callback.rs` | `crates/rt-engine/tests/defect_highres_timer_cancel_in_callback.rs` | `ddfc462b46caecf6f26ac6f61d98cfd4b63d22f0e346e94ba1418e74247f1b44` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_http_content_length_overflow.rs` | `crates/rt-engine/tests/defect_http_content_length_overflow.rs` | `e5e9d6f3e6ca3bac370d83bd5fafc3b853dfbc231838b21520395ec0386995d1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_http_request_size_limit.rs` | `crates/rt-engine/tests/defect_http_request_size_limit.rs` | `edbff59c27e4a6bd0bccb646279c3300765bb3e93609a2ac86d3c49085cbcf66` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_http_unknown_status.rs` | `crates/rt-engine/tests/defect_http_unknown_status.rs` | `549a223bdb493e3ba2cdd26e557c8a2545f89a811253772bcc560f63d60869b5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_httpd_reply_errors_once.rs` | `crates/rt-engine/tests/defect_httpd_reply_errors_once.rs` | `ab58118b847327c7ea423486eb962b0b5b37cd8677879d96062b6674bf60ee3e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_input_stream_skip_eof.rs` | `crates/rt-engine/tests/defect_input_stream_skip_eof.rs` | `807fa713ac5dd30eff3e2c92265bf3beed5217cac1a13f12fbb132844307336f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_io_class_destroyed_with_group.rs` | `crates/rt-engine/tests/defect_io_class_destroyed_with_group.rs` | `e38b895bd700c7421e8b11d3b5310b05d9f35c3ed081bd479cd85a23196ec627` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_io_group_huge_write_rates.rs` | `crates/rt-engine/tests/defect_io_group_huge_write_rates.rs` | `0d9270e7c3f9fc2769bf4f741d4845ad2d30b365df0a0bf7bef93ec5b7c0a5ed` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_io_queue_unconfigured_cost.rs` | `crates/rt-engine/tests/defect_io_queue_unconfigured_cost.rs` | `469978f4305d33c1ec53dc04b480b65f46c445c516297ef0ef0f01e0b9900316` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_io_wake_for_first_request.rs` | `crates/rt-engine/tests/defect_io_wake_for_first_request.rs` | `cf01ff2e7d52395c94422db427114f9100791789ca019377f9e2fe9747f56dd1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_ip_header_length.rs` | `crates/rt-engine/tests/defect_ip_header_length.rs` | `74f7676c6b38f9620ab6c8dcb97ae9df68b81e28acdbfbea488949300a3d1e40` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_ipv6_datagram_dst.rs` | `crates/rt-engine/tests/defect_ipv6_datagram_dst.rs` | `55fa5793b49b2d10d147955aeffedcdd26299d6fb50696f9b2b5507ca87fae49` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_log2_signed.rs` | `crates/rt-engine/tests/defect_log2_signed.rs` | `5d8ebcc0d7fd2283a112f552c7f3364d938e4110273f010e122d73a031481146` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_memory_aligned_page_overflow.rs` | `crates/rt-engine/tests/defect_memory_aligned_page_overflow.rs` | `93c07d0625c456861b6d808dfc74aff059f296b007f1883caf5a0d8e3f1c51b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_memory_calloc_overflow.rs` | `crates/rt-engine/tests/defect_memory_calloc_overflow.rs` | `88b8de2a4d8bf5a0c60c24db8ad05d19f4ee7ac75dcb317ba17e772e7576eaaf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_native_device_config_errors.rs` | `crates/rt-engine/tests/defect_native_device_config_errors.rs` | `0fdaa5e2157d7d5166cf659d0bd75fa5e336e346eba6463397e556baa48dca40` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/defect_native_stack_failed_new.rs` | `crates/rt-engine/tests/defect_native_stack_failed_new.rs` | `7172e28c2475bf29e9320ece3ff36de971c411e714791ba229251ce297112ab2` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_numa_table.rs` | `crates/rt-engine/tests/defect_numa_table.rs` | `71e553f8d1082917dabfb56de01e307fb5326137449f2304ce65048bdae1d77c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_packet_display_escape.rs` | `crates/rt-engine/tests/defect_packet_display_escape.rs` | `dfa012b2dff195ba34ca51f274703b35267256ea113b48764f8655c629c2c5fb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_reactor_busy_time.rs` | `crates/rt-engine/tests/defect_reactor_busy_time.rs` | `8e6fc68d66f2e0f831769382f2bf07f1d1e504e4d354a03385dcd4dc31538856` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_refused_sleep_no_syscalls.rs` | `crates/rt-engine/tests/defect_refused_sleep_no_syscalls.rs` | `a56d45d7e6f7c4550f5c48d7da7212787b32db936cad9a71e963d4b8efa74e8f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_remote_address_unconnected.rs` | `crates/rt-engine/tests/defect_remote_address_unconnected.rs` | `777cc27fcdabe41b2925043f310d86b99e5e08b33d301972646ae8b925a7fdf6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_rpc_missing_auxiliary.rs` | `crates/rt-engine/tests/defect_rpc_missing_auxiliary.rs` | `1b45e7bf1d5038e4547084461cdc5c0a1275a5018f31dc1e65367b1a42540147` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_rpc_sink_backpressure.rs` | `crates/rt-engine/tests/defect_rpc_sink_backpressure.rs` | `1c2997d355b569580d554b79f7b2f7cd9581ec7a1bd00097a43f8249b726486f` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_rpc_stream_end_on_close.rs` | `crates/rt-engine/tests/defect_rpc_stream_end_on_close.rs` | `0574a215e42ba938f66a7eaba87e412c8ac1ffd3dfe0d22f6b6cd52029d52ead` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_scollectd_wire.rs` | `crates/rt-engine/tests/defect_scollectd_wire.rs` | `2f463cbbbe8c052fef8c6bd65cefc1009beb2de6d9a9b69ce868096637ca3453` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_semaphore_abort_serves_next.rs` | `crates/rt-engine/tests/defect_semaphore_abort_serves_next.rs` | `18bc9c8af69eb21ce3f79a9b4eb9e22c71e27a13141c08a5ee9a64a25ccf5d99` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_server_socket_empty.rs` | `crates/rt-engine/tests/defect_server_socket_empty.rs` | `3755f1e2ff5215db009ee2239deb17153c20ffb130f341b4d98f67c72aa7d290` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_sharded_shared_from_this.rs` | `crates/rt-engine/tests/defect_sharded_shared_from_this.rs` | `ba9412c27d772aefd6c048c579c804862591078fc51b37ca1ef6938adc5a50de` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_slab_limit_new_class.rs` | `crates/rt-engine/tests/defect_slab_limit_new_class.rs` | `186a1e2d276ad72f5a350c83762474b16e312df67ed6d6f1af793dc05d893a17` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_slab_one_object_per_page.rs` | `crates/rt-engine/tests/defect_slab_one_object_per_page.rs` | `faae295e3ed15247c3bede2a9ba5aa6c8c7be630e4f751587dd6706af5eae5b2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_sleep_abortable_already_aborted.rs` | `crates/rt-engine/tests/defect_sleep_abortable_already_aborted.rs` | `45a5d3200d9bcd4c322d0f2b1951fbf57140f43627be4addcd6a2e71a3756e59` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_sleep_interrupts_every_shard.rs` | `crates/rt-engine/tests/defect_sleep_interrupts_every_shard.rs` | `f08f8ba65f56bb7188b483037f10095cddf753807a6ef2e32a7921fed2ab5c7f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_smp_batch_latency.rs` | `crates/rt-engine/tests/defect_smp_batch_latency.rs` | `7ceefc048bf031589979106d78c2c6951b01323644d800255359a8d230e4b04e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_smp_message_waits_for_quota.rs` | `crates/rt-engine/tests/defect_smp_message_waits_for_quota.rs` | `1999cb5e83d6d53c6d9c6845cef01b163965dafc6fe5b77ab9d298d82f0641bf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_smp_remote_panic.rs` | `crates/rt-engine/tests/defect_smp_remote_panic.rs` | `87945aa4b04cbf95a89212723479500b51f98e317e75b1b5cf837cba61f46cdd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_tcp_half_open_reset.rs` | `crates/rt-engine/tests/defect_tcp_half_open_reset.rs` | `942477015fca308e6a1caf32e5c20b366d8a33d47ff6e5e451e5219c136de979` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_tcp_mss_and_simultaneous_open.rs` | `crates/rt-engine/tests/defect_tcp_mss_and_simultaneous_open.rs` | `488f6f72e34557f54d47f9296b999334a428ab5607049d73863446d474677de4` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_thread_panic.rs` | `crates/rt-engine/tests/defect_thread_panic.rs` | `55f1bf26c0604a4da89db869ad043a09924d67c5fac8e1c7e824021a92039d22` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_timer_set_adjacent_deadline.rs` | `crates/rt-engine/tests/defect_timer_set_adjacent_deadline.rs` | `7787cbab13fab98524dc6b4c0629c92afb4abdad84b8793586bb8b84ad20920f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_tls_handshake_output_pending.rs` | `crates/rt-engine/tests/defect_tls_handshake_output_pending.rs` | `5ed096b0568dc78cfdfc723d5b71860465fa191526045187e4b85ddcc2c16f32` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_url_decode_hex.rs` | `crates/rt-engine/tests/defect_url_decode_hex.rs` | `cda7c9f268b1205f055cc40a963bc3c2677d709203ac847e443b97ef7491479a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_vring_completion_count.rs` | `crates/rt-engine/tests/defect_vring_completion_count.rs` | `1ca61a08933ce2064f0c41b0bde4885ea7322a52f7473a1f9671176955d7e6d6` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_websocket_failed_upgrade.rs` | `crates/rt-engine/tests/defect_websocket_failed_upgrade.rs` | `891d38cad0ad013db3b0c3cdfd13a6ea6f1857c7ac365f2238a9c3d2f71eaa7f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defect_websocket_ping_payload.rs` | `crates/rt-engine/tests/defect_websocket_ping_payload.rs` | `a35d0c5efb3ae6ca16d2459d918b7f60b1598abf2d805b9a39879f1c29398472` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/defer_test.rs` | `crates/rt-engine/tests/defer_test.rs` | `2bfc636fd663e6982d1309b9617a8c649128aa8e31a1642a49e78b60bccde363` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/deleter_test.rs` | `crates/rt-engine/tests/deleter_test.rs` | `25f09d07bda1fcfd85a7f25cfbaef82f5513b098a41345f8a307e9f63ad25f18` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/directory_test.rs` | `crates/rt-engine/tests/directory_test.rs` | `4a64791a85bbd9b8a849a0308a7660a54f91aa8b466e8953296053939b205d2b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/distributed_test.rs` | `crates/rt-engine/tests/distributed_test.rs` | `323e68f2610de9303cce193275b78383d91bad8fe10769157e3ea0c38c348d97` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/dns_test.rs` | `crates/rt-engine/tests/dns_test.rs` | `5aba4c51e1c3b01f0b30a6b965872f0570e75cb5c50df117ac9b1dca5140870a` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/entry/alien_test.rs` | `crates/rt-engine/tests/entry/alien_test.rs` | `187b3bdb63d3e95a3c45516e08c4c9a618cdf9e44e9e0b9dc1b4576076b85a7e` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/allocator_test.rs` | `crates/rt-engine/tests/entry/allocator_test.rs` | `e44f3043cabd7b3462c6174f6bea0a660099c822caeae19c41b3d4abeb27d1dd` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/app_template_test.rs` | `crates/rt-engine/tests/entry/app_template_test.rs` | `af6b874000134cae90b3adc0d92a7b3cb83750a95a5ff6aeac86057f9cfa1c30` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/cov3_core_startup_options_test.rs` | `crates/rt-engine/tests/entry/cov3_core_startup_options_test.rs` | `64ea950ce4961ed44996c76ada4e3a141dcbf2708b58b42e291f4e6b930be4f1` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/cov4_err_disk_test.rs` | `crates/rt-engine/tests/entry/cov4_err_disk_test.rs` | `a6d5a5f6d01f80605fdd0cef62c779d76f3d5e8cfb73109d45722fc74ddaf0c0` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/cov4_err_dns_test.rs` | `crates/rt-engine/tests/entry/cov4_err_dns_test.rs` | `512563877b042dc0c9b50d307a932dc4e8958163173058a86c8afd8b335fe8aa` | removed | |
| `tests/entry/cov4_err_net_test.rs` | `crates/rt-engine/tests/entry/cov4_err_net_test.rs` | `d45121fcabdff652889351436d70e98644a200d22a7ae59ef841ae9d88a78701` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/cov4_rest_app_test.rs` | `crates/rt-engine/tests/entry/cov4_rest_app_test.rs` | `be5955fcc02ca320ec4334e98c874ce97c1412453a22a26752beb881d09a6553` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/cov_reactor_options_test.rs` | `crates/rt-engine/tests/entry/cov_reactor_options_test.rs` | `db8561a45611f180bc790397560ecae24d34d7d9922b3c64f92a2065dcd3ad3a` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/defect_epoll_error_spin.rs` | `crates/rt-engine/tests/entry/defect_epoll_error_spin.rs` | `f9f18d71fec47e50d67c8554f65bb172989d539e378377ead8019b7d80427e39` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/defect_forwarded_connection_no_listener.rs` | `crates/rt-engine/tests/entry/defect_forwarded_connection_no_listener.rs` | `3cc4b5213e85f4ede7d0f9d8a88f48a18b3328a9a219fc198a7890b0936fd751` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/defect_refused_sleep_no_syscalls.rs` | `crates/rt-engine/tests/entry/defect_refused_sleep_no_syscalls.rs` | `e4d8e048a2599bbe1cb6054a41db94a369f1942542d5bbb2c641cfa49fa4d701` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/defect_sleep_interrupts_every_shard.rs` | `crates/rt-engine/tests/entry/defect_sleep_interrupts_every_shard.rs` | `c76df2f1b9430f84fb3084e37d7c5f6dcdc17684fcdeb50d6b2ad4f5baa310c2` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/defect_smp_message_waits_for_quota.rs` | `crates/rt-engine/tests/entry/defect_smp_message_waits_for_quota.rs` | `3fba5f265fe25e5cf8962eb373b9b11c3018b78a248398d22ec0890577c8313b` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/directory_test.rs` | `crates/rt-engine/tests/entry/directory_test.rs` | `ead46032428d7e22f003fe17b020b4463d12ab862251d8a5f0aa391320be0583` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/hrtimer_busy_reactor_test.rs` | `crates/rt-engine/tests/entry/hrtimer_busy_reactor_test.rs` | `08a4ebaf747856c8498a70e0e9ba70882c7529a8e91b2790aaef89265f7a5cc5` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/metrics_tester.rs` | `crates/rt-engine/tests/entry/metrics_tester.rs` | `9a3e6a10b8ec7eafc9f0d9003ef44bb38bc3ee77f771b1a5fae9bafcc15b3146` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/perf_aio_allocating_write.rs` | `crates/rt-engine/tests/entry/perf_aio_allocating_write.rs` | `c1e79d8918abdc4c9dcbb2972e7e3657d6091bd2ab19018ff421facd4bee6be7` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/rest_api_httpd.rs` | `crates/rt-engine/tests/entry/rest_api_httpd.rs` | `cff024ed76f7d475d7001475ab3fec7d84759810d892d888e3ac2dc9fc0317d9` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/scheduling_group_test.rs` | `crates/rt-engine/tests/entry/scheduling_group_test.rs` | `a61c8581ac822486a5d0da9b697cb83fe232aed5a4b53001d4cff3b2b13e1913` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/slab_test.rs` | `crates/rt-engine/tests/entry/slab_test.rs` | `be47f785f0055987e99ddd2a6c336f12a0e3a02f2ecc9649bbec877fc434c31e` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/smp_cross_wakeups_test.rs` | `crates/rt-engine/tests/entry/smp_cross_wakeups_test.rs` | `ee7675e9a1cb37861c75b78fc45417f85e13c3ff99d0f8e96d09aabad4b6e5c0` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/smp_test.rs` | `crates/rt-engine/tests/entry/smp_test.rs` | `4e8560d38dbdec8fcdf95969f0d0d8663b3866e56c8adcfd63685ce2794acd54` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/thread_context_switch_test.rs` | `crates/rt-engine/tests/entry/thread_context_switch_test.rs` | `6f65321015026846263dc8e104e63ceeb6566f30bc5d7ec60a6b38d502ea94ab` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/entry/timer_test.rs` | `crates/rt-engine/tests/entry/timer_test.rs` | `8789d490a6dcd1d0449b025776c8d82a6c5f77dadeeacad7e5503e30cf347d6a` | adapted | per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/entry/unwind_count_test.rs` | — | new | |
| `tests/exception_logging_test.rs` | `crates/rt-engine/tests/exception_logging_test.rs` | `b171c340ddd86a4baafbdc339672f0d3ed5b3d961c3405de7d7246e907879cd2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/execution_stage_test.rs` | `crates/rt-engine/tests/execution_stage_test.rs` | `009110286d391c7f5935a18c270cf64447a440a80289a647c7542c11d22682e5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/expiring_fifo_test.rs` | `crates/rt-engine/tests/expiring_fifo_test.rs` | `7005fa3b8c66d1fe92e9350bc54e5bbc644cf0c0fa88e19013d57a18813218fb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/fair_queue_test.rs` | `crates/rt-engine/tests/fair_queue_test.rs` | `8aa50f088a9eddc55d2307f2e20bbc98d7ac700b0dab8632e6250f35e717c977` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/fd_passing_test.rs` | — | new | |
| `tests/file_io_test.rs` | `crates/rt-engine/tests/file_io_test.rs` | `9482933a3056d0ed7c57d31e3a3c8265e6f03832585fd8869c47c67ff75acaa6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/file_utils_test.rs` | `crates/rt-engine/tests/file_utils_test.rs` | `56b6a465643511265e133d6013cd1166d409a46d0b43273ffac838607d475d4b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/foreign_ptr_test.rs` | `crates/rt-engine/tests/foreign_ptr_test.rs` | `431a718c6c057292513ebd715eb5e5eb2440ad5405c4c2e0a05878f02d48767d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/fsnotifier_test.rs` | `crates/rt-engine/tests/fsnotifier_test.rs` | `4d6089bb1049617d319dd33fd0dd657ab90e06b03c44e69407da5e828de98116` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/fstream_test.rs` | `crates/rt-engine/tests/fstream_test.rs` | `bcc71eac7681d74974cfb30f849c7ab5d32397a6a46035473943580c2cbc5b12` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/future_node_pool_test.rs` | `crates/rt-engine/tests/future_node_pool_test.rs` | `3ca1e0120d70a897926f3f4bf034caf34da3a3991aae94d618344bf3ce322d12` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/futures_test.rs` | `crates/rt-engine/tests/futures_test.rs` | `991b03c6e2af713de3bf60aadc91811924059ba6ce6656cbba31762d1cf22243` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/gate_test.rs` | `crates/rt-engine/tests/gate_test.rs` | `b363cf82f263a21cd71c5b800104499ba63f99f4ba5adcf5df4e676c8e117268` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/hrtimer_busy_reactor_test.rs` | `crates/rt-engine/tests/hrtimer_busy_reactor_test.rs` | `20aecd43026f79e5a229d2ff926a319597fa470e11192bed1860d9b32526b061` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/httpd_test.rs` | `crates/rt-engine/tests/httpd_test.rs` | `0e36359d3456ff6c3c17b56f77063a4bb7ac55f3f0326fdcea682b9f9350b0cb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/io_queue_test.rs` | `crates/rt-engine/tests/io_queue_test.rs` | `ed25e36299e3fa8530f006de0ad0410f6083c0f6a3e052fee383268b37a37b4f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/ipv6_test.rs` | `crates/rt-engine/tests/ipv6_test.rs` | `d839952ce4e07a7e49ddd901cd782dee5f8a7238c64b605bc83f8434aab1bd5c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/json_formatter_test.rs` | `crates/rt-engine/tests/json_formatter_test.rs` | `db9139bcab4b50d23b836cc025133e51f173a4bfcde8b15c51e4693f33dd5a2c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/libc_wrapper_test.rs` | `crates/rt-engine/tests/libc_wrapper_test.rs` | `5e8f8aa6c43cc641775df5eb93fb10f59bd901e4d9cc9ca8f6e406533bd43e04` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/listen_from_fd_test.rs` | — | new | |
| `tests/locking_test.rs` | `crates/rt-engine/tests/locking_test.rs` | `11e503738d837607e0c5a9c2e2407575998902103f36f42726cd6975b36a974e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/log_buf_test.rs` | `crates/rt-engine/tests/log_buf_test.rs` | `44b9c6f992af6ac919859c7d33044ac64bd4569e3678d5892dcbdfd5ed02948d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/lowres_clock_test.rs` | `crates/rt-engine/tests/lowres_clock_test.rs` | `04c470817cf16b7f4892cd3c976f1f3365193348906bf1e8f78c92ee39b2c811` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/metrics_test.rs` | `crates/rt-engine/tests/metrics_test.rs` | `3fd5658ac239cfb4527e18ea683de8e77c23da884a76c768a6d2e13393f89d8c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/metrics_tester.rs` | `crates/rt-engine/tests/metrics_tester.rs` | `20e8ef5f14e0a68b586e915efdb4cec7492c04f9f2bfdd193955dbbc6ec8daeb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/net_config_test.rs` | `crates/rt-engine/tests/net_config_test.rs` | `76ae9b64776cc346f4cdffb14e35e8d5011d0602406390f78429ee260ce2490f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/network_interface_test.rs` | `crates/rt-engine/tests/network_interface_test.rs` | `5c9d08fab2fa6c4a4fde0c053e14419844be3ab2d9a9b6d24423b5274610a68b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/no_c_libraries.rs` | — | new | |
| `tests/noncopyable_function_test.rs` | `crates/rt-engine/tests/noncopyable_function_test.rs` | `ebeeadf0a7e0dcc9278926f3617db77d76e5e61f424fdc567c1f9aa1da67ad76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/output_stream_test.rs` | `crates/rt-engine/tests/output_stream_test.rs` | `552d3f4c6fa4570b17fcd94c4bd9d624861e9deef16e2f198b63199bcbbf6c3d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/packet_test.rs` | `crates/rt-engine/tests/packet_test.rs` | `8f96aed780df08fc11d7a7b079e6e89587b5cecd41169a80b0301a1f4ad7cecd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/perf_aio_allocating_write.rs` | `crates/rt-engine/tests/perf_aio_allocating_write.rs` | `0d021fffe6d7d7fc840fc8062182df8754a7c4e661def5682d6b717d6f3bf219` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/pipe_test.rs` | `crates/rt-engine/tests/pipe_test.rs` | `4fe73acdddb806d40193a57aad155cc3e456756448b07a7796fee72172165d6b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/program_options_test.rs` | `crates/rt-engine/tests/program_options_test.rs` | `e036bd109fe394a3c31d3772f991df366c5700cd3b6e3b479f5c90e69b592a49` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/prometheus_http_test.rs` | `crates/rt-engine/tests/prometheus_http_test.rs` | `bbca98a0986a7f8e9fdcec94a6b5dab19308984eceb3a4a013ffabaf14e11dc2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/queue_test.rs` | `crates/rt-engine/tests/queue_test.rs` | `c7459d77085011b0259ab4b783e23813d7b1cf5f37c6c99577cc6f2c85e65bf3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/release_free_memory_test.rs` | `crates/rt-engine/tests/release_free_memory_test.rs` | `8da14020953492286e3ea20a72563b1dd53293bf867b1d49859f5a7f67e7f644` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); works in a static musl executable: the C malloc family is replaced with glibc only, the epoll timer thread raises preemption for messages, and tests call the engine's allocation functions by their Rust paths (002 FR-004, FR-005); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/request_parser_test.rs` | `crates/rt-engine/tests/request_parser_test.rs` | `0bfe5900d1452f09f2ccdc1f5b36595f45c116148a60c955b58e39e497b4e12c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/rest_api_httpd.rs` | `crates/rt-engine/tests/rest_api_httpd.rs` | `362683197dbb86eb751212095037c5688b67fe61b45378deb8eb517e4b329f39` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/rpc_test.rs` | `crates/rt-engine/tests/rpc_test.rs` | `396ec311a5c165f7e3a678a1ecab000017c0b0c59914efdb2f81884339be3374` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/scheduling_group_test.rs` | `crates/rt-engine/tests/scheduling_group_test.rs` | `93484548ada9bdebdfcb93ca9e4ae9bb475bd5f005c728dc6f39af2a757cd909` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/semaphore_test.rs` | `crates/rt-engine/tests/semaphore_test.rs` | `be2ee4400a50da484842ab38d07c3e17aa4e382f1ff109d6eb92be9f7d5dec5a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/sharded_test.rs` | `crates/rt-engine/tests/sharded_test.rs` | `4054ec08913af36a180868bcda664859e00bc59e0e327c77814e39adfd3f4e8d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/shared_ptr_test.rs` | `crates/rt-engine/tests/shared_ptr_test.rs` | `8f9bb14dc769d589c122db7c619009746c786f19ffba80791cc336493d470e76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/shared_token_bucket_test.rs` | `crates/rt-engine/tests/shared_token_bucket_test.rs` | `bd1244cea122ff4c4987730092d1be8ce8e3e788483b68d2d22df290a79f86c5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/signal_test.rs` | `crates/rt-engine/tests/signal_test.rs` | `0c7af687dddb4566179bd04f315db944b9214337ad5a9575fbb478d3dd6cc2b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/simple_stream_test.rs` | `crates/rt-engine/tests/simple_stream_test.rs` | `61d568c3794b4d9e6be2959ba0f81fca97046107ae2809a6ed93934a1e783b9e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/slab_test.rs` | `crates/rt-engine/tests/slab_test.rs` | `81a8373467b6ab87e89c71ca8c1ad48f8f34ecb5ad8681a5b5334aeb99c47e7d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/smp_cross_wakeups_test.rs` | `crates/rt-engine/tests/smp_cross_wakeups_test.rs` | `6344a16ce7a2a7ed050a656aea1c1a2219170fcc11f316a50b58b9e310585086` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/smp_test.rs` | `crates/rt-engine/tests/smp_test.rs` | `bf6ecda4e3739d651bd6b1fc212f7238f13056037baa79cda775039d0ece7204` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/socket_test.rs` | `crates/rt-engine/tests/socket_test.rs` | `ed20d997a84b6820e93b6c6f6d5646227d64baa7c1d7c73c8f9dc52dd39d9d0a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/source_location_test.rs` | `crates/rt-engine/tests/source_location_test.rs` | `db55008de20487d22c40a56238045a0dddd241dab033ce8e2474f56b7a9da196` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/spawn_test.rs` | `crates/rt-engine/tests/spawn_test.rs` | `d144413d9ccb0e178c0e2f1463a7ce57b2111a2c811c6cc1a78b1022732a0d05` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/sstring_test.rs` | `crates/rt-engine/tests/sstring_test.rs` | `e566be2cd5fb480689e8476bb634cb17952f130ad514a8e239cd84ca73e007d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/stall_detector_test.rs` | `crates/rt-engine/tests/stall_detector_test.rs` | `ca17b0538eee07985c6a4f7aa34318904b44fba2e65a139e5728ff62484325c6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/static_musl.rs` | — | new | |
| `tests/stream_reader_test.rs` | `crates/rt-engine/tests/stream_reader_test.rs` | `c2982acbc9b3dbb9b8b0c5979c779cc4826ed0e6026de92ab605b25839144318` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/task_block_cache_test.rs` | `crates/rt-engine/tests/task_block_cache_test.rs` | `724fdd458485cbf768b316a7b6c9198aba0856b5d91fd8265bb965ca0c865e47` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/tcp_option_test.rs` | `crates/rt-engine/tests/tcp_option_test.rs` | `c489a76d82921c909923343cd7fa55e896ba95896a122ebfd6808dec5fbdeb8e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/thread_context_switch_test.rs` | `crates/rt-engine/tests/thread_context_switch_test.rs` | `d457e9e50c5465eec7de5f721827c261de5c92fba5b0aa2da2ebd3f07c12bccd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/thread_test.rs` | `crates/rt-engine/tests/thread_test.rs` | `604e214d801fe1be713e36f9b73087ef87644296c4cba85bd7e4588a8c8687c9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); the guard test no longer calls `util::valgrind`, a module the engine does not have; it compiled only with stack guards on, which were never on before (fix log); the same test's function-to-integer cast goes through a pointer and its attributes are built in one expression, the two Clippy findings that code had once it compiled; per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/thread_test_case_test.rs` | `crates/rt-engine/tests/thread_test_case_test.rs` | `72bbfdd51687b1c652700409814425e17b9303c9aac9f5eb9693bb448a379d81` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/timer_test.rs` | `crates/rt-engine/tests/timer_test.rs` | `11412b83a72a69a743e4583124dc3ada61ed368d5fe640edcd570391f177a552` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/tls_test.rs` | `crates/rt-engine/tests/tls_test.rs` | `547b350b8f3d0d9c5b23a394ccbfde2ee79b018dcfc9458f1b4a6dabfde2cfc1` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/tuple_utils_test.rs` | `crates/rt-engine/tests/tuple_utils_test.rs` | `efbe0c5f01a133c018876eeb859a834567e8ac8303342b8cc497ef58e56815e8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/uname_test.rs` | `crates/rt-engine/tests/uname_test.rs` | `5d1f309ce14d5c6c81bc3b302cc2715e62c2660c1f794892f892aaf35c47261b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/unix_domain_test.rs` | `crates/rt-engine/tests/unix_domain_test.rs` | `5caabf5e6b013ea6bf3f744f65b316cd7f0806b52a1d7cd3be3a518582c87a57` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/unwind_test.rs` | `crates/rt-engine/tests/unwind_test.rs` | `74eced1f7341296610a66c009068b350493a7f99756ab58f7072a4de6de3426c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| `tests/weak_ptr_test.rs` | `crates/rt-engine/tests/weak_ptr_test.rs` | `997e044e3058c2a126a819276644ff79986874b9634ca73baa215a18f88b7e60` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |
| — | `crates/rt-engine/tests/websocket_accept_key_test.rs` | — | new | |
| `tests/websocket_test.rs` | `crates/rt-engine/tests/websocket_test.rs` | `1577dea661fe7d0543874dd177cf60d4ea7029770893251eade2477de117ebe2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); per-listener SO_REUSEPORT and dual stack, local stop of accept, listening from an inherited descriptor, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013); per-listener SO_REUSEPORT and dual stack, local stop of accept with abort_reader, accept with poll and accept4 on io_uring, listening from an inherited descriptor on every shard, descriptor passing, the allocator macro and its check (002 FR-006, FR-010 to FR-013) |

### `crates/rt-jsnum` from `upstream-js` at `a89358192`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-jsnum/Cargo.toml` | — | new | |
| — | `crates/rt-jsnum/clippy.toml` | — | new | |
| — | `crates/rt-jsnum/rustfmt.toml` | — | new | |
| `src/bigint.rs` | `crates/rt-jsnum/src/bigint.rs` | `ab2392ce5724ab88c4b8cf0f932798c07c7d4a260957cb34240ddf6e4fb5928b` | adapted | the methods its source kept private are documented; `Ord` replaces the inherent `cmp` (D-058); `from_limbs` and `limbs` added for the layout of 010 FR-012 |
| — | `crates/rt-jsnum/src/lib.rs` | — | new | |
| `src/number.rs` | `crates/rt-jsnum/src/number.rs` | `285c083a1cb35743bbf3fb74db3fafb28a95af0a6471a5e2e78035033a4e367d` | adapted | of two shortest digit strings at the same distance, the even one (see the fix log); `to_radix`, `fraction_digits` and `parse_int` left out, since `rt-abi` writes them as the reference engine does (D-058) |
| — | `crates/rt-jsnum/tests/bigint.rs` | — | new | |
| — | `crates/rt-jsnum/tests/data/bigint.mjs` | — | new | |
| — | `crates/rt-jsnum/tests/data/bigint.tsv` | — | new | |
| — | `crates/rt-jsnum/tests/defect_next_line.rs` | — | new | |
| — | `crates/rt-jsnum/tests/defect_tie_to_even.rs` | — | new | |
| — | `crates/rt-jsnum/tests/number.rs` | — | new | |

### `crates/rt-json-core` from `upstream-json` at `a89358192`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-json-core/Cargo.toml` | — | new | |
| — | `crates/rt-json-core/clippy.toml` | — | new | |
| — | `crates/rt-json-core/rustfmt.toml` | — | new | |
| `src/error.rs` | `crates/rt-json-core/src/error.rs` | `a5a6a6ada6292b1bd05cdf867493a9d3f580526ca7d365e12601c50ce441c7f1` | kept | |
| `src/go.rs` | `crates/rt-json-core/src/go.rs` | `b78c94b77240e4a44a4aec625cff7d5bfb0218a785c1c53721423821d7284bce` | kept | |
| `src/lib.rs` | `crates/rt-json-core/src/lib.rs` | `a6602141017d54bfba6cc4151d1e0e9ad6d32d2713ff6e265946753f339d0a20` | adapted | the crate paths `upstream_json` and `upstream_types` renamed `rt_json_core` and `rt_types` |
| `src/parse.rs` | `crates/rt-json-core/src/parse.rs` | `118a4001ae55fed84b65cca9cb383e6e4f64cf63974c58565d92494fa7621d8e` | adapted | `-0` reads as the double minus zero, as `JSON.parse` reads it (see the fix log) |
| `src/value.rs` | `crates/rt-json-core/src/value.rs` | `47b1b5572b0d06a597178d2a4d9fb8a1a82d47cbd7bad87c93b17e33f240b127` | kept | |
| `src/write.rs` | `crates/rt-json-core/src/write.rs` | `434d385952b1b05aa5a12c56e286b2fb6be72300fd82c6a10ed78c1c59283e3e` | kept | |
| `src/yaml.rs` | `crates/rt-json-core/src/yaml.rs` | `f7c0231da7b10e9b9aa2a904517482e636585b33648e5ecfba138671a3b3084c` | kept | |
| `tests/conformance.rs` | `crates/rt-json-core/tests/conformance.rs` | `6186bb54c80f4e9a9b0e7ba481bcd645120e421d67495e9296adab2a19b8fc85` | adapted | the crate paths `upstream_json` and `upstream_types` renamed `rt_json_core` and `rt_types`; the case of `-0` expects minus zero (see the fix log) |
| — | `crates/rt-json-core/tests/defect_minus_zero.rs` | — | new | |
| `tests/fuzz.rs` | `crates/rt-json-core/tests/fuzz.rs` | `4c292964cb0dfa7df6ab7e194999aa788440500807e1b1930de1cba8cf82dae7` | adapted | the crate paths `upstream_json` and `upstream_types` renamed `rt_json_core` and `rt_types` |
| `tests/yaml.rs` | `crates/rt-json-core/tests/yaml.rs` | `0ee4d07b816b8c8bbd811cfb626e6e3084b9add7e7c8f0fdfd46d8654415b785` | adapted | the crate paths `upstream_json` and `upstream_types` renamed `rt_json_core` and `rt_types` |
| `tests/yaml_fuzz.rs` | `crates/rt-json-core/tests/yaml_fuzz.rs` | `03eb2f4afa34631dabda082a8d88a3e5d28a3b58c27eed051bcf41b766c7d636` | adapted | the crate paths `upstream_json` and `upstream_types` renamed `rt_json_core` and `rt_types` |

### `crates/rt-object` from `object` at `400e64f`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-object/Cargo.toml` | — | new | |
| `LICENSE-APACHE` | `crates/rt-object/LICENSE-APACHE` | `a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2` | kept | |
| `LICENSE-MIT` | `crates/rt-object/LICENSE-MIT` | `0b74dfa0bcee5c420c6b7f67b4b2658f9ab8388c97b8e733975f2cecbdd668a6` | kept | |
| — | `crates/rt-object/NOTICE` | — | new | |
| — | `crates/rt-object/rustfmt.toml` | — | new | |
| `src/common.rs` | `crates/rt-object/src/common.rs` | `69ebc9011734c3bcb3dd5fcc5c62e340528cadb69ed179c3ae5a39b513d76f79` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/constants.rs` | `crates/rt-object/src/constants.rs` | `6ae9620401e973778ade017bc00edfbdd41659bf550d7a6587212c085d0da6af` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; without the names of the constants, used only by readers |
| `src/elf.rs` | `crates/rt-object/src/elf.rs` | `8c86ced9964fc22e85f0fb3466c9c952cfeb5ca4fb5ab2478f4bd3716c87f45f` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; the fields of each structure listed for the safe `Pod` |
| `src/endian.rs` | `crates/rt-object/src/endian.rs` | `e0f3ae7d66cefccace217bc7e4de02ffd3697c5d66be118f108f283a3fabe6cc` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; the bytes of each type through a safe method in place of `unsafe` implementations of `Pod` |
| `src/lib.rs` | `crates/rt-object/src/lib.rs` | `c952033514a7e21977e84dbbacd79122bf0ea197d471b1c054eed42ca2ee8896` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; only the modules of the ELF writer |
| — | `crates/rt-object/src/pod.rs` | — | new | |
| `src/write/elf/encoder.rs` | `crates/rt-object/src/write/elf/encoder.rs` | `f9c10468793546740d4e2e349ceaa1c6e13b334ba4e8d9bf3125c5ca6bb5d220` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; lengths written with `Endian::write_u32` |
| `src/write/elf/mod.rs` | `crates/rt-object/src/write/elf/mod.rs` | `dacb3664ed0768f76a9d3e75e1536f9f97937ec3a8df8ce48d61bc6c5b56f149` | kept | |
| `src/write/elf/object.rs` | `crates/rt-object/src/write/elf/object.rs` | `1ad556189262e258df38d2c4e9802dbd66127d8ec7deb57e285ff045519784f9` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml |
| `src/write/elf/writer.rs` | `crates/rt-object/src/write/elf/writer.rs` | `2906809648b567d93d1a8fb3f310caabd7b7f39e0907359659f9ce619cf99525` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; a `Debug` implementation for `Writer` |
| `src/write/mod.rs` | `crates/rt-object/src/write/mod.rs` | `094a5bbda2f9c1e464c9b4468a60fefcb219023309f2f68c9edf19176ff93d78` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; without the subtractor of Mach-O relocations |
| `src/write/string.rs` | `crates/rt-object/src/write/string.rs` | `e33ca908e895316e0f11d683c952775f01d00c56bb39d30d98a8ca13a5761b18` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; a set over `Vec` and `HashMap` in place of `indexmap` |
| `src/write/util.rs` | `crates/rt-object/src/write/util.rs` | `ed8f3a5143f1d1097d07b09230a513b2ede4ce2f9adccf765f6381668d922f91` | adapted | the features evaluated with only the ELF writer on; `std` paths in place of `core` and `alloc`; attributes that silenced lints moved to the lint table of Cargo.toml; structures written field by field through the safe `Pod` |
| — | `crates/rt-object/tests/elf.rs` | — | new | |

### `crates/rt-toml` from `toml_parser` at `9270d2e74b9530b039977d292aecec77dc81e3c9`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| `CHANGELOG.md` | `crates/rt-toml/CHANGELOG.md` | `ceccaad73515552e5ccb87f3f314e820c0fb24187eac9850ef2b0c940e8fe2e4` | removed | |
| `Cargo.toml` | `crates/rt-toml/Cargo.toml` | `7b2c772776f2c6905ffbefe7f6dfe60591125eaff4c3f39f1094c2e8e7d3f804` | adapted | renamed to `rt-toml`; no third-party dependency and no feature |
| `LICENSE-APACHE` | `crates/rt-toml/LICENSE-APACHE` | `249fdb6694467dd615b259f7ddde07be3f8ae5a72cecebb0e24f6629af4215fe` | kept | |
| `LICENSE-MIT` | `crates/rt-toml/LICENSE-MIT` | `6efb0476a1cc085077ed49357026d8c173bf33017278ef440f222fb9cbcb66e6` | kept | |
| `README.md` | `crates/rt-toml/README.md` | `7fd2ecd4079f236e6d25f3550ff65048006ff08a13bd389aab5d28f02888e40d` | removed | |
| — | `crates/rt-toml/rustfmt.toml` | — | new | |
| — | `crates/rt-toml/src/datetime.rs` | — | new | |
| `src/debug.rs` | `crates/rt-toml/src/debug.rs` | `89559acf50045e301ebc738fd4f23a6662a5f48d2033d564d795015a8c8d628c` | removed | |
| `src/decoder/mod.rs` | `crates/rt-toml/src/decoder/mod.rs` | `b8407b1fa8157495c9501d875befaa07d2a01179e6d9db2fda9eb242a34a4059` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/decoder/scalar.rs` | `crates/rt-toml/src/decoder/scalar.rs` | `95ee5f7b3d809efac3b3720a5a08fc8e12c36dd58140b02aceabf7bf4e5d0e0f` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/decoder/string.rs` | `crates/rt-toml/src/decoder/string.rs` | `d74cc99092ec8866f763ad658d25e79fe44411f49681fe553ce319eccdefcd27` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/decoder/ws.rs` | `crates/rt-toml/src/decoder/ws.rs` | `d48009946c8371f222daef48f4722d8af75c0f46bd706630389a1cacd277a123` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/error.rs` | `crates/rt-toml/src/error.rs` | `458abec1fc2bc5b8c5edfcfe488783646dbcda1f6a9451c7db4bcb9521c5a113` | adapted | features removed |
| `src/lexer/mod.rs` | `crates/rt-toml/src/lexer/mod.rs` | `32c92a17ce80c422622cb04e39915556ace7f58f501eeb934916c72201889477` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/lexer/test.rs` | `crates/rt-toml/src/lexer/test.rs` | `dd39a1b6e1aef4b73c40e8ade87d9fee0b065c19aca036960c51837e8b31be10` | adapted | snapshots compared with `assert_eq!` instead of `snapbox` |
| `src/lexer/token.rs` | `crates/rt-toml/src/lexer/token.rs` | `30f7a7dd608d874f0bf9649cb5f89f10366ab96abda75dc82155949f0d694a51` | kept | |
| `src/lib.rs` | `crates/rt-toml/src/lib.rs` | `d26e6723317857205b3c84bfc9c3e79c4f7c7ba0bd69d48b237263a4bebb9674` | adapted | features removed; the `datetime`, `stream` and `tree` modules |
| `src/macros.rs` | `crates/rt-toml/src/macros.rs` | `01ba4719c80b6fe911b091a7c05124b64eeece964e09c058ef8f9805daca546b` | kept | |
| `src/parser/document.rs` | `crates/rt-toml/src/parser/document.rs` | `85fc9b2535bcce11d189fe412654bef4b538c3eb9372e66cf322fe066459fd64` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place; the names of a local enum shortened |
| `src/parser/event.rs` | `crates/rt-toml/src/parser/event.rs` | `52cb46416e210a11dd7dbf97d74c273a58f0b1734415dccf525cb00e4e6626df` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| `src/parser/mod.rs` | `crates/rt-toml/src/parser/mod.rs` | `7f12b2fd441f9483c226881be8e09835a05951638ee6128ea6fddf5e58fd8921` | kept | |
| `src/source.rs` | `crates/rt-toml/src/source.rs` | `88f17fc3876bc21971f73bf7c3155206271df3753171485e58572a770e3d48d0` | adapted | features, `unsafe` and `winnow` removed, `crate::stream` in its place |
| — | `crates/rt-toml/src/stream.rs` | — | new | |
| — | `crates/rt-toml/src/tree.rs` | — | new | |
| — | `crates/rt-toml/tests/official.rs` | — | new | |
| `tests/snapshots/testsuite__parse_document__array_and_inline_table_outside_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__array_and_inline_table_outside_recursion_limit.txt` | `a2534ed23a26ccac6ccc37c5ca0321324e732fc0c1c967d31febc6d826ba2eab` | kept | |
| `tests/snapshots/testsuite__parse_document__array_and_inline_table_within_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__array_and_inline_table_within_recursion_limit.txt` | `cb88e668d9fb8f954a71d0809d68eba65c15bfb810f151f7a4c0ea1fe2faf342` | kept | |
| `tests/snapshots/testsuite__parse_document__array_outside_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__array_outside_recursion_limit.txt` | `5a233b956ba98e31829eab0171937777c00226e651b8d601b3b98ff2233e235e` | kept | |
| `tests/snapshots/testsuite__parse_document__array_within_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__array_within_recursion_limit.txt` | `b6b0c2ac1e92a3530ac8cd544345f0831c788214bde6fcfeea3f32b6343e0281` | kept | |
| `tests/snapshots/testsuite__parse_document__document_bom.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_bom.txt` | `1f12c8ec4fa7c4830b10df9a6ff5d7d70a10b90b99b7405c88f3e11046fc46f0` | kept | |
| `tests/snapshots/testsuite__parse_document__document_complex.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_complex.txt` | `f45dcc92a68f291e9500e8dec06c32d5f151101eb55c5259fdd6a64caf57335b` | kept | |
| `tests/snapshots/testsuite__parse_document__document_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_dot.txt` | `877ab18dd10d1ad7e62843241c94020895f79f3e6c975022c0de79af412b3173` | kept | |
| `tests/snapshots/testsuite__parse_document__document_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_dot_dot.txt` | `6818f8a5f56fdbf77bb1495b2108a48e2e06c961596361d129fcef04b9aa54e5` | kept | |
| `tests/snapshots/testsuite__parse_document__document_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_dot_dot_key.txt` | `9aabd2b4a3c1f8769511e041d02892d266fe6dd189408bb1b45bcc8a8ba8bb80` | kept | |
| `tests/snapshots/testsuite__parse_document__document_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_dot_key.txt` | `061075993bcf8c13ae80783f200149999a14ff45a566000c8e995f9cd194bf2a` | kept | |
| `tests/snapshots/testsuite__parse_document__document_empty.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_empty.txt` | `786fffe36e8486e9ad40ee433bf1491aa2a1fa244a6175d73099dd8c190d1f06` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_dot.txt` | `96ee40448e2f4a05b4572e3c657866640a6b1cfbca2154c1fc29f62510b0e711` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_dot_dot.txt` | `72653742a7e29ffbde217dab28ac7bb143b820d94e2816fbf9929de854959c60` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_dot_dot_key.txt` | `8c47d75d9f4e13f996dcee69a9de946d32ac333fcc162282bf5f4f3d48f3ed09` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_dot_key.txt` | `a1aef2e1e16ba58be1d1f19037372445ba98d490afbac5bed15f6c8aab75dace` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_key_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_key_dot.txt` | `7bc1d5eda366c0580884041a28c23f355ea65325c5acfb50b4b625b0ce7b9f66` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_key_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_key_dot_dot.txt` | `1e1cae51f5072681f3ae49f55412813ed4110bb3eebd45352fe1601c13078a09` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_key_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_key_dot_dot_key.txt` | `a37ea20cc328805418a5ae074c26f1077f8a918112a26ffb29fdab7f10015b67` | kept | |
| `tests/snapshots/testsuite__parse_document__document_inline_table_missing_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_inline_table_missing_key.txt` | `bf76bd05f977ac1618daba6937b6d98907a63505ec69d1efa1604fedfd31b33e` | kept | |
| `tests/snapshots/testsuite__parse_document__document_invalid.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_invalid.txt` | `7c56b5b10625352b32be485d274e48aa2936b2b7533ad0e302fa116c5ab760ff` | kept | |
| `tests/snapshots/testsuite__parse_document__document_invalid_comment.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_invalid_comment.txt` | `297f564fe8c731f9cc30d01766099d11a70cd0136e4f3a227db755cbb030fc86` | kept | |
| `tests/snapshots/testsuite__parse_document__document_invalid_cr.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_invalid_cr.txt` | `1b7007d737ec553f054c871562db0342d6738f796835630c393edd9cdf6cfc92` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_datetime.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_datetime.txt` | `635babdfc07629456f8303087063b52b414ec844d99138229e88bf5d0ca72874` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_dot.txt` | `5b9ef31484dda59c1b446b18f80150442be4b2c50e32fd4ed8224950c13526cf` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_dot_dot.txt` | `b376989d096b3f53f01dd404286a17cda5c9d10077ff91fa54cf50d06e77ac81` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_dot_dot_key.txt` | `1e87cf6ef88b86f9d6fbb6cfa5dcb4211239f224f6c24df7340c676a4b6f94cb` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_string.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_string.txt` | `977b05ec509c6f750c8dc82e029d6845cef14705911c07f15fbe1c01ecb53dad` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_string_comment.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_string_comment.txt` | `44735a194ebb5761fb28386b1a71ec6aa8011ef8403755d81f5f87c4da94aad5` | kept | |
| `tests/snapshots/testsuite__parse_document__document_key_ws.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_key_ws.txt` | `cf74f71c14c43c9eaa9afa84fab9e4869df7bbed7c0e66d25a98f932f6cad6e0` | kept | |
| `tests/snapshots/testsuite__parse_document__document_missing_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_missing_key.txt` | `5f602658fc1657c03fcf299271cd5670a47e25e4a2d1129d9ee5a015229e64d4` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table.txt` | `7593d8736315f3e7e89f35fa5e5e6c792cc17a5735b8b3ab4ac1e4113b33ecc2` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_dot.txt` | `5093ffd6f165438a9992a60cc5fdf65d4e1b4e1cb85a9707808855f2fa55b70c` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_dot_dot.txt` | `ff1ee82aa5424304c5bbd8d288a24a819eee139b97c880039e3e598b49ae4f4e` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_dot_dot_key.txt` | `6ea310ce6186ba069f0552aed3f27179dd328abba40aec6750f5c2d13c1d3bb0` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_dot_key.txt` | `6ea310ce6186ba069f0552aed3f27179dd328abba40aec6750f5c2d13c1d3bb0` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_key_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_key_dot.txt` | `34b26e76260fbdc59aec48e274a61511d17cc2552a1a499e478f01abe1005485` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_key_dot_dot.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_key_dot_dot.txt` | `49bad634437f9130fc4e9e2b6c4d9308fe970c07f9e30a56af1d0e31d22453f7` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_key_dot_dot_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_key_dot_dot_key.txt` | `a81b31a425e88d3e58b8702b64f4a79995cfe5e5ec415a3c7c6ccf32dc263ed1` | kept | |
| `tests/snapshots/testsuite__parse_document__document_table_missing_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_table_missing_key.txt` | `b68e5f0a76bdec83060a0302997685ab771e93c93a70ef268274eecaa6d6f9b0` | kept | |
| `tests/snapshots/testsuite__parse_document__document_ws.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__document_ws.txt` | `eef66f59f624148d736628f898186f1146d3c48682357410b01d818dc1a3768b` | kept | |
| `tests/snapshots/testsuite__parse_document__float_with_bad_underscore.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__float_with_bad_underscore.txt` | `8266aeac76fc3d846cf1854c45e8b428ad20d4ae2cd43b3e67ea7bef6c8c87b3` | kept | |
| `tests/snapshots/testsuite__parse_document__hex_with_bad_chars.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__hex_with_bad_chars.txt` | `d59141dcc4dc4d17818283b473ae516a87f01d64b3330e9c5ff47f021803b609` | kept | |
| `tests/snapshots/testsuite__parse_document__hex_with_spaces.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__hex_with_spaces.txt` | `e5ff384a53beebfccdacc71c18768826107e6dc6ecd153ea339e47aec84deda2` | kept | |
| `tests/snapshots/testsuite__parse_document__inline_table_outside_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__inline_table_outside_recursion_limit.txt` | `eb8ef47b9623ce3a3dbe46ac0414f4f674e48eefa62736ab3f7dce1d0cddbc25` | kept | |
| `tests/snapshots/testsuite__parse_document__inline_table_within_recursion_limit.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_document__inline_table_within_recursion_limit.txt` | `9a42e3baa3bf7277ddb6275aaeff73d7e7835e7172467e5621e6c1d76bca997e` | kept | |
| `tests/snapshots/testsuite__parse_simple_key__simple_key_empty.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_simple_key__simple_key_empty.txt` | `e712521f7312879f1b84180d71498a4f069a9b06eb04168a9e6e0bf83dcc50c1` | kept | |
| `tests/snapshots/testsuite__parse_simple_key__simple_key_string.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_simple_key__simple_key_string.txt` | `c75a0062e86e568186fa8d551ac8abcd539afdcc92cab41932659d698550b66a` | kept | |
| `tests/snapshots/testsuite__parse_simple_key__simple_key_string_literal.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_simple_key__simple_key_string_literal.txt` | `9077d9e1db8579571edbf63517145adebb6575c2112ec6e1be0cbd5be6774a7c` | kept | |
| `tests/snapshots/testsuite__parse_simple_key__simple_key_unquoted_ascii.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_simple_key__simple_key_unquoted_ascii.txt` | `f176b6554ba1ea95af434379446568b19136d4079d7410246bb9621634694b1f` | kept | |
| `tests/snapshots/testsuite__parse_value__array_comments_only.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_comments_only.txt` | `0154c50917f229a9d596a71131e5338f3e1c8dddbecd4953dccc072d1da102d1` | kept | |
| `tests/snapshots/testsuite__parse_value__array_empty.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_empty.txt` | `23f0555037bd9938c4d9fe1b1eb2b06b5783dba7fde360cf91ea29b09facce67` | kept | |
| `tests/snapshots/testsuite__parse_value__array_extra_trailing_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_extra_trailing_comma.txt` | `b4abbcd98c9781ed31421c9439ff0d7c93645ababf894d78691806aaae9535f0` | kept | |
| `tests/snapshots/testsuite__parse_value__array_floats.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_floats.txt` | `9e67879d2011fece675d3fd1a762ef91374a76b3326d02941d7d26f4d8f57ced` | kept | |
| `tests/snapshots/testsuite__parse_value__array_inline_table.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_inline_table.txt` | `cf2be39b4b40ffeeee37108d139a3f6d02fe7c6372851d2765557f2db0fbc49e` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integer.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integer.txt` | `adc77df29d1459d94866432e87a1800a81f8188df603d2cad0a9e5a3fa6ee581` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integers.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integers.txt` | `5e1b46728d19c7e53517024dfa3d50fae33e10f255cb3562b3fe8b22d9cc59a5` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integers_newlines.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integers_newlines.txt` | `15059329bb5c50f3fa4df806f332862fc54ae0b515095519d85f89a271b25f90` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integers_surrounded_comment.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integers_surrounded_comment.txt` | `e97fea346ef0fcaafb8db97f5ea4e55ffb09079368a1d0e28c60db18bde8a95f` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integers_trailing_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integers_trailing_comma.txt` | `449d2aa5ea571f556c218baf61aacbe9b63cd3651375d096bca19a4d6c9d2d18` | kept | |
| `tests/snapshots/testsuite__parse_value__array_integers_trailing_comment.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_integers_trailing_comment.txt` | `8c820a640bbffa9aee46bc070e5e65f94b6cfebce6e946376a351407b9c93f0e` | kept | |
| `tests/snapshots/testsuite__parse_value__array_leading_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_leading_comma.txt` | `76af4464fc2e3a53712b3bcf959b424797a1685e2d4a79efc4f05ca6fed861e2` | kept | |
| `tests/snapshots/testsuite__parse_value__array_nested_multiple_types.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_nested_multiple_types.txt` | `2211a659c70d1e1ffc7f6a25b0404d126996245a5d1a0c1974b23e139fa4dccc` | kept | |
| `tests/snapshots/testsuite__parse_value__array_nested_same_type.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_nested_same_type.txt` | `8f594e1402ab3263fdc34983826abec2df70410751b380147eae8f5ab81b343d` | kept | |
| `tests/snapshots/testsuite__parse_value__array_no_close.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_no_close.txt` | `e4e6ea2cb3458e5882ed560422870d534e695879b3948307584cf12ca7481804` | kept | |
| `tests/snapshots/testsuite__parse_value__array_only_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_only_comma.txt` | `303e6336cc5d6e2e480daa1cdeae4f97686a145a91bfed776f4677aeef09f6f5` | kept | |
| `tests/snapshots/testsuite__parse_value__array_string_types.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_string_types.txt` | `40d92efd7abedc49d1ed724a8ea66a3a326b8bcebfb3b5274210b7aebb734a07` | kept | |
| `tests/snapshots/testsuite__parse_value__array_strings.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_strings.txt` | `2ee69f066a5c830474695cd343a7ae57c365fa42bfa24c70239b068847d9d4cf` | kept | |
| `tests/snapshots/testsuite__parse_value__array_trailing_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_trailing_comma.txt` | `7dd200026301bc633a538490195e3ed59c8a331ba5bcda9671f4848fda8882fa` | kept | |
| `tests/snapshots/testsuite__parse_value__array_whitespace.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__array_whitespace.txt` | `10771c733c35b5bc9f2fbfc8cb9e595bf5c3d6e6e894f62403ef85a5989134f6` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_date.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_date.txt` | `f97ba4a1d839e2a61615a874e0e77b27165620d4293ba32f450ffefcf0ec44d7` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_local.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_local.txt` | `6d37c75d5dd159c2717feb345b9c4722922f605c8f5fd76918335ab642e002f1` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_local_fractional_seconds.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_local_fractional_seconds.txt` | `a5f416de10ca8d44f08c65e21b60e04bda5e08793c85ccf4fee22326c62bb518` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_local_fractional_seconds_truncated.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_local_fractional_seconds_truncated.txt` | `49c4bfd96513b5a00763617d3e9085c387ce7f6356ca8a92aef4c0a0bfbd6be0` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_hour.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_hour.txt` | `224455479ece4ed8ccf4a1c2408918b92a25ad3897601a2051106098b849b2b1` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_lower_t.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_lower_t.txt` | `69befd9afdd478e5eef4a2c2d13eb7ef892d795f613c2cabe32c7a92c6a28e5a` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_lower_z.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_lower_z.txt` | `86cfebddde1e16c60b4bbae00c43406ade20f1e3184d4de04ccc4faaa0a23947` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_minutes.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_minutes.txt` | `0660b28c63cc24be1480cb37dd6f212ad1953176662f7f7b5d92271b2115d98f` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_space.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_space.txt` | `8c01dc29fe3bce3d85d2096ab452528dda95bbe8ae33218e4e8bb95f6ba54add` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_offset_z.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_offset_z.txt` | `b6fc5aa396ee5744477cab523c22e0b2d1052d85dce12f7177c9a5590c8797c0` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_time.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_time.txt` | `8589d503c9016742925ae0a613a4a824cf98f8fe4fb89784f2609f661f1ebe94` | kept | |
| `tests/snapshots/testsuite__parse_value__datetime_time_fractional_seconds.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__datetime_time_fractional_seconds.txt` | `dcc477159e357bd6468429c3e8104d729293ac955ec426b88247664843051813` | kept | |
| `tests/snapshots/testsuite__parse_value__float.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float.txt` | `632c6d3cf5828314095097fc6dec1c0982779d85935b38f203bed1a91189be53` | kept | |
| `tests/snapshots/testsuite__parse_value__float_exceed_f64.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_exceed_f64.txt` | `d3ae4cd4ae89c539aafd8e96cef93f59e07bf445dbd32637499be566c405904f` | kept | |
| `tests/snapshots/testsuite__parse_value__float_exp_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_exp_negative.txt` | `0cf6b4f332bb4a73582e667005163bb33d7b67c9bd9ea5ec01dfcc66e7a2ae32` | kept | |
| `tests/snapshots/testsuite__parse_value__float_exp_positive.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_exp_positive.txt` | `9d0ab8b9397b2c344f5875c0269f50a12018c4ebe28acc810ae1a680a53c1654` | kept | |
| `tests/snapshots/testsuite__parse_value__float_f64_max.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_f64_max.txt` | `49cd5715a1cc06d47b76121b786e88d6558ec8339e9f6d21b8a09eb58566a0ab` | kept | |
| `tests/snapshots/testsuite__parse_value__float_f64_min.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_f64_min.txt` | `86625810d787ea1dbf5e76560ec840b2e66cef509a97c2fa3394744bfde64fcb` | kept | |
| `tests/snapshots/testsuite__parse_value__float_inf.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_inf.txt` | `d9efd5839593e82e9d960ee836775fceeec4fd2c787be9f184eb304ca9100314` | kept | |
| `tests/snapshots/testsuite__parse_value__float_inf_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_inf_negative.txt` | `1ea9b5991af21da9a7992e391cb1db1debba62ed8a679ced418b21aeddf1bf2d` | kept | |
| `tests/snapshots/testsuite__parse_value__float_inf_positive.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_inf_positive.txt` | `ebcb81ffd5fa7a749c5c7a6978ea096159bcc3f70e3f180baa7f48a6d73058ca` | kept | |
| `tests/snapshots/testsuite__parse_value__float_nan.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_nan.txt` | `59c94cc3783b5dc0d695ba74409978f9d70e18448d5b8c72e651a6aadf8b6170` | kept | |
| `tests/snapshots/testsuite__parse_value__float_nan_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_nan_negative.txt` | `785713f5a5e4ac3b23b5f94494e69963222ea53852048d655542998cc23b90c5` | kept | |
| `tests/snapshots/testsuite__parse_value__float_nan_positive.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_nan_positive.txt` | `435a1b6b5871c168a49c3065e4b103703d4721ff3afe04d805b5824c022c94c8` | kept | |
| `tests/snapshots/testsuite__parse_value__float_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_negative.txt` | `aab905a9111c45cc6357e17ff031fae4f3d13f93b0d6d13a09f472088093b6eb` | kept | |
| `tests/snapshots/testsuite__parse_value__float_negative_exp_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_negative_exp_negative.txt` | `7d4d99054b50bb91878e14adac12f189ebcaa9541f5c0fa7d599c2b728faaddd` | kept | |
| `tests/snapshots/testsuite__parse_value__float_pos.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_pos.txt` | `4293a280726c02f8f17763ebe57433e3691c51b6915f5b22e3316b78b6c75785` | kept | |
| `tests/snapshots/testsuite__parse_value__float_positive.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_positive.txt` | `9a69858367ca72ae7941312a678bdd04948b24920d748c337f907b0871653cdd` | kept | |
| `tests/snapshots/testsuite__parse_value__float_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_sep.txt` | `adbf5d3e55c1b268dc2c5d86f97965c7e41119833f5c48494c80379b139b9ca1` | kept | |
| `tests/snapshots/testsuite__parse_value__float_sep_bad.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__float_sep_bad.txt` | `cfd3df27239985261491446a288bfc26beb99b28f172e2e9c1382ed5da54c3e1` | kept | |
| `tests/snapshots/testsuite__parse_value__hex_escape.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__hex_escape.txt` | `b54a2a6bcca8553220624a3e5c7c1a97fd408c4f7936b98f5ca5db7a928d448e` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_dotted_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_dotted_key.txt` | `fa4c23b4d3323c9c78654e23f006ef015d618cec7ed40fbd736022a42990dce5` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_empty.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_empty.txt` | `78366e0f91f109c47b21e0b0167718959c37f6404ef4967391de8f7977c697fa` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_key_value.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_key_value.txt` | `539fe97e0534c7096bad394516d108fd33f693da48c28c4fe495bee48fe2fe64` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_leading_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_leading_comma.txt` | `3b5db0ce792c3fc84045f5ce6f19982e8874e75614493467072670b2a1d45844` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_multiple_key_values.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_multiple_key_values.txt` | `2b355c4b2dbe981bd2e990710f4a3a95b866426c1321511d5c4574b1ca2c78b4` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_no_close.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_no_close.txt` | `dde7d7d4a45ca98f696aadd324c21b3a0960b4f8fc1a2e4c403fe4e38568959f` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_no_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_no_comma.txt` | `8e672e32cc8576ce5344d997fc3d114d9eae50b350662a5125696d01d4a0f2ef` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_no_eq.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_no_eq.txt` | `93e5e826c42752a580d23bdb5d71741f568272a396318f4f11be2679d748089d` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_only_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_only_comma.txt` | `6af3855485b6a83d8ad9ecf18114f9eac8e1d2dbd70773c3247c217336d2df5f` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_repeated_key.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_repeated_key.txt` | `a0eead72cde487c6298ff4097f504ec949fb78c506fd5250967d4e4274a3fc3c` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_trailing_comma.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_trailing_comma.txt` | `c106d2a4d5408e84693b32217ed9364a41151169e6a54391eeb9d90d9cd8006e` | kept | |
| `tests/snapshots/testsuite__parse_value__inline_table_ws.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__inline_table_ws.txt` | `9e69ab08bcda70faea1eb480d51001a333e91a99dfb2314c969109bab452b3d6` | kept | |
| `tests/snapshots/testsuite__parse_value__integer.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer.txt` | `b34a5d98c576d59c6dbdacfa4b3b31ec99f34e40578b18fe489980e886de4e01` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_bin_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_bin_sep.txt` | `8ae05f9cc5a9782a71eb3cf9cbfd1ead7d57ffc62669c0de546eb898df9b4de2` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_every_other_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_every_other_sep.txt` | `b664c8bb9224e99e6fcb11b07fa0566513c4589d53e0b733431f7099f26315ed` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_exceed_i64.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_exceed_i64.txt` | `7153b2dd85da8e43e3cf687b94545f9dd6c32d6e4a25c10caaa252a7e14e9c6c` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_hex.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_hex.txt` | `3e27082961b233c94391be89b623b38a518457364635d2aa955159216a97700b` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_hex_neg.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_hex_neg.txt` | `905220bd029d3c3c2ec9da06feceebf0171931c519ea76e0f0cdde9c49f459ed` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_i64_max.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_i64_max.txt` | `8c21562c3b28040d95acece1250f42997d9352533b4675478e16fa22176387d9` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_i64_min.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_i64_min.txt` | `a7e9fb00b2c2982e3158fe2ccc2b276cf85ecdc2c44c0e9159d6f4b228ed6ef1` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_leading_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_leading_sep.txt` | `d72cfc5aa024748c9b09913fb481e76e5f106c6f89cdd6444b03a4148a21da73` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_multiple_seps.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_multiple_seps.txt` | `70c212bf125ccd4b21834d7d352b498a580edf75c5e412a16221bd71bb390b85` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_neg_hex.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_neg_hex.txt` | `f4a4d97060813cd603a9a5af1fee376435b6932a1cae2f00acd1e7054dff073c` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_neg_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_neg_sep.txt` | `4b02bb1b2b764e9d8afa679d86843367204b039c9e04d27f542c408a4cebcfdc` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_negative.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_negative.txt` | `ada8c828d89195e2221947962638deb15d68d209cf8d8c303294d755510acca2` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_oct_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_oct_sep.txt` | `eff0a4e4a31fea1787e687f56ac88c6636c1dc13873462b086dab2d50a8a4b2a` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_one_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_one_sep.txt` | `2989ae61aa34205ebace38b1cdecb2447269657d1c3714b966c5ba212101dfe1` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_pos_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_pos_sep.txt` | `5e823db07e0222b3bd008645cf97b424cd4212c85380ada47da2a4f86b2e64d5` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_positive.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_positive.txt` | `d479dfa5f99a3a5fc93685327694ec07670573fffc3112edaa39b5d8df13740d` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_trailing_sep.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_trailing_sep.txt` | `9d094a4dba422ef876b5ed8e0c2ed26235aeb5ee4b478a215c7effe4648d43fe` | kept | |
| `tests/snapshots/testsuite__parse_value__integer_zero.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__integer_zero.txt` | `9c51cb3638ffa56afd63d0ce839f395838422483d0e077c7b17609db7808fd8b` | kept | |
| `tests/snapshots/testsuite__parse_value__string.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string.txt` | `218404b91eabad87aee3b95a1807e5063547c90b0d9cc3345c765411d0ad3998` | kept | |
| `tests/snapshots/testsuite__parse_value__string_confusing_quotes_1.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_confusing_quotes_1.txt` | `4710d76a47ddb52ed6bda3eadfd092ad581d198a25ee96c4263b22d1e9185d60` | kept | |
| `tests/snapshots/testsuite__parse_value__string_confusing_quotes_2.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_confusing_quotes_2.txt` | `e9a084f5a987eb02fe564ae1860e801dc0109e4fdca1270a10516ff3fc246d8a` | kept | |
| `tests/snapshots/testsuite__parse_value__string_confusing_quotes_3.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_confusing_quotes_3.txt` | `78906626eb0f5275ae2b7e05595e28be1822243a1ea467bfd752f450e87d2e2c` | kept | |
| `tests/snapshots/testsuite__parse_value__string_confusing_quotes_4.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_confusing_quotes_4.txt` | `de8b73b17777111c750f3c89d33414abda47f3f80dfb233b32a5fdc58f52b891` | kept | |
| `tests/snapshots/testsuite__parse_value__string_escaped.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_escaped.txt` | `6d24b64047b262c33c08096c5f16bfb5ad486978c2678b2694ce9ee7f8a3b04c` | kept | |
| `tests/snapshots/testsuite__parse_value__string_escaped_escape.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_escaped_escape.txt` | `e1cdc613cfa187f76bc1917666e3bd1e89aff5687691b0a9f2b62f69233ef684` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_confusing_quotes.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_confusing_quotes.txt` | `eec20f7a37ecb27f1603a432c1958bc88d1aa9244542aebc9db0720691af59de` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_escaped_1.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_escaped_1.txt` | `40687213f7d0d78ddc70855d750b7109d058fcf30d12add3d2387e1b98e9c43d` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_escaped_2.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_escaped_2.txt` | `1695868607db0cffb37cd99c788c1ddf4751414c74f2ad500aaddd4230eb9a5b` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_path_1.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_path_1.txt` | `4f589ca4debd4104fef3382b297b526259b81efab8882baa7f588af5fb5722dc` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_path_2.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_path_2.txt` | `ce46aa95ac6e821751a2ff1b184707e7d65946987ddf3b7fb720ed2f2400fd0d` | kept | |
| `tests/snapshots/testsuite__parse_value__string_literal_quotes.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_literal_quotes.txt` | `d3b79f46a7c50db45bd96fe47e5ff33e58d0ef4347284e18dab39de7677df659` | kept | |
| `tests/snapshots/testsuite__parse_value__string_missing_opening.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_missing_opening.txt` | `2a6a30a43a08e997b4a24ac3fb352d1b6bdd3edcf6d01b21bab09ed2c1577f69` | kept | |
| `tests/snapshots/testsuite__parse_value__string_ml_string_literal_multiple_lines.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_ml_string_literal_multiple_lines.txt` | `1da3f062c6a87010d6410337cbbc942bb0547cc5eb950d5d5636a453dc1f1667` | kept | |
| `tests/snapshots/testsuite__parse_value__string_ml_string_multiple_lines.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_ml_string_multiple_lines.txt` | `02320e4752674abc1bc2ce07df25169e53c4a8644567b565bd3c76497a611fbd` | kept | |
| `tests/snapshots/testsuite__parse_value__string_trailing_slash_1.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_trailing_slash_1.txt` | `d8b09b662f63edcabb773aef0bbded3ab40578599f674dca4305b1a0c07bcd04` | kept | |
| `tests/snapshots/testsuite__parse_value__string_trailing_slash_2.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_trailing_slash_2.txt` | `b6a0a5d29be10f8c84d7471c43a85a64107eae742afb4c5eb4f4a8adbbd4d834` | kept | |
| `tests/snapshots/testsuite__parse_value__string_trailing_slash_3.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__string_trailing_slash_3.txt` | `4da2fd739413c21ce9904451d60e20fd97475d8646ef455c9b15be12d6b80b80` | kept | |
| `tests/snapshots/testsuite__parse_value__value_array.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_array.txt` | `cf2be39b4b40ffeeee37108d139a3f6d02fe7c6372851d2765557f2db0fbc49e` | kept | |
| `tests/snapshots/testsuite__parse_value__value_datetime.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_datetime.txt` | `a5f416de10ca8d44f08c65e21b60e04bda5e08793c85ccf4fee22326c62bb518` | kept | |
| `tests/snapshots/testsuite__parse_value__value_empty.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_empty.txt` | `7e610096e8fd7c0e71fb26813c98ca9b99520beb0a65bc6d916a182ae7354f1f` | kept | |
| `tests/snapshots/testsuite__parse_value__value_float.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_float.txt` | `ca81deed83a7148956c1654c4ffbda108a992d658a46fd3e38e3f8e0278eb456` | kept | |
| `tests/snapshots/testsuite__parse_value__value_inline_table.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_inline_table.txt` | `2b355c4b2dbe981bd2e990710f4a3a95b866426c1321511d5c4574b1ca2c78b4` | kept | |
| `tests/snapshots/testsuite__parse_value__value_integer_with_seps.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_integer_with_seps.txt` | `51643c808ec8b4a42091304815aec7f1b35c12879192ec0caab78a774f1deaf1` | kept | |
| `tests/snapshots/testsuite__parse_value__value_ml_string_literal_multiline.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_ml_string_literal_multiline.txt` | `1da3f062c6a87010d6410337cbbc942bb0547cc5eb950d5d5636a453dc1f1667` | kept | |
| `tests/snapshots/testsuite__parse_value__value_ml_string_literal_single_line.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_ml_string_literal_single_line.txt` | `1695868607db0cffb37cd99c788c1ddf4751414c74f2ad500aaddd4230eb9a5b` | kept | |
| `tests/snapshots/testsuite__parse_value__value_negative_integer.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_negative_integer.txt` | `fbb198a019ffcc5f55a6220531fdf8f0b7c329dfacee36c904d5ed837f417857` | kept | |
| `tests/snapshots/testsuite__parse_value__value_string_escaped.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_string_escaped.txt` | `46957118dc93007d4414b18d821f92e0faf17bc290e8f7ac3010cc091c71b844` | kept | |
| `tests/snapshots/testsuite__parse_value__value_string_escaped_unicode.txt` | `crates/rt-toml/tests/snapshots/testsuite__parse_value__value_string_escaped_unicode.txt` | `5831b3c65e6a94bd273f95a0bc08bfbfb340681167c8cd77b819207ba75f3916` | kept | |
| `tests/testsuite/main.rs` | `crates/rt-toml/tests/testsuite/main.rs` | `1043fcb526e21102a5592833681ac60314a5c718d529e78a4324776f5f0d7bc6` | adapted | `snapbox` and `toml_datetime` removed; date-times are checked by `src/datetime.rs` |
| `tests/testsuite/parse_document.rs` | `crates/rt-toml/tests/testsuite/parse_document.rs` | `412d7bdbcfa0ea223e41b23ad693eddb75c2d05f93e2354616dfd042cffe8dfb` | adapted | snapshots read with `include_str!` |
| `tests/testsuite/parse_simple_key.rs` | `crates/rt-toml/tests/testsuite/parse_simple_key.rs` | `125d33513b669911d22c5dfe2fad8436e907f925067974f308c957c17ad19697` | adapted | snapshots read with `include_str!` |
| `tests/testsuite/parse_value.rs` | `crates/rt-toml/tests/testsuite/parse_value.rs` | `068042ac53522d9f9a4c88a40c6c5a0d026651a64ed43adb13f790315a78516a` | adapted | snapshots read with `include_str!` |
| — | `crates/rt-toml/tests/toml-test/LICENSE` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/double-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/double-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/extend-defined-aot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/extending-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/missing-separator-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/missing-separator-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-table-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-table-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-table-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-close-table-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/no-comma-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/only-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/only-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/tables-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/tables-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/text-after-array-entries.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/text-before-array-separator.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/array/text-in-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/almost-false-with-extra.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/almost-false.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/almost-true-with-extra.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/almost-true.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/capitalized-false.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/capitalized-true.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/just-f.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/just-t.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/mixed-case-false.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/mixed-case-true.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/mixed-case.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/starting-same-false.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/starting-same-true.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/wrong-case-false.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/bool/wrong-case-true.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/bare-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/bare-formfeed.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/bare-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/bare-vertical-tab.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-del.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-ff.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/comment-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/linetab-number-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/linetab-number-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/linetab-number-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/linetab-number-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/multi-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/multi-del.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/multi-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/multi-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/multi-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/only-ff.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/only-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/only-vt.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawmulti-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawmulti-del.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawmulti-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawmulti-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawmulti-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawstring-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawstring-del.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawstring-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawstring-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/rawstring-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-bs.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-cr.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-del.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-null.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/control/string-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/day-zero.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/feb-29.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/feb-30.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/hour-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/leading-zero-date.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/leading-zero-datetime.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/mday-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/mday-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/minute-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/month-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/month-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-date-time-sep.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-leads-month.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-leads-with-milli.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-leads.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-mins.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-t.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/no-year-month-sep.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-minus-minute-1digit.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-minus-no-hour-minute-sep.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-minus-no-hour-minute.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-minus-no-minute.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-overflow-hour.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-overflow-minute.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-plus-minute-1digit.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-plus-no-hour-minute-sep.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-plus-no-hour-minute.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/offset-plus-no-minute.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/only-T.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/only-TZ.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/only-Tdot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/second-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/second-trailing-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/second-trailing-dotz.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/time-no-leads.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/trailing-x.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/y10k-date.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/datetime/y10k-datetime.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-codepoint.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-at-end.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-comment.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-multiline-literal.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-multiline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-string-literal.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bad-utf8-in-string.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bom-not-at-start-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bom-not-at-start-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/bom-not-at-start-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/ideographic-space.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/utf16-bom.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/utf16-comment.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/encoding/utf16-key.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/arabic-zero-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/arabic-zero-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/arabic-zero-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/arabic-zero-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/double-dot-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/double-dot-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-dot-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-dot-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-dot-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-double-e-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-double-e-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-double-sign-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-double-sign-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-double-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-leading-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-trailing-us-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-trailing-us-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/exp-trailing-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/inf-capital.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/inf-incomplete-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/inf-incomplete-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/inf-incomplete-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/inf_underscore.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-dot-neg.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-dot-plus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-zero-neg.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-zero-plus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/leading-zero.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/nan-capital.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/nan-incomplete-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/nan-incomplete-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/nan-incomplete-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/nan_underscore.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-dot-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-dot-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-dot-min.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-dot-plus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-exp-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-exp-minus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-exp-plus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-exp.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-us-exp-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-us-exp-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/trailing-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/us-after-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/float/us-before-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/bad-key-syntax.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/double-comma.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/duplicate-key-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/duplicate-key-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/duplicate-key-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/duplicate-key-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/empty-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/empty-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/empty-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/no-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/no-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-09.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/inline-table/overwrite-10.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/arabic-zero-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/arabic-zero-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/arabic-zero-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/arabic-zero-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/capital-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/capital-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/capital-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/double-sign-nex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/double-sign-plus.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/double-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/incomplete-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/incomplete-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/incomplete-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/invalid-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/invalid-hex-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/invalid-hex-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/invalid-hex-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/invalid-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-us-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-us-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-us-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-sign-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-sign-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/leading-zero-sign-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/negative-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/negative-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/negative-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/positive-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/positive-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/positive-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/text-after-integer.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/trailing-us-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/trailing-us-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/trailing-us-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/trailing-us.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/us-after-bin.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/us-after-hex.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/integer/us-after-oct.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/after-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/after-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/after-value.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/bare-invalid-character-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/bare-invalid-character-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/dotdot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/dotted-redefine-table-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/dotted-redefine-table-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/duplicate-keys-09.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/end-in-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/hash.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/multiline-key-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/multiline-key-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/multiline-key-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/multiline-key-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/newline-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/no-eol-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/only-float.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/only-int.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/only-str.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/open-bracket.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/partial-quoted.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/quoted-unclosed-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/quoted-unclosed-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/single-open-bracket.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/space-quoted.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/space.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/special-character.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/start-bracket.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/start-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/tab-quoted.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/tab.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/two-equals-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/two-equals-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/two-equals-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/key/without-value-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/day-1digit.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/feb-29.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/feb-30.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/mday-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/mday-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/month-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/month-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/no-leads-with-milli.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/no-leads.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/trailing-t.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/with-timezone-offset-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/with-timezone-offset-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/y10k.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-date/year-3digits.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/feb-29.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/feb-30.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/hour-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/mday-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/mday-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/minute-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/month-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/month-under.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/no-leads-with-milli.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/no-leads.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/no-mins.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/no-t.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/second-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/time-no-leads.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-datetime/y10k.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/hour-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/minute-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/second-over.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/time-no-leads-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/time-no-leads-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/trailing-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/trailing-dotdot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/with-timezone-offset-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/local-time/with-timezone-offset-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-16-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-19-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-2.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-46-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-46-1.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-49-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-5.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/spec-1.1.0/common-50-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-byte-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-concat.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-escape-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-escape-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-escape-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-escape-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-escape-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-hex-esc-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-hex-esc-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-hex-esc-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-hex-esc-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-hex-esc-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-multiline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-slash-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/bad-uni-esc-ml-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-multiline-out-of-range-unicode-escape-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-multiline-out-of-range-unicode-escape-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-multiline-quotes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-multiline-unknown-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-out-of-range-unicode-escape-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-out-of-range-unicode-escape-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/basic-unknown-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/literal-multiline-quotes-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/literal-multiline-quotes-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/missing-quotes-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/missing-quotes-inline-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/missing-quotes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-bad-escape-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-bad-escape-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-bad-escape-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-bad-escape-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-escape-space-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-escape-space-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-lit-no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-lit-no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-lit-no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-lit-no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-no-close-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/multiline-quotes-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-09.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-close-10.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/no-open-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/text-after-string.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/string/wrong-close.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/append-with-dotted-keys-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-implicit.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/array-no-close-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/bare-invalid-character-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/bare-invalid-character-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/dotdot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-09.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-10.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-11.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-12.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-13.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/duplicate-key-14.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/empty-implicit-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/equals-sign.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/llbrace.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/multiline-key-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/multiline-key-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/nested-brackets-close.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/nested-brackets-open.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/newline-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/newline-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/newline-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/newline-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/newline-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/no-close-09.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/overwrite-array-in-parent.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/overwrite-bool-with-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/overwrite-with-deep-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/redefine-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/redefine-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/redefine-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/rrbrace.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/super-twice.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/text-after-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/trailing-dot.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/whitespace.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/invalid/table/with-pound.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/array-subtables.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/array-subtables.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/array.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/bool.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/bool.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/hetergeneous.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/hetergeneous.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-array.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-float.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-float.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-string.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-int-string.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-string-table.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/mixed-string-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested-double.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested-double.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested-inline-table.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested-inline-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nested.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nospaces.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/nospaces.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/open-parent-table.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/open-parent-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-quote-comma-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-quote-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-quote-comma-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-quote-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-with-comma-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-with-comma-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-with-comma-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/string-with-comma-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/strings.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/strings.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/table-array-string-backslash.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/table-array-string-backslash.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/trailing-comma.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/array/trailing-comma.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/bool/bool.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/bool/bool.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/after-literal-no-ws.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/after-literal-no-ws.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/at-eof.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/at-eof.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/at-eof2.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/at-eof2.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/everywhere.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/everywhere.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/noeol.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/noeol.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/nonascii.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/nonascii.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/tricky.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/comment/tricky.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/datetime.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/datetime.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/edge.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/edge.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/invalid-date-in-string.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/invalid-date-in-string.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/leap-year.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/leap-year.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local-date.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local-date.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local-time.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local-time.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/local.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/milliseconds.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/milliseconds.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/no-seconds.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/no-seconds.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/timezone.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/datetime/timezone.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-crlf.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-crlf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-lf.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-nothing.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-nothing.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-space.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-space.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-tab.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/empty-tab.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/example.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/example.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/exponent-upper.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/exponent-upper.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/exponent.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/exponent.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/float.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/float.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/inf-and-nan.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/inf-and-nan.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/long.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/long.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/max-int.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/max-int.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/underscore.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/underscore.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/zero.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/float/zero.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-and-explicit-after.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-and-explicit-after.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-and-explicit-before.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-and-explicit-before.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-groups.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/implicit-groups.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/array-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/bool.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/bool.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/end-in-bool.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/end-in-bool.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/inline-table.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/inline-table.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-04.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-05.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-06.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-07.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/key-dotted-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/multiline.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/multiline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/nest.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/nest.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/newline-comment.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/newline-comment.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/newline.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/newline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/spaces.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/inline-table/spaces.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/float64-max.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/float64-max.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/integer.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/integer.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/literals.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/literals.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/long.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/long.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/underscore.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/underscore.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/zero.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/integer/zero.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/alphanum.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/alphanum.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/case-sensitive.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/case-sensitive.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-04.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/dotted-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-04.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-05.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/empty-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/equals-nospace.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/equals-nospace.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/escapes.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/escapes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/like-date.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/like-date.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-04.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-04.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-05.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-05.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-06.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-06.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-07.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-07.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-08.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/numeric-08.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/quoted-dots.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/quoted-dots.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/quoted-unicode.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/quoted-unicode.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/space.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/space.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/special-chars.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/special-chars.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/special-word.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/special-word.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/start.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/start.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/zero.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/key/zero.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/multibyte.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/multibyte.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/newline-crlf.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/newline-crlf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/newline-lf.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/newline-lf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-0.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-0.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-1.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-1.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-10.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-10.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-11.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-11.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-12.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-12.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-13.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-13.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-14.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-14.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-15.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-15.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-16.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-16.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-17.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-17.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-18.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-18.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-19.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-19.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-20.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-20.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-21.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-21.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-22.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-22.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-23.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-23.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-24.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-24.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-25.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-25.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-26.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-26.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-27.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-27.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-28.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-28.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-29.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-29.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-3.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-3.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-30.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-30.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-31.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-31.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-32.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-32.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-33.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-33.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-34.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-34.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-35.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-35.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-36.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-36.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-37.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-37.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-38.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-38.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-39.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-39.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-4.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-4.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-40.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-40.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-41.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-41.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-42.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-42.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-43.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-43.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-44.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-44.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-45.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-45.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-46.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-46.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-47.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-47.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-48.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-48.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-49.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-49.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-50.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-50.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-51.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-51.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-52.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-52.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-53.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-53.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-6.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-6.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-7.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-7.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-8.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-8.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-9.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-1.1.0/common-9.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-example-1-compact.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-example-1-compact.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-example-1.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/spec-example-1.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-03.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/basic-escape-03.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/ends-in-whitespace-escape.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/ends-in-whitespace-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escape-esc.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escape-esc.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escape-tricky.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escape-tricky.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escaped-escape.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escaped-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escapes.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/escapes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/hex-escape.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/hex-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multibyte-escape.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multibyte-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multibyte.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multibyte.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-escaped-crlf.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-escaped-crlf.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-quotes.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline-quotes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/multiline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/nl.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/nl.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/quoted-unicode.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/quoted-unicode.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw-empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw-multiline.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw-multiline.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/raw.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/simple.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/simple.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/start-mb.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/start-mb.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/unicode-escape.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/unicode-escape.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/with-pound.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/string/with-pound.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-empty-name.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-empty-name.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-implicit-and-explicit-after.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-implicit-and-explicit-after.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-implicit.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-implicit.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-many.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-many.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-nest.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-nest.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-one.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-one.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-table-array.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-table-array.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-within-dotted.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/array-within-dotted.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/empty-name.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/empty-name.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/keyword-with-values.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/keyword-with-values.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/keyword.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/keyword.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/names-with-values.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/names-with-values.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/names.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/names.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/no-eol-01.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/no-eol-01.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/no-eol-02.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/no-eol-02.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/sub-empty.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/sub-empty.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/sub.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/sub.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/whitespace.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/whitespace.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-literal-string.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-literal-string.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-pound.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-pound.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-single-quotes.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/with-single-quotes.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/without-super-with-values.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/without-super-with-values.toml` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/without-super.json` | — | new | |
| — | `crates/rt-toml/tests/toml-test/valid/table/without-super.toml` | — | new | |
| — | `crates/rt-toml/tests/tree.rs` | — | new | |

### `crates/rt-types` from `upstream-types` at `a89358192`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rt-types/Cargo.toml` | — | new | |
| — | `crates/rt-types/clippy.toml` | — | new | |
| — | `crates/rt-types/rustfmt.toml` | — | new | |
| `src/bytes.rs` | `crates/rt-types/src/bytes.rs` | `545855bebb5f21adba58f31a299d9bfc29fc526586e59b76b40e674e14a6562c` | kept | |
| `src/codec.rs` | `crates/rt-types/src/codec.rs` | `6a1aca69df1d9a3f57401bc9c882b7b275124d702dbc3a9866c751983fd2e63b` | kept | |
| `src/hist.rs` | `crates/rt-types/src/hist.rs` | `bc4cdb8671a26ed736060d1ebf1ac5600fd07374739d974bc40b9cdfd90c624f` | kept | |
| `src/ids.rs` | `crates/rt-types/src/ids.rs` | `63292317bdb288685eee46a1675cd932217d2d531553f02fc3d2c150d2f6f289` | kept | |
| `src/kinds.rs` | `crates/rt-types/src/kinds.rs` | `79bfe6e4ce886eb603dfa29605fa31f94185932ae9d44145f08755796b91deff` | kept | |
| `src/lib.rs` | `crates/rt-types/src/lib.rs` | `577d7529f2f0b0178db34d47b3c29d55aa5bac0269458b2e69c31591305d4f27` | kept | |
| `src/rng.rs` | `crates/rt-types/src/rng.rs` | `2dd6419a2f2987747bb8bc3a4db6f27f5a411ba8685397723cff684b7c871dbe` | kept | |
| `src/time.rs` | `crates/rt-types/src/time.rs` | `3252252f8dbbe9466f162a3cee700baf444460d9ffc538d7ea0103c2aeb83a3c` | kept | |

### `crates/rtc-cranelift` from `cranelift` at `78604e5c`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rtc-cranelift/Cargo.toml` | — | new | |
| `LICENSE` | `crates/rtc-cranelift/LICENSE` | `268872b9816f90fd8e85db5a28d33f8150ebb8dd016653fb39ef1f94f2686bc5` | kept | |
| `rustc-hash: LICENSE-MIT` | `crates/rtc-cranelift/LICENSE-MIT` | `30fefc3a7d6a0041541858293bcbea2dde4caa4c0a5802f996a7f7e8c0085652` | kept | |
| — | `crates/rtc-cranelift/NOTICE` | — | new | |
| — | `crates/rtc-cranelift/build.rs` | — | new | |
| — | `crates/rtc-cranelift/rustfmt.toml` | — | new | |
| `cranelift/codegen/src/alias_analysis.rs` | `crates/rtc-cranelift/src/alias_analysis.rs` | `2fd3167f2312ca80e653be6452215453ba506e1549b73e70090c035b5aa5e1e3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/api.rs` | `crates/rtc-cranelift/src/assembler/api.rs` | `94abc66521154a7b76f6f1abd947af873816617dadc1b781014cd3b1ebe40f8c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/custom.rs` | `crates/rtc-cranelift/src/assembler/custom.rs` | `3c381c4b5e15a79e678be080b60ebe07f7c6453639b63b89b9fd4c074f759b52` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/evex.rs` | `crates/rtc-cranelift/src/assembler/evex.rs` | `dc26495d5974a8c97766b7a3bbcbada2bf2981591c4308cf3d108f76ba220c40` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/features.rs` | `crates/rtc-cranelift/src/assembler/features.rs` | `555c6d7bf16884e20d0962cc9a9f91a1ee25113163a7bb3dfa94368be7843da0` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/fixed.rs` | `crates/rtc-cranelift/src/assembler/fixed.rs` | `caaa0fc68a52a305e868c35a1ee5204f44061f072ed14c0f4f42802ffa145a58` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/gpr.rs` | `crates/rtc-cranelift/src/assembler/gpr.rs` | `15d2d3d2401fe9d46f78f696e30a76fe3d9209d91de1bb6bfab1991758a7f7ef` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/imm.rs` | `crates/rtc-cranelift/src/assembler/imm.rs` | `19d1eb8b3a1b30c548a912934176a7dce047358e434840a4d1d13759a5b5411c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/inst.rs` | `crates/rtc-cranelift/src/assembler/inst.rs` | `292005d25f3e0ca54f26a99cdc7a55821a9202c9915fe209e304dd9af818e3e9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/mem.rs` | `crates/rtc-cranelift/src/assembler/mem.rs` | `57e699fa12836b062dca49a30bf6ecc155c90423e8cdc16e6e461f36e840d1c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/lib.rs` | `crates/rtc-cranelift/src/assembler/mod.rs` | `62e2f94034d284a0be496f01dbd6114ebc3411e35c05ab9ba257fb8cba11a098` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the fuzz tests against Capstone |
| `cranelift/assembler-x64/src/rex.rs` | `crates/rtc-cranelift/src/assembler/rex.rs` | `d2c689cfb55436d70c67bb8083876f06334bf19c08a5040803f7a0f1436ade7c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/vex.rs` | `crates/rtc-cranelift/src/assembler/vex.rs` | `b72db6647a74351416a85616b27757e169072a07f76b13ac2daf628e01620071` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/src/xmm.rs` | `crates/rtc-cranelift/src/assembler/xmm.rs` | `7008a13964f9d3e9e5618482d6a471086d82134612314546435094f600f33cee` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/map.rs` | `crates/rtc-cranelift/src/bforest/map.rs` | `ab2ffe4d73f5e229d0b381fd80e14c1a41c84c8fcaf9130de954008d3e0f8d5e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/lib.rs` | `crates/rtc-cranelift/src/bforest/mod.rs` | `a2d0de19e98306c9d7ee427fb4c93ac3a7b0375850568a6febebdb509a1cf751` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/node.rs` | `crates/rtc-cranelift/src/bforest/node.rs` | `abefa0f3a0e1db8628dd2caf3aa85b875f7e961f71854e16944019352c66b1c6` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/path.rs` | `crates/rtc-cranelift/src/bforest/path.rs` | `ec2f1196b200f06612e6d31cdd2da32e0af7d5626dfbb096dcd5b658df63a022` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/pool.rs` | `crates/rtc-cranelift/src/bforest/pool.rs` | `101263f93185d5c0b06bf409aa8f4ddfb35cae071b8752202bcebee6a1b3b3e9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bforest/src/set.rs` | `crates/rtc-cranelift/src/bforest/set.rs` | `1599d5bce5de34891e2c403c455377effef2e1bcf463062c9c73029acf6a4363` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/binemit/mod.rs` | `crates/rtc-cranelift/src/binemit/mod.rs` | `b71eceb497ed3ef3e2201be15245810b8c8c5a0a4419feadeccff933865e79a3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bitset/src/compound.rs` | `crates/rtc-cranelift/src/bitset/compound.rs` | `f8b5098782260b6407b0e0972e5dccc177c8b1ee280720bd39bdaff07a36cafa` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `Vec` in place of `TryVec` |
| `cranelift/bitset/src/lib.rs` | `crates/rtc-cranelift/src/bitset/mod.rs` | `f8df4142218c08cda5e38bb5087a8e2869e694acdec228a4a163d1eb1156d6b1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bitset/src/scalar.rs` | `crates/rtc-cranelift/src/bitset/scalar.rs` | `cb85685c57691c39932d6327a98ecc1d8743efab444ef262d19bf7d892b4253d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/branch_to_trap.rs` | `crates/rtc-cranelift/src/branch_to_trap.rs` | `8cd2db62882ad0addf4a66ad2e3107f5c77c44d0bede4e5094aeed66968c11a9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/constant_hash.rs` | `crates/rtc-cranelift/src/constant_hash.rs` | `8f53afb38891fbdab8553c7a89e61f0ce30947a22fb24ae84523c9a1ab025c3f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/context.rs` | `crates/rtc-cranelift/src/context.rs` | `5858ce0de7065543ac30b490428c9e56063b1e372220729f8e5f06904dddc7f9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the inliner |
| `cranelift/control/src/lib.rs` | `crates/rtc-cranelift/src/control/mod.rs` | `c8d0ed8144b1605446d722cf530fc96e43ac83a9c32949a6b6d7a4da65f8aa92` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/control/src/zero_sized.rs` | `crates/rtc-cranelift/src/control/zero_sized.rs` | `523f2daf803a1869b6f5728a0e6f5b7b4b88455cdcfd9b47bb63ff7d3538c656` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ctxhash.rs` | `crates/rtc-cranelift/src/ctxhash.rs` | `85f09304968ecf506d3ecafc31ddb52c91d802c21ab44a98f37ea2ac38f78bba` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; an open-addressing table over `Vec` in place of `hashbrown`, with tests |
| `cranelift/codegen/src/cursor.rs` | `crates/rtc-cranelift/src/cursor.rs` | `f5bae98116c70619334832ead6ee749f29f6777310296fdb388ee85cf503cde5` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/data_value.rs` | `crates/rtc-cranelift/src/data_value.rs` | `1b0a135bcc1eb03555e3a6d0a5f4fadee3c25ca2a06cfa1eed033b9d9abaef51` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the two functions that read and write raw memory |
| `cranelift/codegen/src/dbg.rs` | `crates/rtc-cranelift/src/dbg.rs` | `333ebc4fd0ac5ade2b129eef44a64a9c554718431dc78f22c9e11ffbd8eea342` | kept | |
| `cranelift/codegen/src/dominator_tree.rs` | `crates/rtc-cranelift/src/dominator_tree.rs` | `09ec3521a8def4c430fab91de2884b9cfd1f5a28f1dac6667bd441f6f4c4ed47` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/dominator_tree/simple.rs` | `crates/rtc-cranelift/src/dominator_tree/simple.rs` | `3c1daa640060a1907d39b41b37a81db1f5e931da3edc10b51b402e53e4ad29b3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/egraph/cost.rs` | `crates/rtc-cranelift/src/egraph/cost.rs` | `5b463fcaf6f7767b02a992caf547d4fd657a3a68f02eac9897d5b631a5b189e3` | kept | |
| `cranelift/codegen/src/egraph/elaborate.rs` | `crates/rtc-cranelift/src/egraph/elaborate.rs` | `c2f4681af0869fff91fd5addd70203e97e23185ea69606043b4a9cb1d4a5ed03` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/egraph/mod.rs` | `crates/rtc-cranelift/src/egraph/mod.rs` | `a56f6afd6caf72d193006a83763b8477790386c8aa37a75723a1dbec1701e308` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/iter.rs` | `crates/rtc-cranelift/src/entity/iter.rs` | `61fefdc49cafad4cacba5f5a7ad2396a23160642c688a7f0b0734277391847cd` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/keys.rs` | `crates/rtc-cranelift/src/entity/keys.rs` | `b8c2fba26dee15bf3d1880bb2b41e8d66fe1428d242ee6d9fd30ee94bbd0407d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/list.rs` | `crates/rtc-cranelift/src/entity/list.rs` | `646eefcba9b4aafde5e243d8a7f4e0f998867d0197d69504a598dbd4c16813a6` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/map.rs` | `crates/rtc-cranelift/src/entity/map.rs` | `0990e011a392d5f2024e80653607cac1bcb35a25cc78d6c5afb8cc7a4e732973` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/lib.rs` | `crates/rtc-cranelift/src/entity/mod.rs` | `556c8540d20dc22e299c32b8078c9d6befd38638295cb495558ff6ec75c57e4d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the form of `entity_impl` for types built through functions |
| `cranelift/entity/src/packed_option.rs` | `crates/rtc-cranelift/src/entity/packed_option.rs` | `ac190d67bcfc7d64c95344ed63c89d545c8dbd9cf710c5d44aef0adcc5730394` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without `TryClone` |
| `cranelift/entity/src/primary.rs` | `crates/rtc-cranelift/src/entity/primary.rs` | `dd48b1b61ca7e0f87a612a173f1ef5f765864b2bdc6b6308bc77004fe3a3012e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/set.rs` | `crates/rtc-cranelift/src/entity/set.rs` | `60cc38f977d8675a86921eff1085038eca8b17a202a8178d6811d1bed9f87438` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/entity/src/sparse.rs` | `crates/rtc-cranelift/src/entity/sparse.rs` | `783d2354d525c053477d805e582ff2a704ed2044b039a664b0460312714168c7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/flowgraph.rs` | `crates/rtc-cranelift/src/flowgraph.rs` | `3c25fbf737ffd24b1affd3fdf6a3c11e2f8ed08a9bdcdae9f2ab592718484b98` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/frontend/src/frontend.rs` | `crates/rtc-cranelift/src/frontend/frontend.rs` | `7b7012ac1af8dce19364fe34c4115a92c7d0b0ba8d4bf1dbe2e3bc454d90f059` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/frontend/src/frontend/safepoints.rs` | `crates/rtc-cranelift/src/frontend/frontend/safepoints.rs` | `51c675d15eb0308bc5c4a17aae51e8c11795582566fd2d1968a034aab55ad1c2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/frontend/src/lib.rs` | `crates/rtc-cranelift/src/frontend/mod.rs` | `df2a970239f2dbf6f7324542dd4fcd84c1b84022827b8bf8e85998b99d7d6346` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; failures print both texts in place of a diff of `similar` |
| `cranelift/frontend/src/ssa.rs` | `crates/rtc-cranelift/src/frontend/ssa.rs` | `c4e893320077c6f9ab81dfc71bfc1b34217bf98f39f5205031b0c7f14707008d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/frontend/src/switch.rs` | `crates/rtc-cranelift/src/frontend/switch.rs` | `0f073f2e8bdcf96423e2ec941ca6e3ed347e76dc8c2fc2460c94d26cc5614740` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/frontend/src/variable.rs` | `crates/rtc-cranelift/src/frontend/variable.rs` | `68ca154dc493ec96e09903e5edf621d2d695b1b41f3737801e33582449b351b1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/inst_predicates.rs` | `crates/rtc-cranelift/src/inst_predicates.rs` | `f025a3b8ade28f0713167486fe639b76fe3268178d3dc7c98234fd31c0eadb76` | kept | |
| `cranelift/codegen/src/ir/atomic_rmw_op.rs` | `crates/rtc-cranelift/src/ir/atomic_rmw_op.rs` | `f4bb1aba71533f50a27e0da76e22d06bf02e0a6af5bf77401576b5598b7d2725` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/builder.rs` | `crates/rtc-cranelift/src/ir/builder.rs` | `9b11922fcfeaac050afa15d15bd9066414ebe6f5e8f0864e0123ca28e3d5598c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the test of the deprecated `iadd_imm` |
| `cranelift/codegen/src/ir/condcodes.rs` | `crates/rtc-cranelift/src/ir/condcodes.rs` | `9437164b5ace4099f30b78d769d64c4f49d808fba735459c53efbd7720e5c985` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/constant.rs` | `crates/rtc-cranelift/src/ir/constant.rs` | `4dd8b4081ddb5d06f213799fb7f62cb8ef3129e649d0156d13cc0a09ad3451ee` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/debug_tags.rs` | `crates/rtc-cranelift/src/ir/debug_tags.rs` | `9c450db575d75823d2c012ce78dc28d97cc8735dfa3493097ef627936d723ae1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/dfg.rs` | `crates/rtc-cranelift/src/ir/dfg.rs` | `3c2ca011ee62f670c6710ad14095f5b2485baf014810b5db69464eb6bad3ada2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/dynamic_type.rs` | `crates/rtc-cranelift/src/ir/dynamic_type.rs` | `7846d442aaf285230a75569ab7f8902150ea77362ce5688b5cc022bef2c846ce` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/entities.rs` | `crates/rtc-cranelift/src/ir/entities.rs` | `fc4a0a6a18c029f904734faff479cee58a03b24a9375186a642fcae881e7af2e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/exception_table.rs` | `crates/rtc-cranelift/src/ir/exception_table.rs` | `f6735644b60732c237b1789825481ecc44af8b5c56274b35c683d18f008d32bf` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/extfunc.rs` | `crates/rtc-cranelift/src/ir/extfunc.rs` | `6ff0b845085ab332410848f2ffec5cae99194b7002326b47e250d8716e854e47` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/extname.rs` | `crates/rtc-cranelift/src/ir/extname.rs` | `26202c29cdaa85447964fcb3e3302e88399889e7d80729ba7631f44fafa4aec6` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/function.rs` | `crates/rtc-cranelift/src/ir/function.rs` | `93b755905bbec58d3c1d942d5becb2e234e24a247a295e243b05dccb0db805a8` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/globalvalue.rs` | `crates/rtc-cranelift/src/ir/globalvalue.rs` | `96e16834ef1cd3eb0d8ddb2c329f7ae71de2ceb436b12c83aea7c04de7d3818d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/immediates.rs` | `crates/rtc-cranelift/src/ir/immediates.rs` | `8b82f349c24679364bbb4dc09b24adb29549ede3d6fff72a3da3a2d46c21d845` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; the methods of `f32` and `f64` in place of `libm` |
| `cranelift/codegen/src/ir/instructions.rs` | `crates/rtc-cranelift/src/ir/instructions.rs` | `f4cd24fabe6ff5731a2df41379f2714f16e9a34fcb3145008ffabc0dde325dda` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/jumptable.rs` | `crates/rtc-cranelift/src/ir/jumptable.rs` | `8a608eff04acd7e8b6e125f3b86880d30ca527d91cb25aa72adb425a66065fa1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/known_symbol.rs` | `crates/rtc-cranelift/src/ir/known_symbol.rs` | `daad9ff92b224fae0ab3553e7366675830556b146933fec6946c697d635bf48a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/layout.rs` | `crates/rtc-cranelift/src/ir/layout.rs` | `c0db06c6d545891952d31e98f1e9e9dca4d61e6b8ac0d12b0fd43d78199895ff` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/libcall.rs` | `crates/rtc-cranelift/src/ir/libcall.rs` | `9486f0133f7f18a2c8bfe2b34a396e6d6d5964a6f45e68df38d30ecc138c7c7f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/memflags.rs` | `crates/rtc-cranelift/src/ir/memflags.rs` | `86eca7dbacccd90667d0b7f9b5174edf6f2172e878b7318e40431a1179a839dd` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/mod.rs` | `crates/rtc-cranelift/src/ir/mod.rs` | `89022445adf62dc0bd7d84793d70c5b978012ccd695ee960aee2fec308362f52` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/progpoint.rs` | `crates/rtc-cranelift/src/ir/progpoint.rs` | `4c03b2fbebcb8d5af8ff8effd353b9ca66fb5551eaf2434376617390c66047a8` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/sourceloc.rs` | `crates/rtc-cranelift/src/ir/sourceloc.rs` | `e7d6af3ecdb079696311bf979dbafa78e6af424e086d1795abe09f9b641df597` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/stackslot.rs` | `crates/rtc-cranelift/src/ir/stackslot.rs` | `844f1cf1f5cfbbfc76f7c23417c2872ef14d0429c2bedfaedd6e227d687bed22` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/trapcode.rs` | `crates/rtc-cranelift/src/ir/trapcode.rs` | `fe5a0b09e35a87308acc57b3de03d61e5607061e9734862799e95437907fdb3a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/types.rs` | `crates/rtc-cranelift/src/ir/types.rs` | `b5e3bc6e1be08d33ccdb348bc0144f77db07b1db6a8d331341e0a8714cbf4953` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/ir/user_stack_maps.rs` | `crates/rtc-cranelift/src/ir/user_stack_maps.rs` | `8576760a62070eb59720ba69edf35004b31e002ddd076b1bee4ced2ff7a85706` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/abi.rs` | `crates/rtc-cranelift/src/isa/aarch64/abi.rs` | `ed05ec6526209fc6c12f0682115aa361638ae72e17efca6d2aa43b378223d62c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst.isle` | `crates/rtc-cranelift/src/isa/aarch64/inst.isle` | `68fa7308c2c06ccb556a9181e5c1b23f423c3376641bcee1ef9e4000c6f187bc` | kept | |
| `cranelift/codegen/src/isa/aarch64/inst/args.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/args.rs` | `f88850c67ff3179eedc9958da6b7fff468ea9ed97776e9717ed1f415657bf3c7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/emit.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/emit.rs` | `568d3efb081659f932671cac9e1d8e9297d7435549139b8c8c43caa2178c0fde` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/emit_tests.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/emit_tests.rs` | `63712c647740a3d01b1caed617958116fd5c2c20acb3b7e7be1c17938cdcbfa7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/imms.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/imms.rs` | `036e2d255c3fc7b367be239f05a85825bc193bcbea41a2028ede7f141ad6cbf1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/mod.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/mod.rs` | `f0a88000351fa516a7e72027a0b1f52d18bfd8a54ef94e4e5a8587fb20bd5a23` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/regs.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/regs.rs` | `8a1ed57a2c2670e7f539c3664e7a02b6dd8f527b114e83de9be8e72a2937a910` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/unwind.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/unwind.rs` | `0d06a94e614794057f224554060c8d6e0da0a01e021b92c33a1dbb3854b414f6` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst/unwind/systemv.rs` | `crates/rtc-cranelift/src/isa/aarch64/inst/unwind/systemv.rs` | `c31106016fed2d87a0435ef5857f6abeb5f3c953c2b2abc8af1256336cc5e46e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/inst_neon.isle` | `crates/rtc-cranelift/src/isa/aarch64/inst_neon.isle` | `61f4eecfa087eb1eee1bdb74678da7bc3093edc7d17a13cc3bcc44eb04d0c420` | kept | |
| `cranelift/codegen/src/isa/aarch64/lower.isle` | `crates/rtc-cranelift/src/isa/aarch64/lower.isle` | `2bab7cc4d69c26bbfad43d0860e53ab30a79a0825a5ea9f6e7b410bd6642e1cb` | kept | |
| `cranelift/codegen/src/isa/aarch64/lower.rs` | `crates/rtc-cranelift/src/isa/aarch64/lower.rs` | `ff0877eda67fa23d36eefb659c3d6da3cd3c31c28d2ed408c073f8c0d860dd8b` | kept | |
| `cranelift/codegen/src/isa/aarch64/lower/isle.rs` | `crates/rtc-cranelift/src/isa/aarch64/lower/isle.rs` | `a53d5311c7daab7f93af8d08bb113df0431982acbe7abf9c06df76830f57ad41` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/lower/isle/generated_code.rs` | `crates/rtc-cranelift/src/isa/aarch64/lower/isle/generated_code.rs` | `276636df919d6019137a08a44bbd3f16049dd3c7eb53558e25e3bb851d9e6b54` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/aarch64/lower_dynamic_neon.isle` | `crates/rtc-cranelift/src/isa/aarch64/lower_dynamic_neon.isle` | `61c8094d5cb71f86744cc30ad9836d0d7dac2be827627260fd44c7156b30db8b` | kept | |
| `cranelift/codegen/src/isa/aarch64/mod.rs` | `crates/rtc-cranelift/src/isa/aarch64/mod.rs` | `b8dd4827beb76ad2f0fc1fb3ab569d7a64f6f3b669cd955c41783257f35fd552` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only System V unwinding |
| `cranelift/codegen/src/isa/aarch64/settings.rs` | `crates/rtc-cranelift/src/isa/aarch64/settings.rs` | `ccf4f7d6181c9888e83cb5e81808e7a49df75a2df55a2a37f31f0e5b0f411d23` | kept | |
| `cranelift/codegen/src/isa/call_conv.rs` | `crates/rtc-cranelift/src/isa/call_conv.rs` | `1a95de6ae0b8fd3247873fbe45808a8d0d88691f1e6c833fb00dffc04e9b0c27` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/mod.rs` | `crates/rtc-cranelift/src/isa/mod.rs` | `a15c7591474d26703f017b5eb986acac3c7dae6c35fe4cac7028d64c357b4545` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only x86_64 and aarch64 |
| `cranelift/codegen/src/isa/unwind.rs` | `crates/rtc-cranelift/src/isa/unwind.rs` | `21f771ed883c85c00f24858815a5fc867560d4e653cb7fd0095fab78be13f568` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only System V |
| `cranelift/codegen/src/isa/unwind/systemv.rs` | `crates/rtc-cranelift/src/isa/unwind/systemv.rs` | `d516d91c053fc7ac956e6e3a14f31a9c3b98df373a8c6ca9506ba8863c64cd4f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; the expression of `Aarch64SetPointerAuth` given as bytes |
| `cranelift/codegen/src/isa/winch.rs` | `crates/rtc-cranelift/src/isa/winch.rs` | `d3790b93d52fa6857d8ee0bf642c96988cb6fef2f14f5bd1c997943c72fe0610` | kept | |
| `cranelift/codegen/src/isa/x64/abi.rs` | `crates/rtc-cranelift/src/isa/x64/abi.rs` | `6223a7d31fbed72f4447f544c541d84cf7ca8c63c2160c4902fcd5769af2cc28` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst.isle` | `crates/rtc-cranelift/src/isa/x64/inst.isle` | `c7cd3d8924f0ea2a00a96ea6dc76e7d0ae133f9c3ff8b4c8a9ebb6a2de14bf4d` | kept | |
| `cranelift/codegen/src/isa/x64/inst/args.rs` | `crates/rtc-cranelift/src/isa/x64/inst/args.rs` | `e1682c7f907cdb14ed6434f7fa3f679de5f00b90146476359b9cb08f392cb282` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/emit.rs` | `crates/rtc-cranelift/src/isa/x64/inst/emit.rs` | `ca1ee5cb5e19bd39a95d26487788beb252d42dda90e93f505a5a7ffe936eca44` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/emit_state.rs` | `crates/rtc-cranelift/src/isa/x64/inst/emit_state.rs` | `04b7bdb7140947c966fb4e917e479e92acaf6a89647ff3acfba543886eca4c28` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/emit_tests.rs` | `crates/rtc-cranelift/src/isa/x64/inst/emit_tests.rs` | `3c615d0d17a69a8efb5a2016bb0bcfc37b31acc76b309c16702487d02c38c7df` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/external.rs` | `crates/rtc-cranelift/src/isa/x64/inst/external.rs` | `b2ac7b75ebdfedc4debaf1b20432a87b702557f7e1087a3395637f28c633509a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/mod.rs` | `crates/rtc-cranelift/src/isa/x64/inst/mod.rs` | `28c3b32aac25a2363529ab3dd5d24703d4eacdc0bbb631e74fd2816431aa02e7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/regs.rs` | `crates/rtc-cranelift/src/isa/x64/inst/regs.rs` | `3f38ef9e5810f98c173b549ab23113509e053858df1a6cc39860e74ca0cd6e63` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/stack_switch.rs` | `crates/rtc-cranelift/src/isa/x64/inst/stack_switch.rs` | `b632eef0fb35955e02aecedb88d96b5604a4d57c2d9400d5d57fc737952de283` | kept | |
| `cranelift/codegen/src/isa/x64/inst/unwind.rs` | `crates/rtc-cranelift/src/isa/x64/inst/unwind.rs` | `3ef395c2108a0a3b5e48e52453276e212ea92f644a5007c427ed60f12c8daf1b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/inst/unwind/systemv.rs` | `crates/rtc-cranelift/src/isa/x64/inst/unwind/systemv.rs` | `cdfa8b5e353dda6296fbad7fce37aa5ae16daed9669bca575cdcd9835c650a9a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/lower.isle` | `crates/rtc-cranelift/src/isa/x64/lower.isle` | `f65af22c30e8b71aff398168b552ec8ae350f228789fbafe714973fa60b8ae04` | kept | |
| `cranelift/codegen/src/isa/x64/lower.rs` | `crates/rtc-cranelift/src/isa/x64/lower.rs` | `5dfe498bf2ec37f7c6ba1f3add80bf21658a617a6295970547ff38ccc95f2e37` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/lower/isle.rs` | `crates/rtc-cranelift/src/isa/x64/lower/isle.rs` | `b6b101d903244463ab9d8546c2d9a08e53ae2083f4cbdd079027cc8f5dabcc10` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/lower/isle/generated_code.rs` | `crates/rtc-cranelift/src/isa/x64/lower/isle/generated_code.rs` | `f5c5067c43c155b8e1ea2445e1262c4861a45c6b232423467bb61c1006bbb508` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/isa/x64/mod.rs` | `crates/rtc-cranelift/src/isa/x64/mod.rs` | `68c1ed62551e5ffc89368b9bdf941b8a6b425b891a16aca079999367f097b393` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only System V unwinding |
| `cranelift/codegen/src/isa/x64/settings.rs` | `crates/rtc-cranelift/src/isa/x64/settings.rs` | `776ceffd5863fb818eeafd626b026bfd1f4a3432a0f1d7122aed48bd9837e719` | kept | |
| `cranelift/codegen/src/isle_prelude.rs` | `crates/rtc-cranelift/src/isle_prelude.rs` | `3605c7c78c17c3b09e3c3b0854913725c6107e66f3b431dd03d7d9b47dd5a3f6` | kept | |
| `cranelift/codegen/src/lib.rs` | `crates/rtc-cranelift/src/lib.rs` | `0760fbd34117fed010d6df1a78ab35f4404331d4ac128899b5044f25d8c2986b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; the modules of the ten crates, the maps with the Fx hash and a `trace!` that only checks its types |
| `cranelift/codegen/src/loop_analysis.rs` | `crates/rtc-cranelift/src/loop_analysis.rs` | `caf04f6935be558529195392abfb47d2618db8d3334585c014773f3a622821d8` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/abi.rs` | `crates/rtc-cranelift/src/machinst/abi.rs` | `1b0d8e2875660e662df69d6ad1c70a34b5c3b325d69a9b32c17dca1ed326d16f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/blockorder.rs` | `crates/rtc-cranelift/src/machinst/blockorder.rs` | `1efd6d79874af6ed7239d64c0b805dc8daaa78a448895a372cd71661fde0507e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/buffer.rs` | `crates/rtc-cranelift/src/machinst/buffer.rs` | `4d208e56219a3cd3055e648b692afc8bfd29a310d933ae9b4d33776cab8f080d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/buffers.rs` | `crates/rtc-cranelift/src/machinst/buffers.rs` | `089d06ca6da894b17db6aae18f438032df9f9c4d1e830e2adb3f403b49cf5e19` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/compile.rs` | `crates/rtc-cranelift/src/machinst/compile.rs` | `366a720aa11dd7ca394a53cbd259640e81afc689ff0372124b31a33b4f7a9173` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only the backtracking allocator |
| `cranelift/codegen/src/machinst/helpers.rs` | `crates/rtc-cranelift/src/machinst/helpers.rs` | `15657b29c13e68978a764884f984fc010b0a7a5555792d0e67d7db6dcae5929f` | kept | |
| `cranelift/codegen/src/machinst/inst_common.rs` | `crates/rtc-cranelift/src/machinst/inst_common.rs` | `f343eca451c652ae085b18adbbebec2b06a0bf0a2ce2b7bd9dd650aeb3ed4bdc` | kept | |
| `cranelift/codegen/src/machinst/isle.rs` | `crates/rtc-cranelift/src/machinst/isle.rs` | `3c3189a8124e9e224ff6f91852327e162b9f9e713738a247b0a12995e98faf45` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/lower.rs` | `crates/rtc-cranelift/src/machinst/lower.rs` | `5edbc89c769f6ceb4ef8b13230ff6ade2d50e715f239f5427c3e3de8aec1d284` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/mod.rs` | `crates/rtc-cranelift/src/machinst/mod.rs` | `577ad3a8ba0cb966c7570a477a4b2d983bc5f0c6f7faf9d477650a07f436fc1a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only System V unwinding |
| `cranelift/codegen/src/machinst/reg.rs` | `crates/rtc-cranelift/src/machinst/reg.rs` | `14b483ce0e9e7f5584f6852ab7832948d7267f388376aac172e1396870dafae2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/valueregs.rs` | `crates/rtc-cranelift/src/machinst/valueregs.rs` | `10ab2110d64858dd0b5ccac30cfc776035f2a2a65686c641f9b5abbbf1f2b0a2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/machinst/vcode.rs` | `crates/rtc-cranelift/src/machinst/vcode.rs` | `7f775f4b05efa8f8ac721ddf0bc744f7b28e36012e373144126ccdb5bdc5241b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/module/src/data_context.rs` | `crates/rtc-cranelift/src/module/data_context.rs` | `2460d204b85b9d79d9a5fc02e658919570c7ce2bb8642083cff11be1600ceead` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/module/src/lib.rs` | `crates/rtc-cranelift/src/module/mod.rs` | `b071126a92a15708fd25915e008ed23104d99c4a15fa8f28b8f394093da613b4` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/module/src/module.rs` | `crates/rtc-cranelift/src/module/module.rs` | `c816701e2e962aca842957a3dac69a017ddf8bb5456ca32ba721626dd8a8849f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `ModuleError::Backend` holds a text in place of an `anyhow::Error` |
| `cranelift/module/src/traps.rs` | `crates/rtc-cranelift/src/module/traps.rs` | `74a12f48fed59d700da8046705250403279b1276cb4f1c517557f06aae8d7b00` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/nan_canonicalization.rs` | `crates/rtc-cranelift/src/nan_canonicalization.rs` | `6781e180a8511555f1bda828d7481991cd700304cf8377017464d987a2820161` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/object/src/backend.rs` | `crates/rtc-cranelift/src/object/backend.rs` | `41730fb7cd5cd19c5fbf8325817ebc771594cc3e3f38bcd57a2548a1c15fd6df` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only ELF for x86_64 and aarch64; an unsupported relocation is an error in place of a panic; the personality and the language-specific data of a function |
| `cranelift/object/src/lib.rs` | `crates/rtc-cranelift/src/object/mod.rs` | `093dcbee6e227cb2f00708a1d2c02e4f2d62999af28d639124f953981e355d1a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the version constant and the export of `object` |
| `cranelift/object/src/unwind.rs` | `crates/rtc-cranelift/src/object/unwind.rs` | `8e9301b1c6b289e5033d9588d232205a2569b306ef6435529e7aa37a926f65d9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only ELF; a text in place of `anyhow::Error`; addresses relative to their place, and a CIE with the personality for the functions with language-specific data |
| `cranelift/codegen/src/opts.rs` | `crates/rtc-cranelift/src/opts.rs` | `0c54d8b979e1ad19b4791e137960a3b2d5bef16c30b09617f4c845a66b75b603` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/opts/arithmetic.isle` | `crates/rtc-cranelift/src/opts/arithmetic.isle` | `55219e9c6d0604985b9cd5a40419bdf4e4aee30e3e7cca2b527bac3fb3da71d9` | kept | |
| `cranelift/codegen/src/opts/bitops.isle` | `crates/rtc-cranelift/src/opts/bitops.isle` | `13c01968ff2e479a169789290161d105edcfb48e66f588e33e11c6f72fb698ba` | kept | |
| `cranelift/codegen/src/opts/cprop.isle` | `crates/rtc-cranelift/src/opts/cprop.isle` | `89a4857121b482ec434075f493f88ce56bce238f900276d8b143f8df3fe6d0ed` | kept | |
| `cranelift/codegen/src/opts/div_const.rs` | `crates/rtc-cranelift/src/opts/div_const.rs` | `000afe2de635f63036eb79134f225cb44224888592e82c4b4691672f8ffa9cc4` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; random pairs in place of `proptest` in the property tests |
| `cranelift/codegen/src/opts/extends.isle` | `crates/rtc-cranelift/src/opts/extends.isle` | `ec5ee8ebe711f0157bbeba224c13fabc37d1e63abeca215d1957793524c3a396` | kept | |
| `cranelift/codegen/src/opts/generated_code.rs` | `crates/rtc-cranelift/src/opts/generated_code.rs` | `b939a0ba7d8988a78cc2c12a19fca5c1540a999d5736b4ccef441d92be78ae51` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/opts/icmp.isle` | `crates/rtc-cranelift/src/opts/icmp.isle` | `4f7008fcf4b16b40791557c6b164d11deac7095b1c292c7b3cb1e8ed84d88a58` | kept | |
| `cranelift/codegen/src/opts/remat.isle` | `crates/rtc-cranelift/src/opts/remat.isle` | `50ebce365ae778d7f1899b59f7ca8f76f1a41116c00a626bd9d08e3b19768bcf` | kept | |
| `cranelift/codegen/src/opts/selects.isle` | `crates/rtc-cranelift/src/opts/selects.isle` | `c38a792c975d6a516fa5361a75a4c35ff1f02984f58712d56ee1449fac1f33a9` | kept | |
| `cranelift/codegen/src/opts/shifts.isle` | `crates/rtc-cranelift/src/opts/shifts.isle` | `e2ef823185030880ef95d9544234609158f7438b0fce8818dac9a2e3a2fd4c6f` | kept | |
| `cranelift/codegen/src/opts/skeleton.isle` | `crates/rtc-cranelift/src/opts/skeleton.isle` | `08d7ff3842755bd071b59f9f3d4b50386c39a09e89a7cbdf5f61c6c291fc08b7` | kept | |
| `cranelift/codegen/src/opts/spaceship.isle` | `crates/rtc-cranelift/src/opts/spaceship.isle` | `e8edab0906351e8e876c462e2319f28ebd6cefbe3e0030dcc21627c16d4bf1b8` | kept | |
| `cranelift/codegen/src/opts/spectre.isle` | `crates/rtc-cranelift/src/opts/spectre.isle` | `5907470b0a15b5856a22b6a9a30d8d9ae8b6a0a8ff7e621e2b61f858f8320e2a` | kept | |
| `cranelift/codegen/src/opts/vector.isle` | `crates/rtc-cranelift/src/opts/vector.isle` | `9d68bd8bea241d3a98382b1e95872075ad3d71a8b127f267e65bf8bae30f6b85` | kept | |
| `cranelift/codegen/src/post_dominator_tree.rs` | `crates/rtc-cranelift/src/post_dominator_tree.rs` | `4ff57cccd30ba20b3beb25011a8321895f6758ce49d75240cfd5103cf9d69d2c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; random graphs in place of `mutatis` in the property test |
| `cranelift/codegen/src/prelude.isle` | `crates/rtc-cranelift/src/prelude.isle` | `f80d021b9990bfa9fcd7ed03c9fdeb4df8ce57f09e56e6ba55a624cb06d95a4a` | kept | |
| `cranelift/codegen/src/prelude_lower.isle` | `crates/rtc-cranelift/src/prelude_lower.isle` | `44efce33e361409adfc45d79e572cfe0f1263032693550eabfbff7dae809b729` | kept | |
| `cranelift/codegen/src/prelude_opt.isle` | `crates/rtc-cranelift/src/prelude_opt.isle` | `5b56a77a1c93926764faea20bc21c5b7b59a19ecbb153fc6441f67ba04ff2877` | kept | |
| `cranelift/codegen/src/print_errors.rs` | `crates/rtc-cranelift/src/print_errors.rs` | `34c9dc5976a10f5207d0ab0136287b8862ad824ba1404f76a6448ec3b67a284f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| — | `crates/rtc-cranelift/src/random.rs` | — | new | |
| `cranelift/codegen/src/ranges.rs` | `crates/rtc-cranelift/src/ranges.rs` | `398eadbd99be21128ea196d1ec167f449e1458dc68452b2f143362f81281f44d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/cfg.rs` | `crates/rtc-cranelift/src/regalloc2/cfg.rs` | `1c7ab8184343e1ee32715c5556f0ea2798ee2934a377acd29a4f8ddac93c0e38` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/checker.rs` | `crates/rtc-cranelift/src/regalloc2/checker.rs` | `b12693909108cce3d47efd416e32a564a4b9dcb7e34ffa2514123c704d44d01f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/domtree.rs` | `crates/rtc-cranelift/src/regalloc2/domtree.rs` | `e818236e614099ed15a562f333d517a8fef64bff9f2a357978e7a6a1afd4e5c2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/index.rs` | `crates/rtc-cranelift/src/regalloc2/index.rs` | `299f2b2c82a1f1d40caf85b716b912764b7db0f9f3c99c181797f4a23cdbd54c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `define_index` is private to the crate |
| `regalloc2: src/indexset.rs` | `crates/rtc-cranelift/src/regalloc2/indexset.rs` | `2441d1791c4c556a8c9dce0e12d7546a8680f19069534cff7e1d1cc4e5837881` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/data_structures.rs` | `crates/rtc-cranelift/src/regalloc2/ion/data_structures.rs` | `2c0a2540529300006193d9892ab715b30facada81904ae76521ac794a6d56c30` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `Vec` in place of the vectors over `bumpalo`, and no `unsafe` wrapper |
| `regalloc2: src/ion/dump.rs` | `crates/rtc-cranelift/src/regalloc2/ion/dump.rs` | `81563d146296fb9bcb43dbd206809fe0643d799e61a860b3505378fc02a113ca` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/liveranges.rs` | `crates/rtc-cranelift/src/regalloc2/ion/liveranges.rs` | `54fc8d0b21da2b13c1119ec632457becd7ec465ca3657473ec51962a295264d9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/merge.rs` | `crates/rtc-cranelift/src/regalloc2/ion/merge.rs` | `e8e865382635b6a119c44a59713133443f02732ddceded14022ea940c89cf9c2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/mod.rs` | `crates/rtc-cranelift/src/regalloc2/ion/mod.rs` | `6f4af8e664533ed37ce3a3b1d28df4fa0b389fe1e5851f3d7daf41af029732c7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/moves.rs` | `crates/rtc-cranelift/src/regalloc2/ion/moves.rs` | `4ce16d9d68f4135e95084411da9b829cfdb3b2a54df2c06c4a3a0b9c79d09f57` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/process.rs` | `crates/rtc-cranelift/src/regalloc2/ion/process.rs` | `f5d2454496efcf22a2921520ee140a6112b773a416a4f62dfdc0284459aa404a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/redundant_moves.rs` | `crates/rtc-cranelift/src/regalloc2/ion/redundant_moves.rs` | `6e5ca6d1936083ad11f258373809d77e38cb58854deb3ca187414dbcdd4f00c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `copied` in place of two closures |
| `regalloc2: src/ion/reg_traversal.rs` | `crates/rtc-cranelift/src/regalloc2/ion/reg_traversal.rs` | `eeec07784cbcffd9c95ce9cc587d9bc8c80d4d8eb2cb9f8ac408f4777738c7a2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/requirement.rs` | `crates/rtc-cranelift/src/regalloc2/ion/requirement.rs` | `4a6ab37977bc88e7fad0d435109263ee57e2417fae652eafc383743328fb57d0` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ion/spill.rs` | `crates/rtc-cranelift/src/regalloc2/ion/spill.rs` | `f9c76f9a3f17e3278ec7adb12ead27edfad5d40441f497f69bf0fe204baab379` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/lib.rs` | `crates/rtc-cranelift/src/regalloc2/mod.rs` | `ec13946d65339b239ee4ba2230953415feacd916f925c2c0c68e025fbb6785af` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the fast allocator and the `bumpalo` types; a note on the relicensing under the notice of Mozilla |
| `regalloc2: src/moves.rs` | `crates/rtc-cranelift/src/regalloc2/moves.rs` | `4e67a51f7bca84f1112d2a13705eddcf29c5f3ea0b3963f354a25aea5ddf491a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/postorder.rs` | `crates/rtc-cranelift/src/regalloc2/postorder.rs` | `9dfa78f13463f10f56c0f6e8f8026b1a36c63be52ae1d9021e1f3886b7f672b0` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `regalloc2: src/ssa.rs` | `crates/rtc-cranelift/src/regalloc2/ssa.rs` | `6876da55dfef649f81d211bca1320018e65c2c5ac1825faf8a8a8b22e48be8be` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/remove_constant_phis.rs` | `crates/rtc-cranelift/src/remove_constant_phis.rs` | `28210ee1156fbd1b41ba1de8623ec820305290a00d6194f88b96c57d0f8f5f82` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; `Vec` in place of `bumpalo` |
| `cranelift/codegen/src/result.rs` | `crates/rtc-cranelift/src/result.rs` | `3619365705d150440b2d0a122f6579c4bcccd08517c0b5bf84b0a0fd75e83abe` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `rustc-hash: src/lib.rs` | `crates/rtc-cranelift/src/rustc_hash/mod.rs` | `6928d71e403482e0e6f3324fbcef23a731c9236a5315db829f4020991064c5fa` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the seeded state |
| `cranelift/codegen/src/scoped_hash_map.rs` | `crates/rtc-cranelift/src/scoped_hash_map.rs` | `488af2e77c3186b193143fc0a38b23d86d9fea205221af359f05c1c7e98e29d9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/settings.rs` | `crates/rtc-cranelift/src/settings.rs` | `acd55caa9bb83a856cf9f7dafbe950516303bee2f226bc189c5089686f1e7e56` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the setting of the fast register allocator |
| — | `crates/rtc-cranelift/src/smallvec.rs` | — | new | |
| `cranelift/codegen/src/take_and_replace.rs` | `crates/rtc-cranelift/src/take_and_replace.rs` | `ae15c89530719a7f8b7276d8d6a10f4d0f5626946c6712315f07052ac8ba482d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `target-lexicon: src/data_model.rs` | `crates/rtc-cranelift/src/target_lexicon/data_model.rs` | `17d2a169891723972f726c95d03a20c4a1482464c685028685f48ca976482a1c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `target-lexicon: src/lib.rs` | `crates/rtc-cranelift/src/target_lexicon/mod.rs` | `c372de38d232f90d1aa7142702fd122b00f3b8fcb87b9bb0a2177ed9b7c4b6e7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the triple of the host |
| `target-lexicon: src/parse_error.rs` | `crates/rtc-cranelift/src/target_lexicon/parse_error.rs` | `b3735eabc0fd0a9dfdd6375662f20ec96a79852a00a05a98fb2e421545285e53` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `target-lexicon: src/targets.rs` | `crates/rtc-cranelift/src/target_lexicon/targets.rs` | `e51c256e555be425b8a912460e7c68c42b2788d3ea611908bc6727f7bb4f678a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `target-lexicon: src/triple.rs` | `crates/rtc-cranelift/src/target_lexicon/triple.rs` | `76ca408aeb22b5ac334483dba9024975a65c7d470ae71c9bfd0cf7b8bfa1b5ec` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; the `triple!` macro is private to the crate |
| `cranelift/codegen/src/traversals.rs` | `crates/rtc-cranelift/src/traversals.rs` | `bde1711eb2cf59e79ed3a71584879681f782d151182045615939052ed42bc79b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/unreachable_code.rs` | `crates/rtc-cranelift/src/unreachable_code.rs` | `68190745e3ccdccde6ea499d38ebeb44b8eee6785bdf8403801bdba31cdf09ba` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/value_label.rs` | `crates/rtc-cranelift/src/value_label.rs` | `ddd031451da6fcd417da826f25e9a83a025ea191c7ac9d53c29056b174071000` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/verifier/mod.rs` | `crates/rtc-cranelift/src/verifier/mod.rs` | `31f896bde9cb9cd62d32fa775342f85349b6028fc608f1e4c41d65720fcc6ae3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/src/write.rs` | `crates/rtc-cranelift/src/write.rs` | `a92a09fb885eb79ce1b9aa6c040f593ea348f7968f669a4693e07ed96fee2b1e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/bitset/tests/bitset.rs` | `crates/rtc-cranelift/tests/bitset.rs` | `a6328a130b8a6c6b1b5f9415e706b89a16a04fcc91f739b386371fe66b540b5d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| — | `crates/rtc-cranelift/tests/elf/mod.rs` | — | new | |
| — | `crates/rtc-cranelift/tests/filetests.rs` | — | new | |
| `cranelift/filetests/filetests/alias/check-unset-reset-flag.clif` | `crates/rtc-cranelift/tests/filetests/alias/check-unset-reset-flag.clif` | `73a167f1fd317007ff31add2f0cb0d021ed64078b32f76dee2765a5e2eb3a953` | kept | |
| `cranelift/filetests/filetests/alias/control-flow-join-lossy.clif` | `crates/rtc-cranelift/tests/filetests/alias/control-flow-join-lossy.clif` | `073553ac2382d5cc47a39483a56c70478bad8239c5c5cd2e16692a5b67446d9c` | kept | |
| `cranelift/filetests/filetests/alias/crossing-merges.clif` | `crates/rtc-cranelift/tests/filetests/alias/crossing-merges.clif` | `7a40364d39421e9bc178708a6ac3cf4397ae448b0b8ec6a47ccf06eba477afe6` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-chain.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-chain.clif` | `349632419678b98afbf533cb4959585702b3a67d4f811d38f19d05dd1bcc4c44` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-cross-block.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-cross-block.clif` | `8d27d9c972701a74c103ac271e3711215e39e780783a5489e2f4079c6e9396df` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-no-region.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-no-region.clif` | `8faea6333b2e40912b6af90d23a9a52b36198816b7fe861350bb72459c584818` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-other-region.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-other-region.clif` | `00ada8dc7f03db9570062d354d089c8af652986ab6fdda59ee4595be5acbd754` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-pre-gvn-address.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-pre-gvn-address.clif` | `9c2d3504fbd8128e12fbb7836780bb0474ccdf45f0945d43a581f86f6c0c3ee1` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-then-idempotent-store.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-then-idempotent-store.clif` | `329656593addd5b7e60018e2254c00cc9e19b57cc6ca0e82e76e451229a69034` | kept | |
| `cranelift/filetests/filetests/alias/dead-store-trap-codes.clif` | `crates/rtc-cranelift/tests/filetests/alias/dead-store-trap-codes.clif` | `3f97a2c57417d33d6b8c684ee5b7fc1febb2974d49ee85ec87cb78a03b72c04f` | kept | |
| `cranelift/filetests/filetests/alias/endianness.clif` | `crates/rtc-cranelift/tests/filetests/alias/endianness.clif` | `2ac53e064b17a9adfdb0398a3fec230c3974a57e2b380bf9bc3e87fa49071d79` | kept | |
| `cranelift/filetests/filetests/alias/explicit-no-region.clif` | `crates/rtc-cranelift/tests/filetests/alias/explicit-no-region.clif` | `968dd7df05e60570a870f94249cf397d76d623fe831851f161b966b6936ba480` | kept | |
| `cranelift/filetests/filetests/alias/fence-fallback-across-join.clif` | `crates/rtc-cranelift/tests/filetests/alias/fence-fallback-across-join.clif` | `f1708a988f2b320c6f2804e707f829810c42a69a7abbc9908070def2f48d2191` | kept | |
| `cranelift/filetests/filetests/alias/forward-across-trap.clif` | `crates/rtc-cranelift/tests/filetests/alias/forward-across-trap.clif` | `acf9fb76928cf58b7f761309ebf33cc929a83df6da08ca83bbd1a091ba03168e` | kept | |
| `cranelift/filetests/filetests/alias/idempotent-store-fence-semantics.clif` | `crates/rtc-cranelift/tests/filetests/alias/idempotent-store-fence-semantics.clif` | `7d94b70910cca0ffc411b3fa05817cd1b975e4f974aae67e52fa78f5b20a7edd` | kept | |
| `cranelift/filetests/filetests/alias/idempotent-store.clif` | `crates/rtc-cranelift/tests/filetests/alias/idempotent-store.clif` | `ab4d7050e39bf66e45d3813c4b8a274dfd2dd4502ecd3e91067f600dba317805` | kept | |
| `cranelift/filetests/filetests/alias/inherit-single-pred-exit-state.clif` | `crates/rtc-cranelift/tests/filetests/alias/inherit-single-pred-exit-state.clif` | `02a3cad94a4f3139d930ea564bbf2633152e40e0d0373b65eed50a764b6e8d15` | kept | |
| `cranelift/filetests/filetests/alias/inherit-single-pred-siblings.clif` | `crates/rtc-cranelift/tests/filetests/alias/inherit-single-pred-siblings.clif` | `61f3a84bc980f462f445a153f4a42a3ab3135411599362ee848f22a8cfb7fffa` | kept | |
| `cranelift/filetests/filetests/alias/issue-13961.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-13961.clif` | `43ffe72d5fea0a70625729f175c40638f868e365361be5226f48a387555bea2f` | kept | |
| `cranelift/filetests/filetests/alias/issue-14053.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-14053.clif` | `9ab21d5ae9a0dfd74b12dd2094e09d6dd00e55ef4d8a34b9aaf8b6dcf3494046` | kept | |
| `cranelift/filetests/filetests/alias/issue-14131-atomic.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-14131-atomic.clif` | `cef3b69c42775fd79946d0fb1c1a25082b4295df8e2cca10716528b9804ff8a6` | kept | |
| `cranelift/filetests/filetests/alias/issue-14131.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-14131.clif` | `e9bb1e4cee5895f761f1044c8f9e9ce88b58d3be1ab0c0d0718e1a7e1d73a852` | kept | |
| `cranelift/filetests/filetests/alias/issue-14312.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-14312.clif` | `21d1f7855d51e14b4b96d2e5212c231158e77e00963e8b5b061253e8d8c37599` | kept | |
| `cranelift/filetests/filetests/alias/issue-14573.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-14573.clif` | `975fa54152981ec1ccd8258c8e669b1fc22b5a88e07340fbe53bcf3e96a679d0` | kept | |
| `cranelift/filetests/filetests/alias/issue-15053.clif` | `crates/rtc-cranelift/tests/filetests/alias/issue-15053.clif` | `36ef61d7fa74e92306f9ec02a79a6123caf64aaca97136042cb7babfc8b1e92e` | kept | |
| `cranelift/filetests/filetests/alias/join-order-independence.clif` | `crates/rtc-cranelift/tests/filetests/alias/join-order-independence.clif` | `06fcd9250610aa5c4020bb073717caa11cc980d12a8fbd398536bd569782f5fc` | kept | |
| `cranelift/filetests/filetests/alias/join-single-predecessor.clif` | `crates/rtc-cranelift/tests/filetests/alias/join-single-predecessor.clif` | `5053b69adfce18b86d4ba900d2746da2085b9781a48144d300eb90a887a5e861` | kept | |
| `cranelift/filetests/filetests/alias/merge-token-identity.clif` | `crates/rtc-cranelift/tests/filetests/alias/merge-token-identity.clif` | `10af02b719163749b0559043ae0768595533dd1f07156b9ffcff42d2af68400f` | kept | |
| `cranelift/filetests/filetests/alias/no-region.clif` | `crates/rtc-cranelift/tests/filetests/alias/no-region.clif` | `2f4f27e59bcf54409a2cd331c04fb55a812689c98b72800d2e518433d9297b89` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-all-regions-observed.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-all-regions-observed.clif` | `3c45a37a123e89b85830abb97ed1e199e4f2b87e097e71db9281c07bfb2f0834` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-atomic-store-before-trap.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-atomic-store-before-trap.clif` | `f567f4db6ce842f5adc1e349c439ff15b4b66a4582ac4f21c987f9e8d042ef71` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-cross-region.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-cross-region.clif` | `358a304af000ec28f2a114de125a0b323d65d34d04823a92d0d399ea82920edf` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-different-location.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-different-location.clif` | `8e56d4f05f61ad2e2389af52e1beee0381b8e9bddfc0307498b7b2dc96fadefe` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-diverging-loop.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-diverging-loop.clif` | `6f67fc1103bbc63ada2119f28e15dded51a7af9533fdb0c2675e72a47dd3e57a` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-fence-between.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-fence-between.clif` | `6d66c8cc68b518b316f86b0feec2999b1e06a88e2dd7b502587be6cccc4d9b7e` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-loop-carried.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-loop-carried.clif` | `af4a31a0cf3f39b3faa21c761ac88537bac905fec9ff44eeca8ecef11515f2cd` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-not-post-dominated.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-not-post-dominated.clif` | `8e91cd4525dde2f6843492ac294e3b4b0e87fb2cafb7ba7865a0f1c9e5042e1b` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-region-observed.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-region-observed.clif` | `c90b7c86028467da4ac23a591c12ed93e85ba596fd547bf94786d118225814ac` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-trapping-load.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-trapping-load.clif` | `236574889dba9db9d33f73d37150dc7cabdb944aa5c49b699a1a5e80e9651162` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-would-change-trap.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-would-change-trap.clif` | `b7145d66570baf5ed1c2efffdeecb5a419739c7ae547d5c9779686547d815dc5` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-would-drop-store-before-trap.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-would-drop-store-before-trap.clif` | `f38eb41c96d0db6d43a482bd24afd7b4383cfed875d1f96d6dfa5cbcc434a21b` | kept | |
| `cranelift/filetests/filetests/alias/not-dead-would-store-before-trap.clif` | `crates/rtc-cranelift/tests/filetests/alias/not-dead-would-store-before-trap.clif` | `db2f8b9abf03c74cf0730936c60ba158a4202a6e14cd79a69e93e1187118d76c` | kept | |
| `cranelift/filetests/filetests/alias/stale-last-store-after-idempotent-store.clif` | `crates/rtc-cranelift/tests/filetests/alias/stale-last-store-after-idempotent-store.clif` | `4879836ba2e8676c1a278250c32de6a56e43b1e78fc7c7a7eae55712c0a9cc79` | kept | |
| `cranelift/filetests/filetests/alias/store-to-load-forwarding-from-dead-store.clif` | `crates/rtc-cranelift/tests/filetests/alias/store-to-load-forwarding-from-dead-store.clif` | `ed0e922a23559ca35919866d9392c8975b193ee93b5a46f485078371b85ebec4` | kept | |
| `cranelift/filetests/filetests/alias/volatile.clif` | `crates/rtc-cranelift/tests/filetests/alias/volatile.clif` | `bd0ba00dfb344a6f621976ae0c70d599e9ad67dede96b4946ec566945de82c47` | kept | |
| `cranelift/filetests/filetests/egraph/arithmetic-precise.clif` | `crates/rtc-cranelift/tests/filetests/egraph/arithmetic-precise.clif` | `6778b9e5ed4dd2105d1d356ec7cf115186325625e76a3603ff0939d2fb976bdd` | kept | |
| `cranelift/filetests/filetests/egraph/branch-to-trap.clif` | `crates/rtc-cranelift/tests/filetests/egraph/branch-to-trap.clif` | `6b4e6696fed8c2627e317dc884ae1ed0b907ed3450b548a86ba387326de75abb` | kept | |
| `cranelift/filetests/filetests/egraph/branch-trap-truthy.clif` | `crates/rtc-cranelift/tests/filetests/egraph/branch-trap-truthy.clif` | `82489c6aadff0e73aab2d53e833dcabf680d2e9ae453949a7bf457bf15522ac6` | kept | |
| `cranelift/filetests/filetests/egraph/brif-cnt-cond.clif` | `crates/rtc-cranelift/tests/filetests/egraph/brif-cnt-cond.clif` | `18af14d391ffb5a3c53511b0b6d3165e0aa6b7b9d6d06eeb992cb64c52e124ce` | kept | |
| `cranelift/filetests/filetests/egraph/cnt-bool-context.clif` | `crates/rtc-cranelift/tests/filetests/egraph/cnt-bool-context.clif` | `22eb6735721e218e59bd21f2089a6c6b47673056cad75c5abdbe5f53cbfb337a` | kept | |
| `cranelift/filetests/filetests/egraph/cprop-splat.clif` | `crates/rtc-cranelift/tests/filetests/egraph/cprop-splat.clif` | `0a0284865516ef71c5eefb33ca5d6a923b4de93b1287e4b305fb8c4b9c9c0a18` | kept | |
| `cranelift/filetests/filetests/egraph/fold-add-and-xor.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-add-and-xor.clif` | `add90af39f9215bb0a9a4dfb04aa9aedab3060597683e3adb64f5b95b258139b` | kept | |
| `cranelift/filetests/filetests/egraph/fold-add-or-and.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-add-or-and.clif` | `b3079df42e5cf526eda4b830b7dd8d2389d5deeaabb7c5e82ea5c372247cbde2` | kept | |
| `cranelift/filetests/filetests/egraph/fold-add-shifts.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-add-shifts.clif` | `f85f61ae90f825f281aee96e86d31b6323a3bb3ff5a4f8f274ff9dd24ddccea1` | kept | |
| `cranelift/filetests/filetests/egraph/fold-add-sub.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-add-sub.clif` | `c0bcd425049b9cbc4ae84b3c40d083820bb76152a903acd3f084c660e53bf275` | kept | |
| `cranelift/filetests/filetests/egraph/fold-and-shifts.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-and-shifts.clif` | `11fc07c7913c9c3e4aad353341ae8c4cadbe2742c4e0212af719746d049231bb` | kept | |
| `cranelift/filetests/filetests/egraph/fold-and-xor-not.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-and-xor-not.clif` | `145ddf27a43b4f18789c5beb535e2b4b136510ad099b015063a820cf8b757a48` | kept | |
| `cranelift/filetests/filetests/egraph/fold-bitops.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-bitops.clif` | `fb59f8f7011f4823009ff8272a1776d34277e9516edc5e90c0ba8f150c7f5f97` | kept | |
| `cranelift/filetests/filetests/egraph/fold-or-and-not.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-or-and-not.clif` | `2449737b6c0d3ff8df24c0b092e6bbe371fa016183449bd07ba5f4ee617aa3e0` | kept | |
| `cranelift/filetests/filetests/egraph/fold-or-and.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-or-and.clif` | `705b7e671d0609d1f20b145c709f0d112c47872a8dfe9a7f5ed3e243c0fc83aa` | kept | |
| `cranelift/filetests/filetests/egraph/fold-selects.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-selects.clif` | `bea424100fd9bd9e597c22b8a8ae9ce3176edecb9e8934eef5b96314a8a8c82c` | kept | |
| `cranelift/filetests/filetests/egraph/fold-sub-add.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-sub-add.clif` | `da335e3d36091436ac8e45959ed8f7fc5f55efd86915c6b0eb0c6b0b3e72bcb0` | kept | |
| `cranelift/filetests/filetests/egraph/fold-sub-shifts.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-sub-shifts.clif` | `a60a3484a350b67a56b17784d6ffe49b9a79651690b98026e24ab4a0f8df7025` | kept | |
| `cranelift/filetests/filetests/egraph/fold-xor-xor.clif` | `crates/rtc-cranelift/tests/filetests/egraph/fold-xor-xor.clif` | `2058963076fdac498c8d80a4758ae7d31c5bdbaf0293ba842d9bde213c5aece3` | kept | |
| `cranelift/filetests/filetests/egraph/i32x2-scalar-guards.clif` | `crates/rtc-cranelift/tests/filetests/egraph/i32x2-scalar-guards.clif` | `ecfa4b6f788093708b1a4bed912d9a0b4c645961bfd519817f1216e74e613b66` | kept | |
| `cranelift/filetests/filetests/egraph/icmp-new.clif` | `crates/rtc-cranelift/tests/filetests/egraph/icmp-new.clif` | `e811346e11ee68dd6b7774d2f95f3eb918774cb586cf970aec32e82a8ea527e0` | kept | |
| `cranelift/filetests/filetests/egraph/icmp-parameterized.clif` | `crates/rtc-cranelift/tests/filetests/egraph/icmp-parameterized.clif` | `dd2c435d698b5e19df69155d9824e6bbc035b406fdf7f284b6e310c779997942` | kept | |
| `cranelift/filetests/filetests/egraph/icmp.clif` | `crates/rtc-cranelift/tests/filetests/egraph/icmp.clif` | `5b2e825a457b26093064e5079b6a07ae4e43fb802aa3ed0f3d4bc5bb714d517f` | kept | |
| `cranelift/filetests/filetests/egraph/issue-13365-2.clif` | `crates/rtc-cranelift/tests/filetests/egraph/issue-13365-2.clif` | `87a6934759d65df13d97a1246d49df411b80e00c9be92e916862faa1302c6200` | kept | |
| `cranelift/filetests/filetests/egraph/issue-13365.clif` | `crates/rtc-cranelift/tests/filetests/egraph/issue-13365.clif` | `1022ee89d264f89afcb6babd9e62057da681aedad666029180b96395295fa904` | kept | |
| `cranelift/filetests/filetests/egraph/issue-14566.clif` | `crates/rtc-cranelift/tests/filetests/egraph/issue-14566.clif` | `d937467cad79c507f2e015ad5e963cb8b57c0420c0de58fa78536152c066a94a` | kept | |
| `cranelift/filetests/filetests/egraph/licm-cold-block.clif` | `crates/rtc-cranelift/tests/filetests/egraph/licm-cold-block.clif` | `5da87c347f449a07900823705623800e988cdc9f9b13ddf882afdcd80c4396e7` | kept | |
| `cranelift/filetests/filetests/egraph/licm-disabled.clif` | `crates/rtc-cranelift/tests/filetests/egraph/licm-disabled.clif` | `c88f369303babe84584fa1ba24bddcdbd5e7b3bbefeb3a70bf94eb95fb4e1258` | kept | |
| `cranelift/filetests/filetests/egraph/licm-separate-loops.clif` | `crates/rtc-cranelift/tests/filetests/egraph/licm-separate-loops.clif` | `be36694cae135ba679d1f823b2769c19897e77ea7623cafde8d66ad7be905bce` | kept | |
| `cranelift/filetests/filetests/egraph/licm-trap-block.clif` | `crates/rtc-cranelift/tests/filetests/egraph/licm-trap-block.clif` | `080932387df8dc80c37de21f2861ae79f6c39fe84ecca974ee95b9987c99ac7a` | kept | |
| `cranelift/filetests/filetests/egraph/multivalue.clif` | `crates/rtc-cranelift/tests/filetests/egraph/multivalue.clif` | `aefc0f9372a996e98ce63e32568cbb7e652b79905788f7ba77120081187aa7fd` | kept | |
| `cranelift/filetests/filetests/egraph/not_a_load.clif` | `crates/rtc-cranelift/tests/filetests/egraph/not_a_load.clif` | `b61693394e86b3a8a1168ab8e7a717cae25b47fe7323fee88e7102174cf279e8` | kept | |
| `cranelift/filetests/filetests/egraph/remat-clone.clif` | `crates/rtc-cranelift/tests/filetests/egraph/remat-clone.clif` | `99089711c2dd7ba8bb16151d2af6b181821c3ee988283dd1bffd68cf010310a8` | kept | |
| `cranelift/filetests/filetests/egraph/scalar-to-vector-vconst.clif` | `crates/rtc-cranelift/tests/filetests/egraph/scalar-to-vector-vconst.clif` | `f296c1f363df5c3cd8308c29780e127a59642f3437da0c15168b524837f1539c` | kept | |
| `cranelift/filetests/filetests/egraph/sdiv.clif` | `crates/rtc-cranelift/tests/filetests/egraph/sdiv.clif` | `f2a2b8735cf437cdd2f2bb96236f1e941d83c64df7bf14ed569cba8e857eba69` | kept | |
| `cranelift/filetests/filetests/egraph/select-to-abs.clif` | `crates/rtc-cranelift/tests/filetests/egraph/select-to-abs.clif` | `fed751906d73d2a9a286696826237e70b5a2ad0a8ff0afa94829daec9380a40c` | kept | |
| `cranelift/filetests/filetests/egraph/selects.clif` | `crates/rtc-cranelift/tests/filetests/egraph/selects.clif` | `85bce089db845735653d8f8e23833271d4fcb9ff7a9b87088a0c2380164f2684` | kept | |
| `cranelift/filetests/filetests/egraph/shifts2.clif` | `crates/rtc-cranelift/tests/filetests/egraph/shifts2.clif` | `1ee58d6049460bc2d41cd9a27538d8044107ca7f81eff9e428e43440a164fa49` | kept | |
| `cranelift/filetests/filetests/egraph/skeleton.clif` | `crates/rtc-cranelift/tests/filetests/egraph/skeleton.clif` | `e55cc6c723ca01d88dd8d21823a06b8095ba36e0672b4e9e76b2fa17f37dec73` | kept | |
| `cranelift/filetests/filetests/egraph/srem.clif` | `crates/rtc-cranelift/tests/filetests/egraph/srem.clif` | `20b495e1102019b77ed36259d02282726ab59e69a3231897014a853a852ab9e0` | kept | |
| `cranelift/filetests/filetests/egraph/udiv.clif` | `crates/rtc-cranelift/tests/filetests/egraph/udiv.clif` | `feac923f8910846aef05c6900413b6e122e2a1506bcfb50b22cf09161e047da5` | kept | |
| `cranelift/filetests/filetests/egraph/unconditional-trap.clif` | `crates/rtc-cranelift/tests/filetests/egraph/unconditional-trap.clif` | `48b931f1459e532ab0d9dfae24fb6df6e5973893a92a9390809e6ed73162096e` | kept | |
| `cranelift/filetests/filetests/egraph/unordered.clif` | `crates/rtc-cranelift/tests/filetests/egraph/unordered.clif` | `1453400400df9c06af4ecd9df3d7e648547fbfb4f963f8082411b3051170584e` | kept | |
| `cranelift/filetests/filetests/egraph/urem.clif` | `crates/rtc-cranelift/tests/filetests/egraph/urem.clif` | `3f4815b3d88900890c709204a7972c9416447e906bb3f445719d749e30efbdda` | kept | |
| `cranelift/filetests/filetests/egraph/volatile.clif` | `crates/rtc-cranelift/tests/filetests/egraph/volatile.clif` | `babf946cc7f020e7d0bb6a9ec304df83366ccca2f921329057b97ab9d224ca55` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/adc-complement.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/adc-complement.clif` | `372de3b17124cf209e07000f3020f7df5cdb18d2f3dc726d19a0d501927943ee` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/add-carry-in-arith.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/add-carry-in-arith.clif` | `ab7500a5a71c330e3e0a56d7c1dec9fff011ec70bd1786835bcce0f072bafd07` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/amode-shared-base.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/amode-shared-base.clif` | `07dc5ee7e786c9192560a1a69e72f362aee61580c84f8497ff86758512f95bcc` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/amodes.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/amodes.clif` | `f465bdd0b7f5a557c5af16754200202592f4e43f5e79999d4652df1192ade161` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/apple-aarch64-sext-stack-arg.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/apple-aarch64-sext-stack-arg.clif` | `9dd98e5fc422bcc178ecb1f025d2fbd46fec573ebcb1a4bcecef9df66d7ee703` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/arithmetic.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/arithmetic.clif` | `ad893880133c9104471eb3127b7f2e8436773c06c5e2ff68086a3a79f71b6f54` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic-cas-128-lse.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic-cas-128-lse.clif` | `1fd1fca7a2a4db5c982c0e3ea148c43679a35203e3cf6e0269a3e897eab58bcc` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic-cas-128.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic-cas-128.clif` | `5ec2bb83ca12a86006d4c1d6654095a0ed630360ac682757213321785fda10fa` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic-cas.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic-cas.clif` | `57bef42a3875c5f4e18fea961ee97feda0dd8283300b9adc3d29d56c2b56f3cd` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic-rmw-lse.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic-rmw-lse.clif` | `cc441595398b1db21f634e5049a58a68137d4f7204dd2815dd9d91157a070412` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic-rmw.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic-rmw.clif` | `f39565ee71d715bf62b558f9f15b0b22f38d728b5c016b91e0644f45c70ac122` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic_load.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic_load.clif` | `84820a59945425b6f7fc7638cf876aefbd64d2e21563302e81bb5b5cfaf39027` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/atomic_store.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/atomic_store.clif` | `e6fdf648425b95c99b5a63bd424fcff7036636944c42c813545e54a9e8114219` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/basic1.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/basic1.clif` | `78b610ff6460ffadebf7dc6c38e573f8e9734bcb90e7cd9819c10ae6214ef885` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/big-endian.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/big-endian.clif` | `d5a7b6bac5213b6af200e8ada67924a0a5b1ee9d86606f17982440eea1406b80` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bitcast-fp16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bitcast-fp16.clif` | `07d82f4f1c270174e69973dded864eec5ebc092789f694e60d5e1425c6dba1de` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bitcast.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bitcast.clif` | `5b3b5ba5c9ad89ea9af72646879e3da15ab569b60abe8d870e052e1100cc60e4` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bitops.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bitops.clif` | `e9c34dc2aaf23fcace4fb82421f99eadf91bb417a17393ac8373d9f2002b8713` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bitopts-optimized.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bitopts-optimized.clif` | `a76a4b5b0095f742f766c6f5a62b5bed10d0d83416b8a21933865575a8abcc48` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bitselect-i128.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bitselect-i128.clif` | `fc30a7dbb9f7f140d104dc9fe0173ca9a62c6db93ec2d6daaa58aecce1c4a809` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bmask.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bmask.clif` | `1153ddd18de2ef0afe6fce6b1bc9c83a0ffc585d77de807aa627d4a28f058fbf` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bswap.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bswap.clif` | `8b73720027d53776c55069f59ef51f95edd92381503a6b82f5b9df9e6be61b95` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bti-exceptions.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bti-exceptions.clif` | `61ec8cb663fac7507660c6b4355983a03ec947edb5486a68b8c6a7a0d45e327e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bti-pauth.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bti-pauth.clif` | `53f7cc5201ed7dc1774151b847cf08db98a7d63705d8a427ea5b69f8d86ae07f` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bti-return-call-indirect.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bti-return-call-indirect.clif` | `30d81553101a02ddaf30292f3ecf60745855c863e9fc7e87233b204bb8764e2b` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bti.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bti.clif` | `ffff7d04cb34761ba66d649d95b81442d30a9a9b2aa4f9c4b6b47f1fcbb03bbf` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/bti_with_csdb.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/bti_with_csdb.clif` | `706cc0425f12089348aa792cca45abb85b747950d28466c1f508261028f278e7` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/call-indirect.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/call-indirect.clif` | `29f22db8873e6fee38dc49c5709cc18f0a9bd897220eccc823337e5b6390f0fd` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/call-pauth-bkey.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/call-pauth-bkey.clif` | `e892d2cbc787800df16918861cae4703ea2cf5e0556c8cd10a4eb267d83d3665` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/call-pauth.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/call-pauth.clif` | `d61888e52b0a769aed060aad7cd31980b4910507cf127f796e5a24ff836fd510` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/call.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/call.clif` | `81d7a99fb47ff819d7f7f3e2886269ddf5a7db48ee56df64735bd5b03d43066b` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/cold-blocks.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/cold-blocks.clif` | `89f1d3a2a2ea13f137b908752f0a4d69d0913596aee9ee2610f532d405363ae6` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/compact-unwind.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/compact-unwind.clif` | `c2f580829409034a7a5a9f26abcef5443ee86e7331253321d6a3402f0fea2bf4` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/compare_zero.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/compare_zero.clif` | `732178cf1484f3e14f963a9434c334c0129cb8d613ff452ae67f1dcb4d22efd1` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/condbr.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/condbr.clif` | `ad8fd1c3e671aceabb9c27ec61b5bb370231c352025ec695263c03c1d2503b94` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/condops-with-csdb.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/condops-with-csdb.clif` | `97463c9919bb94c0801eeeeb5816c08de58776d1d8ccf580af2126937ea9f408` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/condops.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/condops.clif` | `dcedb25e60ce3ee558eb71deb5f14823a15b78a4adff28e6889f2375bd207c6a` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/constants-fp16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/constants-fp16.clif` | `80b72f006d605cf8259b00411b23c46ace5a7737fc5faea1018df8e131bc9ee7` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/constants.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/constants.clif` | `075ce82ea953b5321389d97ee20de55617238ff3bbc20f77cdb0a38c86c8a428` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/dead-notrap-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/dead-notrap-load.clif` | `7a590f857d9b1a7824fe230c137f2271689801f009a185676236a0f73720bb64` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/dynamic-simd-narrow.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/dynamic-simd-narrow.clif` | `b181c093348454822862d2d0f77a7efdaa65e6c2d3593529485e2b42ecd2dfbd` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/dynamic-simd-neon.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/dynamic-simd-neon.clif` | `dccb88d699bb3f17601a54eae3ec31ad1c8b07dcd1f5b9d58b6138c0be5a4b35` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/dynamic-simd-widen.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/dynamic-simd-widen.clif` | `3956b423bfe52122a5241f2fe83c6234c4a09a42e75713ab70b2a43c62f7ff47` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/dynamic-slot.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/dynamic-slot.clif` | `8be660615ceeec64005ce9c83102554a91ef90d0e98277e0f2c2fc1973a98fb3` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/exception-handler-address.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/exception-handler-address.clif` | `39260ec4758d836f82fedec612fcd3ab5772ee98e6a631c6d0bc67314bb4f7eb` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/exceptions.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/exceptions.clif` | `c654823c900da7c99e8ab1885a051e0797e1927eaa4c513506c20125215f78c3` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/extend-op.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/extend-op.clif` | `5e89fa1b3dac91494cfdb33b6587047514634fcf85c604ea2c64818679d73cc5` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/extr.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/extr.clif` | `743d286e7a998123d0a797407588498e68fe117f1bd9de7a2e0452d78ed7512d` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/f16-arith.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/f16-arith.clif` | `b8ef90a10ecefe529c6083edbcd1f9b818614d396f02cc0ccc8226177fb43e88` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fcmp-f16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fcmp-f16.clif` | `2015f0dc0a6dd9497b925fc0e91f8ad77dd7c983b30b45ebafb013ba50b520ac` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fcopysign-f16-fp16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fcopysign-f16-fp16.clif` | `3cf4c9a682caa176dbb184e3cdabfa1b8a588295c2fab5a67a8edd27f2f94395` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fcopysign-f16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fcopysign-f16.clif` | `246119180a8455defcc4f3ca9a8928711963d51403585fce17e2596a9eb5ef55` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fcvt-small.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fcvt-small.clif` | `dd7c743cb6f82b9cfbbcf1db12091d11d92c0ae3fd75ec34f27fba681006391a` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fcvt.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fcvt.clif` | `34f23b923c6dc9544f1fa1cf36a015a34d6e32909d28d2c9a2a436a0cc994d64` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/floating-point-bitwise.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/floating-point-bitwise.clif` | `d3bb39fdf9458f523be18540ee62b87d5dfb8af02792c95331c0373d6f949306` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/floating-point.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/floating-point.clif` | `af1c0ea495a39a3b0cfba74d0951dc05511607afbf83ea2c5e51f3269660af13` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fma-f16-fp16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fma-f16-fp16.clif` | `2d11fc2d647fb6aa520d60c1c7fa753c6b99426dd05f118c07312c7f0bad244f` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fma-f16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fma-f16.clif` | `281ed214994086ed942bbe01a3c44086b8c00945f6be07df22eba9e952f40829` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fma-opt.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fma-opt.clif` | `c0f44f280b7c56446cfdc05b0f89530d9f55ec30ae6c3b631af250d709cd14fe` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fma.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fma.clif` | `77f8b21ddb6f9d894376327ddfa8f5c42ecac64b780b089b0754a6315bc438af` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fp_sp_pc-pauth.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fp_sp_pc-pauth.clif` | `15343847a02d6ae77abe8cd61d7880e94845e5e0dd9d8fcc3b32c8efb48bcb3c` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fp_sp_pc.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fp_sp_pc.clif` | `1016a310cdb3b840208e1ae460c9135860cbdee65aa8a568ea0c78a257bd5b94` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fpromote-fdemote-unsupported.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fpromote-fdemote-unsupported.clif` | `2fe0295a8ea987d6bcb3eaf9b448d975ea42b8edc9e4242acf5680eba7144a88` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/fuzzbug-60035.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/fuzzbug-60035.clif` | `393bdb287e9193bb67d081c26e8db10a84400d48fe43b68a5fd564828733ef8b` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/i128.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/i128.clif` | `7dddf6e9e82a101c41fe8c95f665c12a83b5109ea49bc759bd4048289d580e14` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/iabs.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/iabs.clif` | `7fe4820826950b29f5733837794d9398d8fb8ba96f8259d86da4f8ad82925a6e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/icmp-const.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/icmp-const.clif` | `889820e7b0a51cbf429b8da2226c02a5aad69e2586af9c781d34a33f089a9814` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/iconst-icmp-small.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/iconst-icmp-small.clif` | `71dfddac634e040b466c71a73c9718423883213a70c6ee97fae6a7e2b6c4ae65` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/iconst-imm12_from_negated.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/iconst-imm12_from_negated.clif` | `1c0bf40acc654a3f1cf13ad9a5ee07725773572ec5fff14ba3076370b8339875` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/inline-probestack.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/inline-probestack.clif` | `8bf13992a0a452918f826b8f3c13c413f77f07e9291d689c6511628dcf86716e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/interrupt-poll-stack-map.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/interrupt-poll-stack-map.clif` | `3a5f2c3964579847f5a8e819ccd78cda2303616fb218ff50671ae8738b952aa6` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/interrupt-poll.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/interrupt-poll.clif` | `805ca4945fb0b74bb7d13c9e1a0df157834814754b0c20add2b55502864f05f1` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/issue-5985.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/issue-5985.clif` | `fe5ad69439a8e281f1afbd06076319c94c84706d276029672a35ffab2377ad15` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/issue-8659.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/issue-8659.clif` | `00ae2ae106ef55e76f916efd3d0573c1d18fb291f0eb0ba03897d0e1bddd3e3c` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/issue-shift-masked-imm-type.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/issue-shift-masked-imm-type.clif` | `c7f2048005f75ffc06bd543388e54286d02109daadecf6a33434d74207067e80` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/issue14693.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/issue14693.clif` | `efc0eb227e0c35e9a128a6d6debed3507c8c71d011491d959660739c0b34b3c2` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/jumptable-no-spectre.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/jumptable-no-spectre.clif` | `da1a0e58edf1916d4f5772cdf6ed88cb301d8f002825a1ee4737b12ae155925d` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/jumptable.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/jumptable.clif` | `a248e2dfd378373e6497cd56529832e4d7ab2504d9444b2c6f801149e38d116e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/jumptable_with_csdb.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/jumptable_with_csdb.clif` | `0046a3a36d5075b799db4bf3981be75b0e547743d497559e7f843b47098ae28e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/leaf.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/leaf.clif` | `c32eb9b070ca022cb1d2f2840334423f8c4c0d3fce8da434b167dbb50a302e49` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/leaf_function_detection.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/leaf_function_detection.clif` | `161d9718dc6d96be1498991c1e8efac06fcb067d300819fc499d0fd141395599` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/leaf_with_preserve_frame_pointers.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/leaf_with_preserve_frame_pointers.clif` | `cd9ea21cc0111807d9fd663f7c36b9254ee80c52cad43ff357b3b71339c96eaa` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/load-extends.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/load-extends.clif` | `5b90e79d8f8039d537dc2d08c9434c67d9c589e6a5f98a7f5744dbbb5001081a` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/load-f16-f128.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/load-f16-f128.clif` | `7a4bf6ef904f3e3ab0300e0674c4aa6c739c79f83d0281ec8617c67ff95c546c` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/load-small-vector.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/load-small-vector.clif` | `614f9089413e938102ae923b04711e77a67adf257b38258e1ead13567259d4ac` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/minmax.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/minmax.clif` | `fc43a30051d1e0197d309563c20248d43b51532dfd65268ce431d8338f3009ab` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/mul_overflow_flag_consumers.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/mul_overflow_flag_consumers.clif` | `a4d25a92880ca2aed832b1c2927386310c1e04e64e8ac8f58b130cfeab2b1be5` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/multivalue-ret.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/multivalue-ret.clif` | `a743023d05506a3e7fa7da25dab954de6a2c1f556210e65e1299165a29797a04` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/nan-canonicalization.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/nan-canonicalization.clif` | `79131d20d51e9e73ee9e56266d45efac9a56360aa10602356a72e82da006e519` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/narrow-arithmetic.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/narrow-arithmetic.clif` | `987b11df64d1f4c9513e9405b81a1b5bfba13f3e5ba4865cd0f3d796b3c34914` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/no_spill_floats_on_try_call.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/no_spill_floats_on_try_call.clif` | `017bdffcbf52254c1cbec9417ac0a3b60d338d2b9d206621a81ee3d70780b6d0` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/patchable-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/patchable-call.clif` | `7dd02d25e49497357f20b7d0f9c8c66e878def6f9ada91a595574fe2ca3e7dff` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/pinned-reg.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/pinned-reg.clif` | `96dca82c6c6390abb183ce3eb0edbe64f696a2329cc9cbbb9cc245c008cf5ffe` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/preserve-all.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/preserve-all.clif` | `cafa2aa8177860b0386230dd4c2522a4266a7ef7383054f6cd095884f2be8613` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/prologue.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/prologue.clif` | `ed7f2a63e527ec1be8817697a11254c2716df937b42db7bc15363733321ac62a` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/reduce.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/reduce.clif` | `7bc2f52b980d34e7ce9076cd8aeba550a8d4749a774bde11e9ecb0f7d4a96e42` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/return-call-indirect.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/return-call-indirect.clif` | `48e9bfdee98bd41965a68627b9a2efa05948d10820b596e05666096a3bf1b415` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/return-call-matching-signature-pauth.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/return-call-matching-signature-pauth.clif` | `d4600e0a003d5f48c6d7a59433e526ed7b102747343c32f32704584eb3255c6f` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/return-call-matching-signature.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/return-call-matching-signature.clif` | `4c434654869e47468ffeeb57c55abe70fa6e529df28fd6fc6a86816f6a7d3dab` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/return-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/return-call.clif` | `18b8d2306f072b55986c72eb4bd4cb4fb9de0b71fa544b4ff44db4ed20dead75` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/select-fp16.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/select-fp16.clif` | `c535c235d349edb48f562fb2936d56abcb677b0319e6c0a2759c140097e04ece` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/select.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/select.clif` | `9c318a4e52911c2e99baecf1371d8b729ee5543b9b03ca1f51ce1f9675c8672c` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/separate-constant-pool-spills.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/separate-constant-pool-spills.clif` | `bf1572f027a67c7c3d4948cc2f8c7f6dc306615cd14895bb0cc39165905fa2f5` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/separate-constant-pool.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/separate-constant-pool.clif` | `fff3bdaca5d53ec76bb53d3e3f5128835ca4758072dee1db7714ecf190933c5d` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/shift-op.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/shift-op.clif` | `4b0e8f20fc8d6172a846c2623bfc36d047f26ce96d683e3137c47eb4a0633ba8` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/shift-rotate.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/shift-rotate.clif` | `9776d1d76826ad040bc56d9a3b4082195836bb55d22878883433db5df2a6da07` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/shuffle.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/shuffle.clif` | `4ac702c99ecfbca8f04cd2683d1dd153532097dcdd11ee84dbd809a42fadb5d5` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-addv-reduce.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-addv-reduce.clif` | `4e123f767743d316fbd45733dfbd2092ce05f8d3aa1ee2b8d4b1e2c463e1eb6e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-arithmetic.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-arithmetic.clif` | `c911c29d74903eb426567021da0191595ea8bebc8ae77600349c6022bd910d2f` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-bitwise-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-bitwise-compile.clif` | `d33bddb76d33b32505c2405f1a4d7401a79e3b21ef1589471f109fda1a473061` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-comparison-legalize.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-comparison-legalize.clif` | `4481702e94671387bba3b569e008de26dbafdb639348917e6c1a5b02a48c7f84` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-extmul.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-extmul.clif` | `a06b2b63c50c27291720d675edad436b660ea6a32f9942341a4d69b86610dcfa` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-fcmp-unordered.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-fcmp-unordered.clif` | `da1693db7505a677aaeee715a36fe276035f8b629a0b67b3a1baf95e0c28ce62` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-lane-access-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-lane-access-compile.clif` | `ce4380e83ec79711f1c488412d20a1a20d7b630125f7e9a509dfb4e4d6387d75` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-logical-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-logical-compile.clif` | `265fe5ec36ed828a088eb2ade9e7e6b442246af09e35826a4c62ff137635d879` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-min-max.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-min-max.clif` | `45c8fca5b7d8acb582de9e9c0ba221e0e290fb7b474e8c1f9c5f40f30740ac56` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-narrow.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-narrow.clif` | `c4a1bb7d1fbf1e03472600780b023d69658af50fdf51793923100f83b756ec37` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-pairwise-add.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-pairwise-add.clif` | `ff7b2b885610206dbc62f00a808c62fc2a6a3e671934cb766236e8bbbc895096` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-sdot.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-sdot.clif` | `45e28fced51d372e7c5de0ae4594dde9adbcb9b3229a0ad4b875a2b961f897ce` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-splat.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-splat.clif` | `84681e5fe5c1689730b1bcf2ebf091f6ad717a76f1718205b525df9a52e452eb` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd-valltrue.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd-valltrue.clif` | `f64194c00f2c5bb0aec5533e3837299da152fa33f52cf1a57650f13450bf79d3` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd.clif` | `47269d9fa4b9392eb6f4780ff12232002ec90e1633d71943958e94f8e798a09c` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/simd_load_zero.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/simd_load_zero.clif` | `8ab6609c53cbf5f35fe43b3e2a42baedd838d0a272e4a7593670d692b0eb3ae2` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stack-limit-handler-bti.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stack-limit-handler-bti.clif` | `0ed5f296281e8a729513c451a5f30b55a36d6e20c91c6e3d1fb678244adc80f7` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stack-limit-handler.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stack-limit-handler.clif` | `5e39fd180adac74efa424dc50787c33a5e853759ad26355531fdda53f451f1ca` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stack-limit.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stack-limit.clif` | `32673b70dfab7d3c616f7ec197722eb648d65c85b41426c78315be552f105eee` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stack-return-abi.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stack-return-abi.clif` | `470ae666bb70384ad7ce846cdef943c6176216d95680eaa1d8254a3f1284f211` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stack.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stack.clif` | `88bb0048dbe66c2f361813a13f32b743e424a532af9ad3a4f12cab9e6fa504c8` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stackslot-addr-offsets.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stackslot-addr-offsets.clif` | `168a5f0fcfbfdd4dc0cd2220b0c553b72e5d25dfb9f5116349b56a577a8e4753` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stackslot-impl-limits.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stackslot-impl-limits.clif` | `6252b4d52ca684ef7465ede2dda7d5995579985114cd9fae7a3790495b72bf75` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stackslot-large-load-offset.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stackslot-large-load-offset.clif` | `72d9b550857f069c03a2ceb54688374a63f0a40047467936070db79d00db07de` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/stackslot.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/stackslot.clif` | `a7d4865be8fe5767538569bbf3f3e7381b616b6adb42feb764c3864cda6e1cc8` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/store-f16-f128.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/store-f16-f128.clif` | `b844c4aefd9123757fe079de9b3af0ffca1bf80631832368c91862188f2fdf19` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/store-small-vector.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/store-small-vector.clif` | `44f6cc851ffd75222bad4875ee927576b3ed47f34b601c1061e5846492fa54f3` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/symbol-value-pic.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/symbol-value-pic.clif` | `e16e4089a78b95cb1a8b6895af5f455c3aca9fc6a185061079a1ccf5353b9c51` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/symbol-value.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/symbol-value.clif` | `f25917f9b102a5751a42d8e8cd44644db6a0060fa109823ed0787a38e16edb88` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tail-call-conv.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tail-call-conv.clif` | `8a72682fb7108a86a392e69b2046edb2997b6524e33d25331f433bfba564284e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tail-call-frame-optimization-unwind.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tail-call-frame-optimization-unwind.clif` | `fca37adbf5f226af484158375fdb8e6918c5c1bcf9c1f52bdfc1aa4456553439` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tail-call-frame-optimization.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tail-call-frame-optimization.clif` | `36d0afd5298c5d14086f0a6cbe40e04ac743fca54dcf940a117d9d7a56da4162` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tail-call-grow-frame.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tail-call-grow-frame.clif` | `3f4b941c80c845d5388ea7f099d140e752622f0d51b02cc64e95895bf5cc45e0` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tls-elf-gd.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tls-elf-gd.clif` | `a5be29a385541b70b1ce54f5ee657ce8d5a37193f51c682438ac399182b081be` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/tls-macho.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/tls-macho.clif` | `6367b260ea6e22219ed36a738a75be7746c29894a581009f324b60994c17f872` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/trap_sdiv.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/trap_sdiv.clif` | `d5c43ff0ea40ad0e1d72a65e136589e45d3b8f6a7a69a5b68af6e30615311f22` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/traps.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/traps.clif` | `218cb7ff46661de4ff0258e103a03bbf580548329f4e50e0e583ca17a842c71d` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/uadd_overflow_brif.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/uadd_overflow_brif.clif` | `2f56e5d14ed4920e438fb39d4cfce833d5e8c900ea86a1df7f78c1027eb9ba76` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/uadd_overflow_flag_consumers.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/uadd_overflow_flag_consumers.clif` | `00c61874d1a32e3904fde3de1992fd7d0b77863713a5402a8efe74e5677d132e` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/uadd_overflow_trap.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/uadd_overflow_trap.clif` | `02ccdd6fb9f230862264fd8c7687077c105a7d8a77cc9d88857f567e89707997` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/uextend-sextend.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/uextend-sextend.clif` | `70e6d0c84275e0725595eedee6720a64aa33a3488f627374a28dacd1be036419` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/usdot.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/usdot.clif` | `9834d18f75d7d74162120a96550ff6e59746baf96d02fbfcd14bc245cdb638cc` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/user_stack_maps.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/user_stack_maps.clif` | `03e79a88d3bb2af35b6424be1df156ac32b44b4c6c22f637bafb9f17f3bf9618` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/vhigh-bits-float.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/vhigh-bits-float.clif` | `d2f94be4ff4739f64bd42df750d133f6ca7b35cb731b112404ba293d96965460` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/vhigh_bits.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/vhigh_bits.clif` | `c27f8c7c52e9db6e2c38dc362666196b48dac06b5e1358aeec5e7296a4091908` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/winch-callee-pop.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/winch-callee-pop.clif` | `a70ba09b8da9e2758250d9d1ad187fca296ba5d5c93c05a3f8fa5fb5a534e18b` | kept | |
| `cranelift/filetests/filetests/isa/aarch64/winch.clif` | `crates/rtc-cranelift/tests/filetests/isa/aarch64/winch.clif` | `a1c1f5b7f433b7d5ee8283c288b303ee5b3a674f07baa4df4ac941218c7fc63e` | kept | |
| `cranelift/filetests/filetests/isa/x64/add-carry-in-arith.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/add-carry-in-arith.clif` | `47b48160a12377171cb61b8810ac97ef2d90b0ae9980e5c99ea19c7e08aa0352` | kept | |
| `cranelift/filetests/filetests/isa/x64/amode-opt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/amode-opt.clif` | `28807417643b763cf41cc83140707bc09bcc06de6839e28391635f6ebb645810` | kept | |
| `cranelift/filetests/filetests/isa/x64/apx-add.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/apx-add.clif` | `b0c81785d71c36a7c0b4564c2781ef3a82e53b06fd55420d5c9fac1b5d412c25` | kept | |
| `cranelift/filetests/filetests/isa/x64/apx-arith.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/apx-arith.clif` | `7e0fa3472f7d5ab9ce2eea401fbd2d54c4c0dc7607d8223babeb6122eb5a50ba` | kept | |
| `cranelift/filetests/filetests/isa/x64/apx-sub.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/apx-sub.clif` | `abb38218c6a458fab4de8a2104989cc6edd8886e8e0d790154011bba16a60c4f` | kept | |
| `cranelift/filetests/filetests/isa/x64/atomic-128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/atomic-128.clif` | `4db6b368786bdc860291bcbadf33f405081ba63ac2f65f02f189cdd228d80765` | kept | |
| `cranelift/filetests/filetests/isa/x64/atomic-rmw.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/atomic-rmw.clif` | `9542a6f8aafbd2a41cf15d6f031461f776a48be4ee8bf02339d3fed672654ef5` | kept | |
| `cranelift/filetests/filetests/isa/x64/band_not_bmi1.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/band_not_bmi1.clif` | `8aae40f779ececc954cb5c2c66441a13a24aa2ae64b5c7fb06c2439f3ae9732d` | kept | |
| `cranelift/filetests/filetests/isa/x64/basic.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/basic.clif` | `b1cdf084bed25893132aa194f0ebe48fcac33dd696db6d642325428fb301a030` | kept | |
| `cranelift/filetests/filetests/isa/x64/big-endian.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/big-endian.clif` | `7b78f5dbb00c10819a50531e037d4d248ed106b208278bf999db86a43ea78444` | kept | |
| `cranelift/filetests/filetests/isa/x64/bitcast.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/bitcast.clif` | `693acf3a48a551032fba9e825cefa163d02770e46ef8f6dc4c269f7d4e03650d` | kept | |
| `cranelift/filetests/filetests/isa/x64/bmask.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/bmask.clif` | `53a5f19cbdb17bbdae2d3795b42e70b5597c9ccb336714c771f57a9becb48a45` | kept | |
| `cranelift/filetests/filetests/isa/x64/bmi1.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/bmi1.clif` | `a2565bde4ba3f6a3f16ce874179fc816dd668ce3e36b9000d0af0240c8e020f6` | kept | |
| `cranelift/filetests/filetests/isa/x64/bmi2.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/bmi2.clif` | `a62095add65c7f8d84b2647a5d570be8f582f6a9a1b74d5500ada8591b7b787e` | kept | |
| `cranelift/filetests/filetests/isa/x64/branches.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/branches.clif` | `c53ce9d3eea9f0bc2352a600560380f1ac266ecd6a69f7c51e1bfa5e3b1bc9a2` | kept | |
| `cranelift/filetests/filetests/isa/x64/bswap.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/bswap.clif` | `23f52ac62234c2a16b4c9a65ca90c1ca5bb7b3cef691dc785993aa55457d8d7c` | kept | |
| `cranelift/filetests/filetests/isa/x64/call-conv.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/call-conv.clif` | `b889dffa625dc135cfc893cbb87e53313d232d97c152a0d721f586818ae80de8` | kept | |
| `cranelift/filetests/filetests/isa/x64/call-with-retval-insts.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/call-with-retval-insts.clif` | `ada173b0f51f51418d5e334fed0174a4cd7e6a8f6d709149c19273749867dbb6` | kept | |
| `cranelift/filetests/filetests/isa/x64/callee-pop-too-large.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/callee-pop-too-large.clif` | `815022a221c6abc09633e8c57cda4f666562ef95546d56062ca18b7133251a9e` | kept | |
| `cranelift/filetests/filetests/isa/x64/ceil-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ceil-avx.clif` | `d85919abb48a24d7f6daa42f2e13f03d6dcfcf5aa2fecf6a4e40ea9391777bc5` | kept | |
| `cranelift/filetests/filetests/isa/x64/ceil-libcall.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ceil-libcall.clif` | `753f5aa224190dafb285590ff0d9122aeafc708a0dfdb77767db05395ed91962` | kept | |
| `cranelift/filetests/filetests/isa/x64/ceil.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ceil.clif` | `f860a7c310cc35ac427d385b6f6aba0afeda0453a44529bed7c75b501f608b53` | kept | |
| `cranelift/filetests/filetests/isa/x64/clz-lzcnt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/clz-lzcnt.clif` | `acfa159ffffa4ebb1b23119aba442132e54348c63b3575e685723ab20b7fd01c` | kept | |
| `cranelift/filetests/filetests/isa/x64/clz.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/clz.clif` | `cdcbac07af91dd9fbfb9a9e4bc8b9b879c8354eff30acf376869c2255fd45134` | kept | |
| `cranelift/filetests/filetests/isa/x64/cmp-mem-bug.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/cmp-mem-bug.clif` | `4b11530ba673d7d0682413824ac2a75748079bb6d36ae368941576e15141b3f0` | kept | |
| `cranelift/filetests/filetests/isa/x64/cold-blocks.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/cold-blocks.clif` | `d468937afb807a551c5b1187328b88456ced0244d9032d6ee45932ef911c933f` | kept | |
| `cranelift/filetests/filetests/isa/x64/conditional-values.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/conditional-values.clif` | `315a9b68decc9af665f6250103c6990739f8eb81bfa10ad1db5e1f31e7973bd6` | kept | |
| `cranelift/filetests/filetests/isa/x64/crit-edge.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/crit-edge.clif` | `3deb062784960b38a1aa9d80ff6c38015ff0271accef5a025663627354fd598b` | kept | |
| `cranelift/filetests/filetests/isa/x64/ctz-bmi1.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ctz-bmi1.clif` | `0f6fb5260af1c56adacd9d43d7104fba8f0151c867010615e32d049471a70837` | kept | |
| `cranelift/filetests/filetests/isa/x64/ctz.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ctz.clif` | `a51ce316ec3a4e11ae78c6fe1aa15d3f86c76d24dcadd5ba82cc88ef6f7e4c64` | kept | |
| `cranelift/filetests/filetests/isa/x64/dead-notrap-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/dead-notrap-load.clif` | `c3cf369697a33c976c809802e2519d740104ec8aac88d5dc83bad552b3b8b3f0` | kept | |
| `cranelift/filetests/filetests/isa/x64/debug-try-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/debug-try-call.clif` | `2b11bc717be6df258e1684daa46ab40f6652417d4bf87598192a4683a1e01785` | kept | |
| `cranelift/filetests/filetests/isa/x64/debug.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/debug.clif` | `1eb766c0c0a3203c9866640ec56b3f042afe766f41548caa0c0d084908b1f0f2` | kept | |
| `cranelift/filetests/filetests/isa/x64/disas-undecodable-bytes.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/disas-undecodable-bytes.clif` | `e7bc1fb6f1af75aec29afb6b0cce0b0699f66481a44a6e1879404a5c5eba48d1` | kept | |
| `cranelift/filetests/filetests/isa/x64/div-checks.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/div-checks.clif` | `5e5bd4646cbc6639fa0cb7ca39be3782d9ff20b6e68642149a25d134f4f50570` | kept | |
| `cranelift/filetests/filetests/isa/x64/exceptions.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/exceptions.clif` | `3dce1fcf4969440aa9f6f867fb92cd3a5de443e31cc7c78bd506c36e7a2e7924` | kept | |
| `cranelift/filetests/filetests/isa/x64/extractlane-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/extractlane-avx.clif` | `62949a75c45aa8b257798e98096cadbdd87d7cfa0514c71aae3a6b5a2bdfdad3` | kept | |
| `cranelift/filetests/filetests/isa/x64/extractlane.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/extractlane.clif` | `c824c6daecf6caecdefddd2c591777e578491d419f52dc495b3ce4bf7593d664` | kept | |
| `cranelift/filetests/filetests/isa/x64/f128const.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/f128const.clif` | `df664bf4de2ca201e804e017aa39460dca5bf20e26a681e64f85344b6cedf406` | kept | |
| `cranelift/filetests/filetests/isa/x64/f16-f128-bitops.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/f16-f128-bitops.clif` | `f3f3ec41726809932f80dc9b148924969a20cfd290d8df2ced94d7a1847856e1` | kept | |
| `cranelift/filetests/filetests/isa/x64/f16-f128-round-unsupported.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/f16-f128-round-unsupported.clif` | `16b3d5cfdc2b504404e7c324d0911899a487ddaaa1a4e3d233a473f6755ed234` | kept | |
| `cranelift/filetests/filetests/isa/x64/f16const.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/f16const.clif` | `b091a13dfe6ffae68225d8e76bcd331022716b43b11ccd9103ce024a543ffd1a` | kept | |
| `cranelift/filetests/filetests/isa/x64/f64-branches-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/f64-branches-avx.clif` | `f2615c55be6ad14a0287e04fa7b7c947558e49b288c79f4972ac5bf2aa0e1c85` | kept | |
| `cranelift/filetests/filetests/isa/x64/fabs.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fabs.clif` | `8b55db8abc4763a66f0975d4f540ab0e5d05dfdc8c69446ae70e26ca8dcba12c` | kept | |
| `cranelift/filetests/filetests/isa/x64/fastcall.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fastcall.clif` | `c7a16e04537364a1de92e07d3017230a91f376a23f368657618891c9b26587ce` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcopysign.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcopysign.clif` | `425eed35e89faead70b5a53963d6eddb598223ed5f49cda9c79359e99f265f73` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcvt-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcvt-avx.clif` | `6458572713f1be125c197ad502dce8b77b4a888e7f02bafd3c3092e8c4ae03d3` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcvt-from-sint-widen-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcvt-from-sint-widen-load.clif` | `5b8b2f63c9a5e67a5171f8f126a52495d0a9995d6b0ad493ffa51aba9acb780f` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcvt-simd.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcvt-simd.clif` | `35c2da91c567b27ad83825cba78e4ab83c4bd19c632d58e9aabc3165645e92ae` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcvt-small.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcvt-small.clif` | `356b9e82adb20a37449f37a925ed5572bcaf71aefcee72b7123f29ed90fc3f86` | kept | |
| `cranelift/filetests/filetests/isa/x64/fcvt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fcvt.clif` | `9d2ce7af20dda503559478991498354697813af69d4f58e96b1e2236ad9c9303` | kept | |
| `cranelift/filetests/filetests/isa/x64/float-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/float-avx.clif` | `a14302230ab5d458f87a6fda63c11f599bc5c4d0152077fdd6d5631fcac22470` | kept | |
| `cranelift/filetests/filetests/isa/x64/float-bitcast-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/float-bitcast-avx.clif` | `00a6e833b656303a078217e09fa4090a5f5b9260990af4a6f6700044aa067724` | kept | |
| `cranelift/filetests/filetests/isa/x64/float-bitcast.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/float-bitcast.clif` | `0ac764629cf2bd20162778fba81bf2d61ed7ca79f8c21d7403d32b1d127b2894` | kept | |
| `cranelift/filetests/filetests/isa/x64/float-bitops-mem-operand.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/float-bitops-mem-operand.clif` | `d38bb88af060f5b6761fd00f8cd7a37b1662f574972b5fa97a9a60627cf2881e` | kept | |
| `cranelift/filetests/filetests/isa/x64/float-scalar-pair.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/float-scalar-pair.clif` | `9040f95e782e2dc16de4b2b511b4bf8b40929852a0e23f2d1711f964011b9dbe` | kept | |
| `cranelift/filetests/filetests/isa/x64/floating-point.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/floating-point.clif` | `95e404d57e644ef661ac5692c7a49bf8f02a3c22dd33701ace737b35e2336ca7` | kept | |
| `cranelift/filetests/filetests/isa/x64/floor-libcall.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/floor-libcall.clif` | `14caa33ddb191edb78961679fdda94189041c9b39f34c505fc812949fa68eb12` | kept | |
| `cranelift/filetests/filetests/isa/x64/floor.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/floor.clif` | `723ff48f307d5dbc6e7d171d586a5d8582cfb466642157e2300ede8a225b2f64` | kept | |
| `cranelift/filetests/filetests/isa/x64/fma-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fma-call.clif` | `9d83c35abfc98a493692dafcd2ba9c380d8aeecf9d643c1cfc423fb590e6456b` | kept | |
| `cranelift/filetests/filetests/isa/x64/fma-inst-opt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fma-inst-opt.clif` | `9a84a9ebbefcef3e546f4ba4bf9d38590f72d391b9b89902dc6e4e27ef98f657` | kept | |
| `cranelift/filetests/filetests/isa/x64/fma-inst.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fma-inst.clif` | `4e2ddd2344c96e5fc7311c97ab64a067f543abc8fe787135a9d6a74942e4e2c0` | kept | |
| `cranelift/filetests/filetests/isa/x64/fmsub-inst.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fmsub-inst.clif` | `085b5a78ee78c19c066e754bc862e9b67565fb1f876a1a1d87a68974afbd90ce` | kept | |
| `cranelift/filetests/filetests/isa/x64/fneg-abs.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fneg-abs.clif` | `79584155f243777c26d52136899e5f23a04e41aa59e97a03caf2a098328f3b6a` | kept | |
| `cranelift/filetests/filetests/isa/x64/fneg.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fneg.clif` | `4f65b8cb4a013fd2aaa07de56350810052515bd31faec50508705773e7edf22a` | kept | |
| `cranelift/filetests/filetests/isa/x64/fp_sp_pc.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fp_sp_pc.clif` | `0f450921e154230b65ade95201925a067be60104f899621d059e1217adc75de9` | kept | |
| `cranelift/filetests/filetests/isa/x64/fpromote-demote-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fpromote-demote-avx.clif` | `222584bd5a17bdabe5172227353c277aab0a9d0a9f5df16152bbc1beede1db37` | kept | |
| `cranelift/filetests/filetests/isa/x64/fpromote-demote.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fpromote-demote.clif` | `ae6982a107dbc314614a32ed3ddb1666814d6d195a3ddc07b326994e4a6b619f` | kept | |
| `cranelift/filetests/filetests/isa/x64/fpromote-fdemote-unsupported.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fpromote-fdemote-unsupported.clif` | `34b78f8e3d2b551f718def7159b67e4357d95750638fa77302d4f71a81240ef4` | kept | |
| `cranelift/filetests/filetests/isa/x64/fsqrt-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fsqrt-avx.clif` | `caee02f4f95b10822851c41943a5f356821da4607b49c1a05154adfbbf9c0eb7` | kept | |
| `cranelift/filetests/filetests/isa/x64/fsqrt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fsqrt.clif` | `db1d495bbba1c42738134d1c8984b9075ae57fb9d4518c7cba2d8ff7ce2c4501` | kept | |
| `cranelift/filetests/filetests/isa/x64/fuzzbug-60035.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/fuzzbug-60035.clif` | `3cd362342d6e2ed1c9cf307889c5a24afa10e06f65831bc6acf0ceac296cbe33` | kept | |
| `cranelift/filetests/filetests/isa/x64/i128-shift-amount-bt-bzhi.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/i128-shift-amount-bt-bzhi.clif` | `fb5d7d571dbe84e3c8593b63d860d0f5d6b7328237950b610e5abce58b59de16` | kept | |
| `cranelift/filetests/filetests/isa/x64/i128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/i128.clif` | `404b98fe5c2e6fa42995d268a9af26c774458f581bd4481e39ec6394e74de46d` | kept | |
| `cranelift/filetests/filetests/isa/x64/iabs.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/iabs.clif` | `da81b3469c5c090b31f6eaf76260ddd20a2e7ea8e04da80761464c502825dd41` | kept | |
| `cranelift/filetests/filetests/isa/x64/iadd-pairwise-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/iadd-pairwise-avx.clif` | `0971bec1ecd33f3b0d9dbad1b5d7d52dac75a105a0a6ae8015acacbe414129d6` | kept | |
| `cranelift/filetests/filetests/isa/x64/iadd-pairwise.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/iadd-pairwise.clif` | `f1455713bf32c569c528f31baa3af56e490181ca5936cdeaaceccd93db01ff1b` | kept | |
| `cranelift/filetests/filetests/isa/x64/iadd_isub_bor_bxor_brif.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/iadd_isub_bor_bxor_brif.clif` | `96701bd524d23406e94da06ec5967ea153f143ae1dbf53f020f766b20cdeb536` | kept | |
| `cranelift/filetests/filetests/isa/x64/icmp-recursion-opt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/icmp-recursion-opt.clif` | `040b5313fc364fb0e261c63347ff4d7c88362a3e5f0ed3f881216778ab7fdf5e` | kept | |
| `cranelift/filetests/filetests/isa/x64/icmp-recursion.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/icmp-recursion.clif` | `d1c926c44125c08bed56ef2b7899d342b08aea95abd98fbc2cd5d0ea13d8ccab` | kept | |
| `cranelift/filetests/filetests/isa/x64/iminmax-i128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/iminmax-i128.clif` | `ec72e6a8ad68a0b988ff0c717e8f6b1d227652a89ea8decfcfb20ac00da13566` | kept | |
| `cranelift/filetests/filetests/isa/x64/immediates.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/immediates.clif` | `5e12061b497399844576040991d0321bab69e43ed12d99dfb0e9c4431ceead95` | kept | |
| `cranelift/filetests/filetests/isa/x64/inline-probestack-large.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/inline-probestack-large.clif` | `9d77f6c983547e723e3f8847300fc46a8fa428ece3d57e0b89d7c8186c6a5543` | kept | |
| `cranelift/filetests/filetests/isa/x64/inline-probestack.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/inline-probestack.clif` | `88cd742a5d1375a3e0de871a3c77a5f88340ec2222623a51111e8d9ea6679fd8` | kept | |
| `cranelift/filetests/filetests/isa/x64/insertlane-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/insertlane-avx.clif` | `c5b0ec6b8cadd7eed086991ce69fc6891333b61296d41caf94b7d44100a27952` | kept | |
| `cranelift/filetests/filetests/isa/x64/insertlane.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/insertlane.clif` | `3504b6fa274dd034ff34d5a5ae4b027dee6fcccf8998f396625661aeaf4584e1` | kept | |
| `cranelift/filetests/filetests/isa/x64/interrupt-poll-stack-map.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/interrupt-poll-stack-map.clif` | `365c64059d10675eace0a850a72b4c9e1a203f04ab9e503b06c880fbd2c31e06` | kept | |
| `cranelift/filetests/filetests/isa/x64/interrupt-poll.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/interrupt-poll.clif` | `479de86331b737a56a15c1ce07844dbc39b05a0f8ad089c4ab584feb23be0fd2` | kept | |
| `cranelift/filetests/filetests/isa/x64/ishl.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ishl.clif` | `8280f9f2f9332a6f6245620b453a007bec6cba6f26188283b05dcba19b34e235` | kept | |
| `cranelift/filetests/filetests/isa/x64/issue-10906.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/issue-10906.clif` | `20972957d1fea92d52ce4933c0945dfec395fc8bcb77e693a32e03ec37d8232d` | kept | |
| `cranelift/filetests/filetests/isa/x64/issue-8659.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/issue-8659.clif` | `8eb47df8decd0ba7636b1e3da4c0fa31de7f6673e87001b294f0a2f0ec172615` | kept | |
| `cranelift/filetests/filetests/isa/x64/lea-shared-iadd.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/lea-shared-iadd.clif` | `28d1ed4ee32d861ae690e616bb7830604ae949fa82918c7d7c85ba723bd30d4b` | kept | |
| `cranelift/filetests/filetests/isa/x64/lea.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/lea.clif` | `1f4d2efd58c55e6b8a07d755e3a690b263a3ca68df7d1d82955de9be7b8edacd` | kept | |
| `cranelift/filetests/filetests/isa/x64/leaf.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/leaf.clif` | `09351c28e56c58132a9801af57f17a54ee720dac07e6e1b26b4a345ecafa7f10` | kept | |
| `cranelift/filetests/filetests/isa/x64/leaf_function_detection.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/leaf_function_detection.clif` | `cc64d25f32138a300ad850ab7dbc67a21f189388ccd1390e68aaebb1cca4770b` | kept | |
| `cranelift/filetests/filetests/isa/x64/leaf_with_preserve_frame_pointers.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/leaf_with_preserve_frame_pointers.clif` | `9976bc7396ce9b6d54d3189eaece7c65813eec1efed605f9a0d18fb9b0f4bf2f` | kept | |
| `cranelift/filetests/filetests/isa/x64/llvm-abi-no-split-stack-u128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/llvm-abi-no-split-stack-u128.clif` | `9ff03e491a9dd33494e0f607828566a8dc32bf7b796d1f662791f34c8c194396` | kept | |
| `cranelift/filetests/filetests/isa/x64/llvm-abi-option-u128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/llvm-abi-option-u128.clif` | `9b7a4e41c38c2542f61ab5801ac544d8e9bfca4f1bf4042ef418371a917693fb` | kept | |
| `cranelift/filetests/filetests/isa/x64/load-extends.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/load-extends.clif` | `e2b352e0766f78dedeab162e5761b8f3841b52a145920b28130611a32807e234` | kept | |
| `cranelift/filetests/filetests/isa/x64/load-f16-f128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/load-f16-f128.clif` | `bdc401715c41743db5837a1562a78ad314ed8ad1b77eba54ebedb5cb81f4159b` | kept | |
| `cranelift/filetests/filetests/isa/x64/load-op-store.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/load-op-store.clif` | `07abb902f9b0b4402b5f2f21dd1c6a731eb8d98e3afe9c315ca04dc0f04feda2` | kept | |
| `cranelift/filetests/filetests/isa/x64/load-op.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/load-op.clif` | `a5a80a1e0296bf99cddd94f3ab3be9d72add86f45b649c72b38603d3f8b735d3` | kept | |
| `cranelift/filetests/filetests/isa/x64/load-small-vector.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/load-small-vector.clif` | `a747854a4ef77e366b727e482bf32251ae8fd84212d989436e9aa012bc8f5968` | kept | |
| `cranelift/filetests/filetests/isa/x64/move-elision.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/move-elision.clif` | `559483ee9f21583cb426322dfe3a22d07018cabcf5741ebe04e4d0cc2ac2060c` | kept | |
| `cranelift/filetests/filetests/isa/x64/mul-with-optimizations.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/mul-with-optimizations.clif` | `cc02185bf6ae8402efa7e954547587c5b5364f4b25eb6e02c77126529d74b543` | kept | |
| `cranelift/filetests/filetests/isa/x64/mul.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/mul.clif` | `7608fc8d5fcc5b6d4becd7bc3652d8433fcaffa63b119ea06a93af3977eb8f45` | kept | |
| `cranelift/filetests/filetests/isa/x64/mul_overflow_flag_consumers.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/mul_overflow_flag_consumers.clif` | `9f2dedf4efd511b589cc0200e71ab304d94a8fe0e05abf968e8f41d80f4fdc68` | kept | |
| `cranelift/filetests/filetests/isa/x64/nan-canonicalization-sse41.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/nan-canonicalization-sse41.clif` | `55116cdd8ab3179df032c6529ea8465d984bd10aea79f47f9baa5081715a1e42` | kept | |
| `cranelift/filetests/filetests/isa/x64/nan-canonicalization.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/nan-canonicalization.clif` | `8150b52993dcc7a25123537643aad17e19b8f0b74ad4eda34b0e09662d4fda7a` | kept | |
| `cranelift/filetests/filetests/isa/x64/narrowing.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/narrowing.clif` | `4e52a441c283c85d67248104e418139749207769e0e66bfb5ce840b299051b8b` | kept | |
| `cranelift/filetests/filetests/isa/x64/nearest-libcall.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/nearest-libcall.clif` | `a9e716e3d65f5131797f6f847906c70afc3d1d84552071beb5a70951802529de` | kept | |
| `cranelift/filetests/filetests/isa/x64/nearest.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/nearest.clif` | `8536d75271ac1107d0d4e716b041111cbbec06bf00ce6b1efa8f82e2b5625a0a` | kept | |
| `cranelift/filetests/filetests/isa/x64/patchable-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/patchable-call.clif` | `261489f8911f4d5bcd97f7cc57320b476a1c1a55865d12c1686b7b8f6c152993` | kept | |
| `cranelift/filetests/filetests/isa/x64/pinned-reg.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/pinned-reg.clif` | `cffb35c69f7cc15e18c0334297bf238dcc45113a722e64072ad8a10bd70dcf00` | kept | |
| `cranelift/filetests/filetests/isa/x64/popcnt-use-popcnt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/popcnt-use-popcnt.clif` | `a47059a9167ccb3090d1ae882120e84df7a23d77f46a6dfe1d3140216e76de20` | kept | |
| `cranelift/filetests/filetests/isa/x64/popcnt.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/popcnt.clif` | `310cbe383bcf863122720a93c90ae0b490d2865a947f4792918534e059a24a0a` | kept | |
| `cranelift/filetests/filetests/isa/x64/preserve-all-probestack.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/preserve-all-probestack.clif` | `de2d95766e84225c104eb39668bcca5f42bd33983446209ae646d89f617d8bbe` | kept | |
| `cranelift/filetests/filetests/isa/x64/preserve-all.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/preserve-all.clif` | `f37f505160a9adeb6d0cd281c15b934684db386d468043e7c0cd7934c0badb3d` | kept | |
| `cranelift/filetests/filetests/isa/x64/probestack.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/probestack.clif` | `39895b69602aab0cd1bdcb51dc7c4914e8f53b16c9718d7beb6f2450ddd152ca` | kept | |
| `cranelift/filetests/filetests/isa/x64/return-call-indirect.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/return-call-indirect.clif` | `d17364f3e99aa62e29345c334f671cedc1b778337d2b97495c8c9ba568bc860d` | kept | |
| `cranelift/filetests/filetests/isa/x64/return-call-matching-signature.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/return-call-matching-signature.clif` | `371177f9314f93133a9632923377ddcfdfc8c54228b940cb172a0e4ffd99ad4f` | kept | |
| `cranelift/filetests/filetests/isa/x64/return-call.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/return-call.clif` | `6b26eb3597a5c2e40c992939a4bd0377c2687970e2b364d3665c7ea7e38857f0` | kept | |
| `cranelift/filetests/filetests/isa/x64/sadd_ssub_usub_overflow_brif.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sadd_ssub_usub_overflow_brif.clif` | `146be7ccd950a5a81f40e6798f95566547a5e5fe1c14addf9171684a191dd1f6` | kept | |
| `cranelift/filetests/filetests/isa/x64/scalar-bitselect-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/scalar-bitselect-load.clif` | `4579b03ac2d85eb544596e985785844bba0cfc4deaf00e773635036db3fcd4a3` | kept | |
| `cranelift/filetests/filetests/isa/x64/sdiv.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sdiv.clif` | `8177f45260d1ec5ca6fa6810a63d001be58540ed5189ebe25a15c3356b0443b7` | kept | |
| `cranelift/filetests/filetests/isa/x64/select-i128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/select-i128.clif` | `b4264abcf5446d9bfc496c3459ddc2a90ba54dbfd5b132163cf460f2a5e2bc5a` | kept | |
| `cranelift/filetests/filetests/isa/x64/select-issue-3744.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/select-issue-3744.clif` | `730e370a7c82a9e0933d0ba0ebb19b60d2cc66c555c8a55361f9931b5fefd30a` | kept | |
| `cranelift/filetests/filetests/isa/x64/select.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/select.clif` | `f16c0cfddc5d47b1dc0775e5307c6c1db122db148c755c6d8c4dd27c744b305c` | kept | |
| `cranelift/filetests/filetests/isa/x64/separate-constant-pool.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/separate-constant-pool.clif` | `20a2f1dae3e09d3e144be726e434bc613a80f42c935613572c17ed6a7fd6b551` | kept | |
| `cranelift/filetests/filetests/isa/x64/sextend.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sextend.clif` | `43424fb1a21b28d1162275b013ddb9c4d426f8074301f20ebce3ec48d82f784e` | kept | |
| `cranelift/filetests/filetests/isa/x64/shift-to-extend.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shift-to-extend.clif` | `a1298a299809c207c4d71f932848943fe3e2dba64189faffde5a5dcdb26a7de0` | kept | |
| `cranelift/filetests/filetests/isa/x64/shld.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shld.clif` | `118e28d7e901ec4842011ca27513b7567a46583fdcd36a29d8da927a3c36aa07` | kept | |
| `cranelift/filetests/filetests/isa/x64/shuffle-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shuffle-avx.clif` | `98c84d767190d2c263c58593585be97f9f3eb7e6397c1661f97860719c4ccf79` | kept | |
| `cranelift/filetests/filetests/isa/x64/shuffle-avx512-single-source.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shuffle-avx512-single-source.clif` | `3befab2cffef2a9f149b00d54c6884589db7f61ebc550b96bf5b43a0a45d33a6` | kept | |
| `cranelift/filetests/filetests/isa/x64/shuffle-avx512.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shuffle-avx512.clif` | `ca52a5a5204a3a96023b9e83e4ba5c3bb6ac1ecaaf441a5766b1dee15ccc4191` | kept | |
| `cranelift/filetests/filetests/isa/x64/shuffle.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/shuffle.clif` | `e0e7830f69ec6bc6531b8e8719abc71c9579f8868c72abdb6c368ab1bc54a5ca` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-abs-avx512.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-abs-avx512.clif` | `857791d4b890664f195afe6372afad76f33cb19755d9a3a8889597bde672fa26` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-arith-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-arith-avx.clif` | `ebbe1791919d2dffc86ac96be961e16d7e34f589207a25ce9798196e0167f712` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-bitselect.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-bitselect.clif` | `857fea69d45fa965e1b6ff3394e060d2a1ef2eb4c96aca890f675384e014fb46` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-bitwise-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-bitwise-avx.clif` | `c9549d7f4113c520638c2d914524e9cfc5e9012c1737a8977ff3a933bad8400a` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-bitwise-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-bitwise-compile.clif` | `e7a44c0b528fbbfa1e4b554466a5c7252cac780ba36fcf3006d689a444b5433d` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-cmp-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-cmp-avx.clif` | `7f3a9507b087a026e9dbed5ea1e5f5a35fc9f5173ae40a78eb80a0b976108c08` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-comparison-legalize.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-comparison-legalize.clif` | `3748da512eaa24fef62980b429f4837b544317a2d08e6daa2847c9375af2ea7b` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-fcmp-unaligned.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-fcmp-unaligned.clif` | `c3bcc3eb2813003d9553178c53c4fdc12bc174e94a2f415f8f9b7085d4d9a215` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-float-min-max.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-float-min-max.clif` | `b40a4645092abe042d2d70a4afeb90809b47e911201e1980f33218621136400a` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-i64x2-mul-avx512.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-i64x2-mul-avx512.clif` | `75f4bfc5d75a1f01c151b2f8e1bd35e51cb9c4994e63431f6b9daad3969837e0` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-i64x2-shift-avx512.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-i64x2-shift-avx512.clif` | `7552a0c1bcf320ce03a02096e6ec73874ac2d87bc5c367e2d20d510cb26d4f6d` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-lane-access-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-lane-access-compile.clif` | `3ba837f33f979602f447b92fd4944167fd120c7452e8274a88de8a94b6f262cb` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-load-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-load-avx.clif` | `4e4f68f3a23ac333c388f00ff8d2c33843d0017d64284945ba40e175ec9c1a94` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-load-extend.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-load-extend.clif` | `fd83b232c9660326107e0d34f5e9d2eb1b41bb99cd4761465029a7b3be6ba896` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-logical-compile-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-logical-compile-avx.clif` | `5089a02bc97d1adcc10c23109d51c5228c2046c21f508a8554d7e59a20120e6e` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-logical-compile.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-logical-compile.clif` | `af43f7309528e8e4aa4895e02c74e39b73c5ff9e68a93dcee3678da7e2b6a493` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-make-vectors-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-make-vectors-avx.clif` | `fc013d84d56042263ee1f48d2b225aa8deab5e413b969703714393d918078e4b` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-make-vectors.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-make-vectors.clif` | `61b208a060667d35404d76da1c9cf63486ab45ea3169f70d6bcbbcbcd0022227` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-pairwise-add.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-pairwise-add.clif` | `fd8a0a80381ea97c81d6da9b9515f90a9b16bd3540a40b13314e3ef8858b166f` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-splat-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-splat-avx.clif` | `e7516f8f52233b375337b0fa0f9ad0fde52ce54d6dac65db17c035fb474bc566` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-splat-avx2.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-splat-avx2.clif` | `db6d36c3b707f10fb301c1b0eed634362adbe905d4cffaf8f3e493a3d66229a9` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-splat.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-splat.clif` | `544c3328bfe1830033c110755b96e1437526e9584571265c3a06b3e0550b8dc6` | kept | |
| `cranelift/filetests/filetests/isa/x64/simd-widen-mul.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/simd-widen-mul.clif` | `711d69d0fd38bd777aa44ab2593ce8a8784bea2c82fec5d731081f8f120c3a91` | kept | |
| `cranelift/filetests/filetests/isa/x64/sink-load-store-of-bitwise-op-on-float.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sink-load-store-of-bitwise-op-on-float.clif` | `15a823e3aaac1ad566c604be30e1f491458ce3bebc5a1ccdf56a0d23b35519e8` | kept | |
| `cranelift/filetests/filetests/isa/x64/smulhi.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/smulhi.clif` | `5f85725b89016ff2951e0bc694d100831d1ff91dac243771862a2c4650d7d301` | kept | |
| `cranelift/filetests/filetests/isa/x64/sqmul_round_sat.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sqmul_round_sat.clif` | `9bde51f8b94550fe4e751a5b7a0609c43459bcaa78a3c44e483c202881ecc831` | kept | |
| `cranelift/filetests/filetests/isa/x64/srem.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/srem.clif` | `c8cf7fdb39fa9c99981a20ce4a0df7b3a0c33635e3a26cf4c90e6acdfa45ea8d` | kept | |
| `cranelift/filetests/filetests/isa/x64/sshr.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/sshr.clif` | `321c5c8150e2159f3e63cbd79f30a0b0b5ea231048508f5c6638075b827e1b90` | kept | |
| `cranelift/filetests/filetests/isa/x64/stack-limit-handler.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stack-limit-handler.clif` | `b85045c9662977ad5dfff4bc0fe6da3fe00a7991589a5462fcc6cb4eff6ac8a1` | kept | |
| `cranelift/filetests/filetests/isa/x64/stack_switch.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stack_switch.clif` | `a9beed8efc8c6cd927324f4626a054c2925ba3b7bdf925106b9dfb0c75f4958f` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot-addr-offsets.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot-addr-offsets.clif` | `ed03654f7654a065a94763ca00a422b4cbcc595d40c7713d2b29573679d9fd66` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot-align-too-large.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot-align-too-large.clif` | `e5b0859462f01da32c1667382f889efbabd0886321fcdf624ab636ca2ac5d581` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot-impl-limits.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot-impl-limits.clif` | `8e6ee4d2c91287f25a2afb056c6b225c2cd96e2884fb0fb366b0b1ebbfc773a3` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot-large-load-offset.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot-large-load-offset.clif` | `887782096ba313ded5cbd9e9993c7949837242d2be036ca72ae9945bd8273cf5` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot.clif` | `444b95b543f8c8e8aa8e74b81ad78d8ddd248d2bddf6da2b7365b6cd0b675f8f` | kept | |
| `cranelift/filetests/filetests/isa/x64/stackslot_alignment.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/stackslot_alignment.clif` | `a63fa8aa3a3a17a6b649e450b96fb963109cf68b432947c4cf6a79bf08b174bc` | kept | |
| `cranelift/filetests/filetests/isa/x64/store-f16-f128.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/store-f16-f128.clif` | `a2e5e254f58b76c79bb0cceaf2cf62431c4c9bf169ec0886e052af84ce1154c7` | kept | |
| `cranelift/filetests/filetests/isa/x64/store-f16-sse41.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/store-f16-sse41.clif` | `afda6d3711eb53f4f1d5ec5b7d435d7026ed433d2da06c35590aca1543669909` | kept | |
| `cranelift/filetests/filetests/isa/x64/store-imm.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/store-imm.clif` | `ffbe550c28478d662ce645466ebc32931438825d1dc1f5179531c73d5c6f218c` | kept | |
| `cranelift/filetests/filetests/isa/x64/store-small-vector.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/store-small-vector.clif` | `4cfc88ca0d43225199e3853757ccefe18ca03136c7b772f2bece33aa4dd82afe` | kept | |
| `cranelift/filetests/filetests/isa/x64/struct-arg.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/struct-arg.clif` | `be90c9b3d8ee92d2e189b109e2aac42c1d0a3d6a9f78d98f77a473ddd2399049` | kept | |
| `cranelift/filetests/filetests/isa/x64/struct-ret.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/struct-ret.clif` | `db301fe6d0d1fd29ac3463321e5be3e2b887a9fbf92c93b3a13a8a083cc6cd77` | kept | |
| `cranelift/filetests/filetests/isa/x64/symbols-pic.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/symbols-pic.clif` | `bc5e3381265ea642d9238a1a4f40d254798c8e33be7ba2918499fb4ddad1a106` | kept | |
| `cranelift/filetests/filetests/isa/x64/symbols.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/symbols.clif` | `5adb9c80862169c6a491eee16581a6df1a18622ca72b8f33e9c4f89662f5e4bc` | kept | |
| `cranelift/filetests/filetests/isa/x64/tail-call-conv.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tail-call-conv.clif` | `f01af5e9c1f59ba3ddd4cf1e381ef19290ba4707d8a7b0c15fce41c364db8727` | kept | |
| `cranelift/filetests/filetests/isa/x64/tail-call-grow-frame.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tail-call-grow-frame.clif` | `a65151010705915561720a187728823d1dca864ba78cdb49b97dc38c3263bf40` | kept | |
| `cranelift/filetests/filetests/isa/x64/tail-stack-limit.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tail-stack-limit.clif` | `211761fb18e9f8adace38a9f8c4fb41b6af5cdf083fc6a2d0fc473afd92eba99` | kept | |
| `cranelift/filetests/filetests/isa/x64/tls_coff.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tls_coff.clif` | `a889db4050f861bfb76a418ac43bf52d863b7e25da0c89ad892981c36cd2b846` | kept | |
| `cranelift/filetests/filetests/isa/x64/tls_elf.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tls_elf.clif` | `b680cfa2fea579018cce474f044447b0cfadb5bf5c651e13bc1ed65c531a0b27` | kept | |
| `cranelift/filetests/filetests/isa/x64/tls_macho.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/tls_macho.clif` | `e721c41f0fbf429ed4461e5613fcc0d8d8e4a34bdb1fe3edada50028ad4ed733` | kept | |
| `cranelift/filetests/filetests/isa/x64/too-large-stackframe.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/too-large-stackframe.clif` | `45f697f4bc8ccc6d7fd31a8b6fb1f1f0baf5314a7913220aaf79f0a0485fb402` | kept | |
| `cranelift/filetests/filetests/isa/x64/traps.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/traps.clif` | `3fb7371d810fc79a178c5b3ec00762e7fbc455e6dcee39fc2950f52cf9778e1f` | kept | |
| `cranelift/filetests/filetests/isa/x64/trunc-libcall.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/trunc-libcall.clif` | `653a78006d2f9bf0206ade90630b6e0059e1650f578d37371143445ffdace802` | kept | |
| `cranelift/filetests/filetests/isa/x64/trunc.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/trunc.clif` | `c821a7051f4c7d582715c76afa9417baa4897cb8227fae3a9c41d21cba8e75ed` | kept | |
| `cranelift/filetests/filetests/isa/x64/uadd_overflow_brif.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/uadd_overflow_brif.clif` | `e78503171ecab3f04f7d0e86e253ff5cd73a4f5b6f01e026a5677cbf203092c4` | kept | |
| `cranelift/filetests/filetests/isa/x64/uadd_overflow_flag_consumers.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/uadd_overflow_flag_consumers.clif` | `80fdfb40dd437f6bfd458607beab49ab609d9e84872495f7bd2ec6beda4993e7` | kept | |
| `cranelift/filetests/filetests/isa/x64/uadd_overflow_trap.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/uadd_overflow_trap.clif` | `3ed1d052cf92b20a457e9d9117c994ddabdc214e0096ada2e355ff249c382851` | kept | |
| `cranelift/filetests/filetests/isa/x64/udiv.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/udiv.clif` | `a08ac1c6762c7e87662ee47d2cadd081d851f75d3f7590daaa9e82d415421af7` | kept | |
| `cranelift/filetests/filetests/isa/x64/udivrem.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/udivrem.clif` | `c6756b247a89b435d9c933dab02575f987df649c37fe9bca854e6df103f15dc8` | kept | |
| `cranelift/filetests/filetests/isa/x64/uext-sext-handling.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/uext-sext-handling.clif` | `665a506ebf39ac8024415d7fbb59455943de5d5f478347e4f4fe9ac342585772` | kept | |
| `cranelift/filetests/filetests/isa/x64/umax-bug.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/umax-bug.clif` | `fc960f4b5449995286b6215bcc46015cc023746a1d260aa0a29a587196051d86` | kept | |
| `cranelift/filetests/filetests/isa/x64/umulhi.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/umulhi.clif` | `1511991e7b0d0f7be9c706cf47482bf1d2643dbea42b8dd6bc88b13c72eece22` | kept | |
| `cranelift/filetests/filetests/isa/x64/urem.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/urem.clif` | `055bdcc4c0f9e27770dba587aa8555bcfe906d59355a77d7aa7ce533158e17b0` | kept | |
| `cranelift/filetests/filetests/isa/x64/user_stack_maps.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/user_stack_maps.clif` | `aac219701cc45adfb553fa16e0e61444f7d58edd32d7785ea10119528597f60e` | kept | |
| `cranelift/filetests/filetests/isa/x64/ushr.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/ushr.clif` | `bea694020ae6ef44844c847c72fabaf0014521218ace228c6ab77fef15d37869` | kept | |
| `cranelift/filetests/filetests/isa/x64/uunarrow.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/uunarrow.clif` | `fd4bcf22fac1944285bf25db032ef1996598f5c845aba0c3bd1d25c7801ff513` | kept | |
| `cranelift/filetests/filetests/isa/x64/vany-true-i8.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/vany-true-i8.clif` | `78bd12580aa086d7db6993d6b12089841d7af42d833a5484d84883c5b5f6d0f9` | kept | |
| `cranelift/filetests/filetests/isa/x64/very-carefully-sink-loads-in-float-compares.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/very-carefully-sink-loads-in-float-compares.clif` | `c3e2ee2f9a38e3450ebb0aa0cc8e4f83d0185a1be61352682a811b5f7aed2e4b` | kept | |
| `cranelift/filetests/filetests/isa/x64/vhigh_bits-avx.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/vhigh_bits-avx.clif` | `e51cb7526a6b472d1581178f92fd7a8ea3c954fbae733baf79a5b8afb0fefe88` | kept | |
| `cranelift/filetests/filetests/isa/x64/vhigh_bits.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/vhigh_bits.clif` | `8e4a72bde0e08da0fd02f205b5348b7140863688d8f13e2d7020c4fc16a84a50` | kept | |
| `cranelift/filetests/filetests/isa/x64/volatile.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/volatile.clif` | `5d4dc96f52094ff9715774e72f6d333fb4272da26869cfee0e8e51229818238a` | kept | |
| `cranelift/filetests/filetests/isa/x64/widen-high-bug.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/widen-high-bug.clif` | `a4d64f9fd832801d28537c9941db3164e23b30ed2f1093c3dd42618cc4553c30` | kept | |
| `cranelift/filetests/filetests/isa/x64/widen-low-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/widen-low-load.clif` | `747e0ed226aa39460002afa3f7c59c28bbd2ab1d0cf58fa5907c444577612cee` | kept | |
| `cranelift/filetests/filetests/isa/x64/widen-narrow-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/widen-narrow-load.clif` | `fd73bd247d651df4c02226171c05de5406069841c86932392c7fdb39f5f41eae` | kept | |
| `cranelift/filetests/filetests/isa/x64/widening.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/widening.clif` | `6fdaea4e04d3b87554701c728dcaad900027f90b40929d3943d1786a46b87c9e` | kept | |
| `cranelift/filetests/filetests/isa/x64/winch-callee-pop.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/winch-callee-pop.clif` | `e20d0149112332f68f9fed59248b2d639cd38c5a62b734b6ac2ea241d487e399` | kept | |
| `cranelift/filetests/filetests/isa/x64/winch.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/winch.clif` | `0c2f59844c42c0058913b40438041c9afda3a6fa2182234ecb8936c119d24c96` | kept | |
| `cranelift/filetests/filetests/isa/x64/x86-64-v3.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/x86-64-v3.clif` | `d540968c09b603844968559771aeaaf8219474354a45998a063dee7ce4ed471b` | kept | |
| `cranelift/filetests/filetests/isa/x64/xmm-select-load.clif` | `crates/rtc-cranelift/tests/filetests/isa/x64/xmm-select-load.clif` | `836b3739b802e5781f434b9ec464f82ca298b642b08ea57bc48fe7664ccf5bb1` | kept | |
| `cranelift/filetests/filetests/verifier/alias_regions.clif` | `crates/rtc-cranelift/tests/filetests/verifier/alias_regions.clif` | `4a745b989beeae70fae6191235f7e39e97b1b87b0e7372980d7cb275f9a7a0e2` | kept | |
| `cranelift/filetests/filetests/verifier/argument-extension.clif` | `crates/rtc-cranelift/tests/filetests/verifier/argument-extension.clif` | `c4907ec8f927417cecc5f284a4a0c55f2d81d719917ca31b66a71d8663903564` | kept | |
| `cranelift/filetests/filetests/verifier/bad_layout.clif` | `crates/rtc-cranelift/tests/filetests/verifier/bad_layout.clif` | `8d01a06dfb972138a2fe423b7cf775aa534c520c19755e37f2b8a86712ef8a19` | kept | |
| `cranelift/filetests/filetests/verifier/bitcast.clif` | `crates/rtc-cranelift/tests/filetests/verifier/bitcast.clif` | `3abc0b67fe7349d8a607b4c722c8fba42128ff7173c0b33a61d56423d2255133` | kept | |
| `cranelift/filetests/filetests/verifier/cold_entry.clif` | `crates/rtc-cranelift/tests/filetests/verifier/cold_entry.clif` | `6848621fd1aa3167d746c1a2bc3b95bc690ad6086f77a5464e0c77ecdff8d67f` | kept | |
| `cranelift/filetests/filetests/verifier/constant.clif` | `crates/rtc-cranelift/tests/filetests/verifier/constant.clif` | `fbddf46acd11f61224f1bde5fe0b54c95b97f677865ea33b32abbcdae508b5b3` | kept | |
| `cranelift/filetests/filetests/verifier/debug_tags.clif` | `crates/rtc-cranelift/tests/filetests/verifier/debug_tags.clif` | `00f49ad7c79994bed8460aec7077a6c2c084a45e090f7ea24f0cffa8c370dd8b` | kept | |
| `cranelift/filetests/filetests/verifier/defs_dominates_uses.clif` | `crates/rtc-cranelift/tests/filetests/verifier/defs_dominates_uses.clif` | `809e70cb6fca2e07550a894039618622e73c659c381d3171d26842404b6840ff` | kept | |
| `cranelift/filetests/filetests/verifier/duplicate_alias_region_user_id.clif` | `crates/rtc-cranelift/tests/filetests/verifier/duplicate_alias_region_user_id.clif` | `b04e2db1b0175af6a95360622b5c755acee105bd081d46929d6c9b7cb1d92741` | kept | |
| `cranelift/filetests/filetests/verifier/exceptions.clif` | `crates/rtc-cranelift/tests/filetests/verifier/exceptions.clif` | `166b7a15fafe491e2f75436d42a7c18bb48b57fc8d29ef2010df19615876045c` | kept | |
| `cranelift/filetests/filetests/verifier/globals.clif` | `crates/rtc-cranelift/tests/filetests/verifier/globals.clif` | `f08e8568d6d42cd415bce0856ea2471daad3fcdf9ad2f6d1b6346844c4188907` | kept | |
| `cranelift/filetests/filetests/verifier/interrupt-poll.clif` | `crates/rtc-cranelift/tests/filetests/verifier/interrupt-poll.clif` | `7a8e5632b10735495c207e72150fb94e00551b5dd88a67c1b10c9af84c0aed45` | kept | |
| `cranelift/filetests/filetests/verifier/jump_table.clif` | `crates/rtc-cranelift/tests/filetests/verifier/jump_table.clif` | `0b3f644bdcc48e0a249d3235aca9fcd1a574e287289828b0899a9b8c147620d5` | kept | |
| `cranelift/filetests/filetests/verifier/memory.clif` | `crates/rtc-cranelift/tests/filetests/verifier/memory.clif` | `a5d57e7a60d22620670568e172f6ffe32e09d9204d09cce514093db780da8f84` | kept | |
| `cranelift/filetests/filetests/verifier/patchable-call.clif` | `crates/rtc-cranelift/tests/filetests/verifier/patchable-call.clif` | `6922511b3585ac861bd294a162f6ce64bdd688d1b62a080f009fb332ca1ba6a3` | kept | |
| `cranelift/filetests/filetests/verifier/preserve-all-abi.clif` | `crates/rtc-cranelift/tests/filetests/verifier/preserve-all-abi.clif` | `87fad883d2d7b0ec118c2ba795f3d5f6e15e8714c24bf7ef6e321dcfd82fe9e0` | kept | |
| `cranelift/filetests/filetests/verifier/preserve-all-probestack-inline.clif` | `crates/rtc-cranelift/tests/filetests/verifier/preserve-all-probestack-inline.clif` | `87104e6e21294e644861bef21a902cc1b0e0c013b780c5a6300425917354deec` | kept | |
| `cranelift/filetests/filetests/verifier/preserve-all-probestack-outline.clif` | `crates/rtc-cranelift/tests/filetests/verifier/preserve-all-probestack-outline.clif` | `91770a49616aeb61b0fa8d49c0be8e2b6bb5aacbbd50f2abfe68d2334b4e37ec` | kept | |
| `cranelift/filetests/filetests/verifier/read-only-store.clif` | `crates/rtc-cranelift/tests/filetests/verifier/read-only-store.clif` | `aef0fc07762efd041623d4f382001300e24139ed1701241839a9a5c9c9a53db0` | kept | |
| `cranelift/filetests/filetests/verifier/return-call.clif` | `crates/rtc-cranelift/tests/filetests/verifier/return-call.clif` | `8cca54a7ecca72da0630fa3cc108c465d57e3118896f12fd4160876b688a6786` | kept | |
| `cranelift/filetests/filetests/verifier/scalar-to-vector.clif` | `crates/rtc-cranelift/tests/filetests/verifier/scalar-to-vector.clif` | `e6e4de2cfca03ee1b9449b2e41641398706ac8d2dd6f846fd69f83e0a52fddc6` | kept | |
| `cranelift/filetests/filetests/verifier/simd-lane-index.clif` | `crates/rtc-cranelift/tests/filetests/verifier/simd-lane-index.clif` | `921bdea359e9bac64e3704732a24c00db160d041f169fbdf80e537ce306daa28` | kept | |
| `cranelift/filetests/filetests/verifier/stack-limit-handler.clif` | `crates/rtc-cranelift/tests/filetests/verifier/stack-limit-handler.clif` | `c4cd7219c487c58b18049e152c718e90ed7034afb8f35ae35c1696fb7b0cf639` | kept | |
| `cranelift/filetests/filetests/verifier/tail-sarg.clif` | `crates/rtc-cranelift/tests/filetests/verifier/tail-sarg.clif` | `6a00e87419c531a5b816f8f33b7b4c1fd076447afc52300adea025f49bb3ca8b` | kept | |
| `cranelift/filetests/filetests/verifier/type_check.clif` | `crates/rtc-cranelift/tests/filetests/verifier/type_check.clif` | `d18fe0634c6e1c96450217e246c18aed6e50219e34ae9b5cc689690fd2983584` | kept | |
| `cranelift/filetests/filetests/verifier/undeclared_vmctx.clif` | `crates/rtc-cranelift/tests/filetests/verifier/undeclared_vmctx.clif` | `85e1b43785a12b474ddeeb9db046d06049d24f5ede9786ee07328c984722de6d` | kept | |
| `cranelift/filetests/filetests/verifier/unreachable_code.clif` | `crates/rtc-cranelift/tests/filetests/verifier/unreachable_code.clif` | `24ff448525c49b068f4707aca50242b2935e124b3efd360fcc45d15eb830d4c4` | kept | |
| `cranelift/filetests/filetests/verifier/volatile.clif` | `crates/rtc-cranelift/tests/filetests/verifier/volatile.clif` | `0f7963b4be4bd21b45f8860465c45cca8d33373523355760d8f6258d4216173f` | kept | |
| `cranelift/object/tests/basic.rs` | `crates/rtc-cranelift/tests/object.rs` | `bd2fbbd9981c226e1c87e16d9204755cf3a39b7f8a7ada61c8003760f7d4c5c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; reads the files with `tests/elf` in place of `object` and `gimli`; without the Mach-O and COFF cases, with a test that both are refused and one of the language-specific data |
| `cranelift/reader/src/error.rs` | `crates/rtc-cranelift/tests/reader/error.rs` | `9abfb3e409f97d23442e0b606a1d3d070a1d1e68660056d5d4503c1dc1393b63` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/reader/src/isaspec.rs` | `crates/rtc-cranelift/tests/reader/isaspec.rs` | `78eba596037a2034c86b5555d85de1f114f31f7e35a410f1e6dd70a1eff0fc57` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/reader/src/lexer.rs` | `crates/rtc-cranelift/tests/reader/lexer.rs` | `08c0e5febb0ce984e2ff90432d88162e418d9840488636758f76ef8bd6983874` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/reader/src/lib.rs` | `crates/rtc-cranelift/tests/reader/mod.rs` | `cbb29bc7bfa0543338c9198decdc5a59eaa089178379abd119ad9d3d2a69d35f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; only what `tests/filetests.rs` uses |
| `cranelift/reader/src/parser.rs` | `crates/rtc-cranelift/tests/reader/parser.rs` | `f927d82b23308838ecaed7c163a5a1ed9c0ce6d8d87112c3275a133696d6058c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; targets that rt does not have are left out of a test; `Vec` in place of `smallvec` |
| `cranelift/reader/src/run_command.rs` | `crates/rtc-cranelift/tests/reader/run_command.rs` | `deec3a0beac843da58e62685ccb8a404c3db33771eb65b2cf752ddd9e38620a8` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/reader/src/sourcemap.rs` | `crates/rtc-cranelift/tests/reader/sourcemap.rs` | `2671d4278e0f3dabf1e26059a591de0b6f873210fcbab00e6e0fc8b63497531f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/reader/src/testcommand.rs` | `crates/rtc-cranelift/tests/reader/testcommand.rs` | `982eeffae94331cd6b44435402a18d7b9aa20029298f2a9ed28f658f8c6a79e8` | kept | |
| `cranelift/reader/src/testfile.rs` | `crates/rtc-cranelift/tests/reader/testfile.rs` | `659216cfc02fd017ef58ea11a90103c821ddaf183b2a4a7b347bd4e91cc9fac1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |

### `crates/rtc-cranelift-gen` from `the generators of cranelift` at `78604e5c`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rtc-cranelift-gen/Cargo.toml` | — | new | |
| `LICENSE` | `crates/rtc-cranelift-gen/LICENSE` | `268872b9816f90fd8e85db5a28d33f8150ebb8dd016653fb39ef1f94f2686bc5` | kept | |
| — | `crates/rtc-cranelift-gen/NOTICE` | — | new | |
| — | `crates/rtc-cranelift-gen/rustfmt.toml` | — | new | |
| `cranelift/assembler-x64/meta/src/dsl.rs` | `crates/rtc-cranelift-gen/src/assembler/dsl.rs` | `a834cc06ecb17032e4664fff1d4b6b89ed84455344c88cf10b13169f0e02ea4a` | kept | |
| `cranelift/assembler-x64/meta/src/dsl/custom.rs` | `crates/rtc-cranelift-gen/src/assembler/dsl/custom.rs` | `65c32897d31d0eddeef87a0338b93a0751ebb456387c96710dfe0db151663df7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/dsl/encoding.rs` | `crates/rtc-cranelift-gen/src/assembler/dsl/encoding.rs` | `8badc5b828113c8477a1d5f8386d515ce9dc50031b7b6bbcd64ce4fbec18b177` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/dsl/features.rs` | `crates/rtc-cranelift-gen/src/assembler/dsl/features.rs` | `ec9f344b0f0de3755745609d6b177c08fa2842dd78ef47559577f43f579cd336` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/dsl/format.rs` | `crates/rtc-cranelift-gen/src/assembler/dsl/format.rs` | `e3d6b544d4c41dde1589697614b826022ef2bb71e10f96d2d5c61de00db234b7` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/generate.rs` | `crates/rtc-cranelift-gen/src/assembler/generate.rs` | `a156b945aa5b7892d57a3b8430261c4d4ed00f357054b314d95fc16b1ed6612f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/generate/features.rs` | `crates/rtc-cranelift-gen/src/assembler/generate/features.rs` | `3f7c02286d1ab0f6e6137ea40e193cbd5e235644be42e2e3a0371058016b36b1` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/generate/format.rs` | `crates/rtc-cranelift-gen/src/assembler/generate/format.rs` | `cd90befc8365af0e1f2eb8e6c2b6cbd95c286f1807b970f0051ae2e717344b46` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/generate/inst.rs` | `crates/rtc-cranelift-gen/src/assembler/generate/inst.rs` | `c359acd430ba81dfaaf791e51fb5ace8723db833d1b17ed63058f7922f68a69c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/generate/operand.rs` | `crates/rtc-cranelift-gen/src/assembler/generate/operand.rs` | `dc70907b8634c702d8aaffc39ca97e7dba0152811137080f0bb8adcdf315c391` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions.rs` | `0364dc0d0e960631ef219dd7c7815797fda931d1d715928ae221392637751fad` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/abs.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/abs.rs` | `c30375dadfa350b2cd47738b77b7243a9275deb015347988234f66e0cc9c350e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/add.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/add.rs` | `7187dab1f3e1fc2ae734e8c12be4ea1c3d349b65ddfaeaebafce313a77cec002` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/align.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/align.rs` | `a32544a7e054488bb7e6b04d3378e2f348f4b08457dd2c6f44fa279235caa234` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/and.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/and.rs` | `b70b34592a1158972cc2b73f7332d202bc7798bb319055ff957ed428582e1373` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/atomic.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/atomic.rs` | `c4a5a243745b2ece2ada0364147179cdc92c07513ac2ce576b7fed6eb2abbda5` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/avg.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/avg.rs` | `ba659c375442cb02c334d4913f143a82b019e941f10bc4a2926254b56dcb7f76` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/bitmanip.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/bitmanip.rs` | `6184019978ba7058317a2efecccc1056571a77f7440a5797a1f42f373151d259` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/cmov.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/cmov.rs` | `384c3f43b5a20c3d6ebb125bab8d56ee3317cb261420b2b3819325376934b68c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/cmp.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/cmp.rs` | `17a6a0f415680b2f1d9c9bfbc96487684687536bfa2fb2516b0e983f34bbdcfe` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/cvt.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/cvt.rs` | `aa9cb5f94532f01ac27de2f94ed47c73756f3330d63465a93c289290c37c86c5` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/div.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/div.rs` | `665d9bb56a6db80a8ffaf8a8d4e4e23f477f604ee2db8ab2c6b98a325e80cd0b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/fma.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/fma.rs` | `0bf074ae48dd7f7d993c5f15be92d653550ca70302fb63f0f985f2037b9e02f9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/jmp.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/jmp.rs` | `c2d56952c9fec1635ac42eb2ea785e65eb2ac1ae683f22664ff51ec28f0c718c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/lanes.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/lanes.rs` | `41e87ca0aa751c95a8bc2bd0be49f7f1132a7fcb75a712270d31e78eaa49ea24` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/max.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/max.rs` | `82dc08e51491dd6df52987bdee5cc3d9b357724d9d0117690febfd47fd2b95df` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/min.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/min.rs` | `6b49cc4bb8d35bce802acad66f0ce232222e8bc7205c6dd0031e683857b33f84` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/misc.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/misc.rs` | `7dc4a7a30c4d27e01aeaf1bfcdcc5e02dc05ce846018380278b80d10fcaa5f5f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/mov.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/mov.rs` | `09802068ac9974e653bceff00efc72ff425d768108025f8a6d4916825c8b63c3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/mul.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/mul.rs` | `6bfb4994cd46096975e3a27519abb6a84841b329104ca4546291e66da6af43b3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/neg.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/neg.rs` | `2d56cb1ed3fd314ab0fe4b9bfebc47b3fab02918ef37a0386ba79814f741752b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/nop.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/nop.rs` | `34537a1786d36bc99e1d702c56ec96814ef0d79bdaf1d88abfaf110cea6d03c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/or.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/or.rs` | `0c52fb6396a614e51df2b9686ca99f8000281b850a3dc1b391f9e3895b61a9ec` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/pack.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/pack.rs` | `882a7ff3337f6e8cf85c6adfba8a2cc194a86ad4c0a5ca10efa3a4ebce33e0ae` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/pma.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/pma.rs` | `5ed2d035f170ccd430c5f87c470f4ca2d47fb00dc8a6824d4412fdf36c8a87fc` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/recip.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/recip.rs` | `491fb55ff55795107883651eaa315a3911b94d5bf718ec38a69245340c885b18` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/round.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/round.rs` | `f3f42d10165921947b3ce864ebbcd9f605717e55e1958009c0cc38cc8ec55aba` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/setcc.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/setcc.rs` | `e6c57b7577303e855a1424798a12be7681d10e7dc0a02ff1c670a75ad7ddae89` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/shift.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/shift.rs` | `3fe952e9ccc79be720aac038ae0dcfdaa2469646a8a813daece4831fb1718715` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/sqrt.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/sqrt.rs` | `9e08ef8921f582f2f8960e20e9d1cab1bdba7150c8b9db0995ae65e8713b3e73` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/stack.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/stack.rs` | `d14df680055cfac61354ce7a3d9ed6eb159c6b418fa21fb85bd4a9a29ce95f1f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/sub.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/sub.rs` | `7741954ad2c80e0151f6aa70463c4ca87abd9b6e9d4f28062e0fd885db372b8a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/unpack.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/unpack.rs` | `667d92ac9d65cc721e2d0e63e0b64e6e953ed80bafc5da6eec1b3cf2aa7509b9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/instructions/xor.rs` | `crates/rtc-cranelift-gen/src/assembler/instructions/xor.rs` | `61b540332108480cc9933827c14ae71872d78a86bde44ad3e07c5acfc429d162` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/assembler-x64/meta/src/lib.rs` | `crates/rtc-cranelift-gen/src/assembler/mod.rs` | `9fa604c68eee1bd56e3166462fa564529cba8f2203e66c438000101f74ee1519` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| — | `crates/rtc-cranelift-gen/src/build.rs` | — | new | |
| `cranelift/isle/isle/src/ast.rs` | `crates/rtc-cranelift-gen/src/isle/ast.rs` | `6a8150e291f039e04036652058e6c4f4a75fe3c78572da1eba8847dd78f0056b` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/codegen.rs` | `crates/rtc-cranelift-gen/src/isle/codegen.rs` | `32fb05713413e9b4635229e22396e40bdbdf1e6f7e0f0c3029a35f53f431ae2c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the lint pragmas of the generated files |
| `cranelift/isle/isle/src/compile.rs` | `crates/rtc-cranelift-gen/src/isle/compile.rs` | `e02a3c04a13b4ba617e45513da739b7d76759bf6e2b47dfde67e4adb42e8578d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/disjointsets.rs` | `crates/rtc-cranelift-gen/src/isle/disjointsets.rs` | `19edc692db8f67fad6ee001db857b0e9875d5b6e0ad32f4c00fc346db14efa74` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/error.rs` | `crates/rtc-cranelift-gen/src/isle/error.rs` | `e86e32693ac5ab7941ca83ae438ca4c27b27b0101709d0a17eaf5fef26d23edc` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/files.rs` | `crates/rtc-cranelift-gen/src/isle/files.rs` | `d8422f50b20628b46e413084a3d85e461f29d38010252b7b1eb6377e6b3a8fb3` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/lexer.rs` | `crates/rtc-cranelift-gen/src/isle/lexer.rs` | `b962d074b8184839c7bc4466b50d1bfdd25871552daf97b7ca34803f7810e7f5` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/lib.rs` | `crates/rtc-cranelift-gen/src/isle/mod.rs` | `b7ade3dd282223755ca241d2f934c27611ac2813400dfc96f2d432620e35161f` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/overlap.rs` | `crates/rtc-cranelift-gen/src/isle/overlap.rs` | `2f31b063fd75f91136b1f6ce12635f42a13460fb81b7af8e655bbcebfb36f3b9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/parser.rs` | `crates/rtc-cranelift-gen/src/isle/parser.rs` | `59bcc6622ac9ad90bb92a2cfdcdd2601e41e973a09147b6784c070f73fcff714` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/recursion.rs` | `crates/rtc-cranelift-gen/src/isle/recursion.rs` | `e24cf42a4052236112f39cdf5ce0bf73610ed73494fb31606dec7848db465d63` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/sema.rs` | `crates/rtc-cranelift-gen/src/isle/sema.rs` | `d2a10188fe0d52044b5ddec85227263de3ce9c0990c85e9627bda3c5fdd9e963` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/serialize.rs` | `crates/rtc-cranelift-gen/src/isle/serialize.rs` | `193c96e6bb70c3a44e547f2dc8af746bd7570ab4e4ee26af55b41ce34787a6f9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/src/stablemapset.rs` | `crates/rtc-cranelift-gen/src/isle/stablemapset.rs` | `7e6910166d40ad2e0c651a28a750240c085fcde1148e58527394ff739061e259` | kept | |
| `cranelift/isle/isle/src/trie_again.rs` | `crates/rtc-cranelift-gen/src/isle/trie_again.rs` | `325187796de380120d1854075112d893f70e7da865935a4f5ed2345bce3e6162` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| — | `crates/rtc-cranelift-gen/src/lib.rs` | — | new | |
| `cranelift/codegen/meta/src/cdsl/formats.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/formats.rs` | `ecdc77053d8add764a59aead959f0b396f2708c2d4917895cca9112dd93047dd` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/cdsl/instructions.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/instructions.rs` | `3b20e85f678864ef2b30e5b0de90ed2d0162dbc96be40d3ae966721fd6797007` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/cdsl/isa.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/isa.rs` | `fbb5848baea534584ec113fab8d13015b80b125392e86cad0c91e14f746c038c` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/cdsl/mod.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/mod.rs` | `d66c8cdbf3d0a86e394711102e7a4c298c68d0f5e3ed1dc7bf25c4fc800f1968` | kept | |
| `cranelift/codegen/meta/src/cdsl/operands.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/operands.rs` | `8cf5c33f8ea45e73b83cc686a93686e86e9cc3cc1dcdeec879d685e0fb33a5e2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/cdsl/settings.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/settings.rs` | `37bd1c4a96ccaa05c360706af2b850cf03a8eb1881d15f33aada42dee5f29c78` | kept | |
| `cranelift/codegen/meta/src/cdsl/types.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/types.rs` | `329022643504529b0e401fe6afee031da224f213f34ae24e43fbe5056fbd35cf` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/cdsl/typevar.rs` | `crates/rtc-cranelift-gen/src/meta/cdsl/typevar.rs` | `53eca77c29d0eb98e4cb132276d1974b49c08b3fa96d5ee811490855d441f1f0` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/constant_hash.rs` | `crates/rtc-cranelift-gen/src/meta/constant_hash.rs` | `7f21c124e58286bf5239bba064c3f1bdd76ba95f27c2f6c82ffff1ec54f46274` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/gen_asm.rs` | `crates/rtc-cranelift-gen/src/meta/gen_asm.rs` | `31d20ec9195307b6a45e7b63032b2f8f086db1c2029e8e7d4d5c900d2c4efde9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/gen_inst.rs` | `crates/rtc-cranelift-gen/src/meta/gen_inst.rs` | `d4d87de32eca480efa813942b6f17011334163ca4a924ae1c9c2b63fc635f891` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the deprecated `_imm` builders |
| `cranelift/codegen/meta/src/gen_isle.rs` | `crates/rtc-cranelift-gen/src/meta/gen_isle.rs` | `4d7df4adf0d94f9d6054c0fc32cce8a0cdac4ecbaee00dea56d3b809de9eed9d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/gen_settings.rs` | `crates/rtc-cranelift-gen/src/meta/gen_settings.rs` | `10f260de2397557abbc00fda70e0a5730146824594b991273fbce0d3255e69b6` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/gen_types.rs` | `crates/rtc-cranelift-gen/src/meta/gen_types.rs` | `542361753be641febafe48501ea3c36c331a538e636a20fc0af6ba01f375e53a` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/isa/arm64.rs` | `crates/rtc-cranelift-gen/src/meta/isa/arm64.rs` | `d1c946100b288f081d4410e868b6e19801febd8277964b12b795cdca07f85d2d` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/isa/mod.rs` | `crates/rtc-cranelift-gen/src/meta/isa/mod.rs` | `e6e09b62a6fcf65f428debbcd9e9ff568c799cfb9b9d0053921912ca697cc037` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/isa/x86.rs` | `crates/rtc-cranelift-gen/src/meta/isa/x86.rs` | `8982f191a5465b812798b4aaa73fa4a94086040a01415419219543a0590af6c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/isle.rs` | `crates/rtc-cranelift-gen/src/meta/isle.rs` | `ac3f4601cd7c4443aef1f66f3d3a9a9258676e0361cb246a9232c7e87e143c29` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/lib.rs` | `crates/rtc-cranelift-gen/src/meta/mod.rs` | `f722b3c63e243b4354d298d4c849abc5d2baa8fcdc0cc8fb9d6612be30daab71` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/entities.rs` | `crates/rtc-cranelift-gen/src/meta/shared/entities.rs` | `e34bd7307db1af1995486295de8ec0b995059336740d0470cf8a1093fed6e333` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/formats.rs` | `crates/rtc-cranelift-gen/src/meta/shared/formats.rs` | `2628b7ff703f2f3a1c07763785ea3d53a121f70170a5f823bb22d1964e75f37e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/immediates.rs` | `crates/rtc-cranelift-gen/src/meta/shared/immediates.rs` | `ece3a5dccd356e0439004f972048f6580ea2e597d9815086b354eb95fa17a5c9` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/instructions.rs` | `crates/rtc-cranelift-gen/src/meta/shared/instructions.rs` | `dc828d2d7ff4e4a627757e704ef36a8a50b1b3beed4636d36b96a8be04c47279` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/mod.rs` | `crates/rtc-cranelift-gen/src/meta/shared/mod.rs` | `9bcbec640951baa85b2db0c69d4f4e65d4d4ffb49c75d5f34c01c6520030ec80` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/codegen/meta/src/shared/settings.rs` | `crates/rtc-cranelift-gen/src/meta/shared/settings.rs` | `469a40c6f9532be178b083e96bd5ed5397ba526fab025ddd94d604316dbc9a4e` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml; without the setting of the fast register allocator |
| `cranelift/codegen/meta/src/shared/types.rs` | `crates/rtc-cranelift-gen/src/meta/shared/types.rs` | `796326a9b00368c8d7dd0b49ac1e30d2d71c78d8444a3265b4a7ca68c50322bc` | kept | |
| `cranelift/codegen/meta/src/unique_table.rs` | `crates/rtc-cranelift-gen/src/meta/unique_table.rs` | `4439f54d3c7a3d9cc92c85e0565aa17e00817527563bbcc8b9c59b5cb013e4b0` | kept | |
| `cranelift/codegen/shared/src/constant_hash.rs` | `crates/rtc-cranelift-gen/src/shared/constant_hash.rs` | `4dc1a4e6f31a2f25d41fc7ee4ed2ae94563a090cdc77d7bbd972aa4098bd4f01` | kept | |
| `cranelift/codegen/shared/src/constants.rs` | `crates/rtc-cranelift-gen/src/shared/constants.rs` | `930ecd722ef9cef5e3a807bcab310034b1b6d17e6153e5c69a53858865b11c51` | kept | |
| `cranelift/codegen/shared/src/lib.rs` | `crates/rtc-cranelift-gen/src/shared/mod.rs` | `e7f0d70eca453c35d6c81bab81e7b0e43f84bdc6e29b1486a73c636be95d3e85` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/srcgen/src/error.rs` | `crates/rtc-cranelift-gen/src/srcgen/error.rs` | `0851718204fd03bf1dc058e5195f1a5636b2b0cfa820a1bd75f11a930123f483` | kept | |
| `cranelift/srcgen/src/lib.rs` | `crates/rtc-cranelift-gen/src/srcgen/mod.rs` | `33f50504cc0dd256454ce40cd2bbab517b7d7eb09c42b19126c602de4a3e3841` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| — | `crates/rtc-cranelift-gen/tests/isle.rs` | — | new | |
| `cranelift/isle/isle/isle_examples/fail/bad_converters.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/bad_converters.isle` | `3c439432aca313302fc0bd360b48b3e0229074b7e630e8099a6f01ff7966f913` | kept | |
| `cranelift/isle/isle/isle_examples/fail/bound_var_type_mismatch.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/bound_var_type_mismatch.isle` | `4e00cd7b3ba3742af45cd91e6fd76099a20514d80771de8fd897c700867790ef` | kept | |
| `cranelift/isle/isle/isle_examples/fail/converter_extractor_constructor.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/converter_extractor_constructor.isle` | `9603f8e41be92f30b0f2a513e4ad788b53423c61d5391ffba86d45163f36345a` | kept | |
| `cranelift/isle/isle/isle_examples/fail/error1.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/error1.isle` | `05adc60252fa1c1870746c7eb8327ee6efe3b70bb7eb6c7bbdd7464c04f190e8` | kept | |
| `cranelift/isle/isle/isle_examples/fail/extra_parens.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/extra_parens.isle` | `b284bbc5fb0c26ceb6dbb2424e432427086ceec1c3d77fb3f9d84b0e33fc1635` | kept | |
| `cranelift/isle/isle/isle_examples/fail/impure_expression.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/impure_expression.isle` | `3d982a78a5a87107c14722b13d4bb7c7d327dcffa953f5601afa5c346eaeab09` | kept | |
| `cranelift/isle/isle/isle_examples/fail/impure_rhs.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/impure_rhs.isle` | `5c4a4221f80defaa02cdf9c3341ea50f6390d472c7463fc0e7ce86d76069cbf5` | kept | |
| `cranelift/isle/isle/isle_examples/fail/multi_internal_etor.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/multi_internal_etor.isle` | `1caab7220f9835b1fa655ddb187cbdc41900c2468c6854f03dbd486fc4802c4d` | kept | |
| `cranelift/isle/isle/isle_examples/fail/multi_prio.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/multi_prio.isle` | `2b6a71531965d265f093117d45e489b3f7d8427906c0c9b66cd30bc4258bb029` | kept | |
| `cranelift/isle/isle/isle_examples/fail/recursion_cycle.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/recursion_cycle.isle` | `f4138229d83c9624250ee4d4df7c91420251899a8158f1c967ca22c4156e5eed` | kept | |
| `cranelift/isle/isle/isle_examples/fail/recursion_direct.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/fail/recursion_direct.isle` | `d8d2024f9e9c7637aa493b5b88a55eddf4c87aa0b56e44202bddf5f0a6190096` | kept | |
| `cranelift/isle/isle/isle_examples/link/borrows.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/borrows.isle` | `637fca161923fb2b72374ff50a793f194b96596b5a41c45edbd8893b6ca9cdc4` | kept | |
| `cranelift/isle/isle/isle_examples/link/borrows_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/borrows_main.rs` | `7bec755eb43dba1314448fe33dbd9f062e3a5654dd7ae36a8781754d28fe4b39` | kept | |
| `cranelift/isle/isle/isle_examples/link/convert_partial_borrows.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/convert_partial_borrows.isle` | `4d6e5e6436bd9c6637f89ea892700050531170e235095c548070755286462955` | kept | |
| `cranelift/isle/isle/isle_examples/link/convert_partial_borrows_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/convert_partial_borrows_main.rs` | `de89794ed420f25f1bba040f01183b0bda77530c29bd7562cdc0c1f065e3d22f` | kept | |
| `cranelift/isle/isle/isle_examples/link/iflets.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/iflets.isle` | `af1957fa1441f42d1138cacfe02207e4043f9092abc37f4a6aad74a433d26807` | kept | |
| `cranelift/isle/isle/isle_examples/link/iflets_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/iflets_main.rs` | `185407f891fb212636efbd38d35e220d4d529904510b3534fa331a607584dd45` | kept | |
| `cranelift/isle/isle/isle_examples/link/multi_constructor.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/multi_constructor.isle` | `eea23428b90cc8b7c13883507ee536dd31d368705c5ec5e633aa1c60db6c9aec` | kept | |
| `cranelift/isle/isle/isle_examples/link/multi_constructor_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/multi_constructor_main.rs` | `60c7a96b1a6fb79831858fc77e44f35a23067fb36e7b0430324f34dce3e531a9` | kept | |
| `cranelift/isle/isle/isle_examples/link/multi_extractor.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/multi_extractor.isle` | `af1153aa6b7e5227e632888d3868873d1566cc78aaeb6de6866f59997f56e968` | kept | |
| `cranelift/isle/isle/isle_examples/link/multi_extractor_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/multi_extractor_main.rs` | `0f2da7ac681a0ad5ea0c4c84ac7882e146ec573b141f873630b981adad99afe7` | kept | |
| `cranelift/isle/isle/isle_examples/link/test.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/link/test.isle` | `3af6322bb18006931890fe975fa6f320fcc6760c329a66a3ed3ab6b88d6831c9` | kept | |
| `cranelift/isle/isle/isle_examples/link/test_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/link/test_main.rs` | `a8b3b086f28778e400f92dce26b743b841035e56ed472b2099a66d26a950869f` | kept | |
| `cranelift/isle/isle/isle_examples/pass/bound_var.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/bound_var.isle` | `5e77e2a0132c379a5dc830bdc45efa84164cbc64df4bce06cd7125e4ec838335` | kept | |
| `cranelift/isle/isle/isle_examples/pass/construct_and_extract.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/construct_and_extract.isle` | `42b631c41bfb5a2f877b42a8622f1b38e58707a8ea97ad898f7af5be1b362f9d` | kept | |
| `cranelift/isle/isle/isle_examples/pass/conversions.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/conversions.isle` | `a5705dce60a8bf6b36fd0c85f7e2a8bb064515279e8745d02bdc63b80fa49dfb` | kept | |
| `cranelift/isle/isle/isle_examples/pass/conversions_extern.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/conversions_extern.isle` | `24ca717c100bf477efad53c5adb207f88bf33e7c0ea07ec4d485cb86b8da996b` | kept | |
| `cranelift/isle/isle/isle_examples/pass/let.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/let.isle` | `0f93fb307eaa4b6cfb46ac1b2393c0444b88969aecfd25a445befe47871ac55f` | kept | |
| `cranelift/isle/isle/isle_examples/pass/nodebug.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/nodebug.isle` | `16e58d125a37fe001c03136a70c5270d2b90a719ee266a39705aaabb2aadf174` | kept | |
| `cranelift/isle/isle/isle_examples/pass/prio_trie_bug.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/prio_trie_bug.isle` | `e10dd903d29310345b7616590febb8f406e573e546ca81e4f2dfded8af162595` | kept | |
| `cranelift/isle/isle/isle_examples/pass/recursion.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/recursion.isle` | `77f1692fbc5dafda5d255e2624f04c651c6156386b547dcec4553bc2fa8769a6` | kept | |
| `cranelift/isle/isle/isle_examples/pass/struct.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/struct.isle` | `ad12f323c01775283a4700740a560fec0c62e3bcbd1ae2fad3bb29d3d52c06fc` | kept | |
| `cranelift/isle/isle/isle_examples/pass/test2.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/test2.isle` | `96080c11a75bb3c978e96846b769a6c46e589404e0b1e97905c34bebfa0e872e` | kept | |
| `cranelift/isle/isle/isle_examples/pass/test3.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/test3.isle` | `9d88a45c122e18c5ea5eef6848c1d923f899dffcb2a7b27b595d06a23f588294` | kept | |
| `cranelift/isle/isle/isle_examples/pass/test4.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/test4.isle` | `9f20d22173346a6ff65033089780b0fc8c966e8f2834ae7d5d028f8025a39c62` | kept | |
| `cranelift/isle/isle/isle_examples/pass/tutorial.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/tutorial.isle` | `79169d350cbb62e00af4cb3dd64c7d7e0a277c1e57236f0b8a2d26d7ce710d0c` | kept | |
| `cranelift/isle/isle/isle_examples/pass/veri_spec.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/pass/veri_spec.isle` | `6631bbab8b2a144aa7e7611bc0ffd0ab3359b19a0795d2a8d387fd1137df5ed5` | kept | |
| `cranelift/isle/isle/isle_examples/run/iconst.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/run/iconst.isle` | `adbad0f88ac2a5242c48fae313c9c71f7b70733951bbce1cbb12ec6cb03e87fd` | kept | |
| `cranelift/isle/isle/isle_examples/run/iconst_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/run/iconst_main.rs` | `7a3a4fd0ed9f6a497899431ab93bca5bccd288b8a56c830879d6a9807a0a9dbe` | kept | |
| `cranelift/isle/isle/isle_examples/run/let_shadowing.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/run/let_shadowing.isle` | `ab118b10b14e1e2121255ffe7ba39222a2526b1fbfc8f97701270bd9946d5a64` | kept | |
| `cranelift/isle/isle/isle_examples/run/let_shadowing_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/run/let_shadowing_main.rs` | `6311a626dc7ea82d245340c5b04cb16c307fba1d46be23edbe20475f45523ac2` | kept | |
| `cranelift/isle/isle/isle_examples/run/struct_test.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/run/struct_test.isle` | `528100c15a1d906b42dc2fac2ce18acb38b7094d5f5e9cfd8e83068d66b5a9dd` | kept | |
| `cranelift/isle/isle/isle_examples/run/struct_test_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/run/struct_test_main.rs` | `433bc4adabb197c109596a0c4c25766115cd8d1366848f3562ace9ae9f38daf2` | adapted | features evaluated for x86_64 and aarch64, paths between crates as module paths, `std` in place of `core` and `alloc` crates; attributes that silenced lints moved to the lint table of Cargo.toml |
| `cranelift/isle/isle/isle_examples/run/tuple_variants.isle` | `crates/rtc-cranelift-gen/tests/isle_examples/run/tuple_variants.isle` | `5edf5bbdb0332e1461cc8dafb5626a9fe2aee13bbfb3f8f445f0597e1d7d3049` | kept | |
| `cranelift/isle/isle/isle_examples/run/tuple_variants_main.rs` | `crates/rtc-cranelift-gen/tests/isle_examples/run/tuple_variants_main.rs` | `7a7cca47259925a57c753f356250d5c6511677f2924faacc16c0dc5ed10a75c5` | kept | |

### `crates/rtc-swc` from `SWC` at `da79677`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| — | `crates/rtc-swc/Cargo.toml` | — | new | |
| `LICENSE` | `crates/rtc-swc/LICENSE` | `d96eba1f1881334d50ffc144276dfa98e147a415e7c591ecdfcb81680361dc91` | kept | |
| — | `crates/rtc-swc/NOTICE` | — | new | |
| `clippy.toml` | `crates/rtc-swc/clippy.toml` | `554a7411744263b93d6506dc716046a0ba34c1692924382e980ee265fb877ca8` | adapted | without `msrv`: rt builds with 1.98 |
| `.rustfmt.toml` | `crates/rtc-swc/rustfmt.toml` | `2b558882649bc7bc44991a1d95345d2e3bf31f5d10286174c9bbb8f367eabb27` | adapted | only its options of stable rustfmt |
| — | `crates/rtc-swc/src/ast/bigint.rs` | — | new | |
| `crates/swc_ecma_ast/src/class.rs` | `crates/rtc-swc/src/ast/class.rs` | `14e4ea046b57ee1031f9079b17d7c0d89219d8da7b88c0d8cf69b7b57cb7a9ca` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/src/ast/conversions_test.rs` | — | removed | |
| `crates/swc_ecma_ast/src/decl.rs` | `crates/rtc-swc/src/ast/decl.rs` | `2263c9f6d33195caa1d5a760066971311e7bfd74f3506abbe4442898193a1f6d` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/expr.rs` | `crates/rtc-swc/src/ast/expr.rs` | `00a8f8e977c6160634b3424d8ce2fd4f2fbe25ab2634b695ceee9488c3704945` | adapted | without `unwrap_mut_with` and `unwrap_parens_mut`, which need raw pointers; `as_expr` returns `&Expr` |
| `crates/swc_ecma_ast/src/function.rs` | `crates/rtc-swc/src/ast/function.rs` | `503abb338736e9c0b9878c1076611576b9d71beb4f2317a8c3d27349ecd6b561` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/ident.rs` | `crates/rtc-swc/src/ast/ident.rs` | `88995bada4124b131205fb71e031e97b9289da230fc5706bf4fe1ca425994877` | adapted | reserved words in static lists instead of `phf` and `FxHashSet`; `ID_Start` and `ID_Continue` from `unicode.rs`; without the hygiene marks and `UnsafeId` |
| `crates/swc_ecma_ast/src/jsx.rs` | `crates/rtc-swc/src/ast/jsx.rs` | `b1cd10971dd3ba5628534d627bc4d04b83a13d608d227b6053401de0aaa18b2b` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/list.rs` | `crates/rtc-swc/src/ast/list.rs` | `c322ef871515350c9385a8c429cd66dd2623fd9b2092ff7233eb674bce20643e` | adapted | flags of the crate's `bitflags!` with upper-case names |
| `crates/swc_ecma_ast/src/lit.rs` | `crates/rtc-swc/src/ast/lit.rs` | `c8fb7daad5df5fb385192180d77502b9eb7b181e08a2671b20e5581223c244de` | adapted | `BigIntValue` from `bigint.rs`; without `from_tpl_raw` and the error emitter |
| `crates/swc_ecma_ast/src/macros.rs` | `crates/rtc-swc/src/ast/macros.rs` | `5902ca963a7edfff39427b17a9bda98a4f7af82998657870eede6848fc2df838` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/lib.rs` | `crates/rtc-swc/src/ast/mod.rs` | `50b6a2b3020e3f8cd20cb76dcd617bde807b2837cb01ecc3a227e78dee8098d8` | adapted | without the `Pass` trait, `list` and `source_map`, which serve transforms and the code generator; `BigIntValue` from `bigint.rs` |
| `crates/swc_ecma_ast/src/module.rs` | `crates/rtc-swc/src/ast/module.rs` | `eec33c96ac84f7082f66f6b8e1b6678223e8b348681367fb7cd6c0c58a7ec733` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/module_decl.rs` | `crates/rtc-swc/src/ast/module_decl.rs` | `4cd1c438419374ba28ac784d31779126319b91bef47bb700b79352b3c3a4651e` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/operators.rs` | `crates/rtc-swc/src/ast/operators.rs` | `58497662f100049bcb515b7221b9aeda87e8e4afdc70944ec9d12942f3252cb1` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/pat.rs` | `crates/rtc-swc/src/ast/pat.rs` | `b577381c89913a07bb66b41b3c269702cae3bcfb403ba3a4071982858a921a76` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/prop.rs` | `crates/rtc-swc/src/ast/prop.rs` | `c388bcedc87185c4ed72303904d2bf1e8c43dfec2ccb4237be65485196e27db7` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/source_map.rs` | `crates/rtc-swc/src/ast/source_map.rs` | `8620bfe62b4c3c4cc5f24a4e2565faecd41df7e7e88507ddaf54d1094922af92` | removed | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/stmt.rs` | `crates/rtc-swc/src/ast/stmt.rs` | `dff8204ec552a3a92c899af42ae49be16a757896a865a0e6e1b9ca66e7755b48` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_ast/src/typescript.rs` | `crates/rtc-swc/src/ast/typescript.rs` | `0b706bcabb1ba236800708e9b38c988cdddab94f1ba67ec25f98f51563b6ed8d` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/src/ast/unicode.rs` | — | new | |
| `crates/swc_atoms/src/lib.rs` | `crates/rtc-swc/src/atoms/mod.rs` | `4b6a2db1f0575edf2209b7170f2d6987cb99f7b1027293b945555c12860bee12` | adapted | rewritten without `hstr`, `triomphe`, `once_cell` and `unsafe`: `Atom` over `Arc<str>`, `Wtf8Atom` over an atom or WTF-8 bytes, same names, equality and `Debug` text |
| `crates/hstr/src/wtf8/mod.rs` | `crates/rtc-swc/src/atoms/wtf8/mod.rs` | `8914b694838b01840b748eec680705af79a2a1397b4b2e116c3990e23034fe76` | adapted | only the parts the parser calls, without `unsafe`: `CodePoint`, a byte-backed `Wtf8Buf` that joins a lead and a trail surrogate, the lossy text and the `Debug` text of `Wtf8` |
| `crates/swc_ecma_codegen/src/class.rs` | `crates/rtc-swc/src/codegen/class.rs` | `53e38ba7ed66537158dc2765ba8a8049bc6b879d75a5d5e9cb8f3aeba968fc6a` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/comments.rs` | `crates/rtc-swc/src/codegen/comments.rs` | `c0a8b66be17b926e15f792d1fba8b257e89afb2c39fd125012eaa819eca5f162` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/config.rs` | `crates/rtc-swc/src/codegen/config.rs` | `b4e23a802f19c18c91ef9c195afa4fd7ee41f65d36c5ded81de8f6b7a2b13459` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/decl.rs` | `crates/rtc-swc/src/codegen/decl.rs` | `226e33b519dde1684a8ee311d0f43866407a759ff09c805e9444ee6928cda6bc` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/expr.rs` | `crates/rtc-swc/src/codegen/expr.rs` | `3b8f8c708e5125eef43bb28ba1b6a0ed63ea7fbcef15aeccce2c8a71c10c68c9` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/jsx.rs` | `crates/rtc-swc/src/codegen/jsx.rs` | `ee4c422b83f9b78726206fe43316e15229a095e9e7b7aedb9725dde340a4240c` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/src/codegen/leading_comment_test.rs` | — | removed | |
| `crates/swc_ecma_codegen/src/lit.rs` | `crates/rtc-swc/src/codegen/lit.rs` | `61650f8733699f926a3d5017a5af62d4ab0e6a8712b5633658d0c4d0e83cd78c` | adapted | numbers printed with `rt-jsnum` instead of `dragonbox_ecma`; quotes as `char` instead of `AsciiChar`; string values read as WTF-8 bytes; the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/macros.rs` | `crates/rtc-swc/src/codegen/macros.rs` | `d1334853d8e602c7c4bbb009419693945ab71ae8d3f383a3103354e56b8cb912` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/lib.rs` | `crates/rtc-swc/src/codegen/mod.rs` | `5d15dd8f40ed1947c1006b3dc2b6c69a3c4fcf0f89e2a0c562205fff83f1c383` | adapted | the regular expression of escaped line feeds written as a scan; `CompactString` as `String`; `memchr` as `str::contains`; the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/module_decls.rs` | `crates/rtc-swc/src/codegen/module_decls.rs` | `f1b39de3cf4d4e785bd49bbce218b35fc8c765e94caa66199bce52e366b72dc9` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_utils/src/number.rs` | `crates/rtc-swc/src/codegen/number.rs` | `00ecf6e92e43273bbf216c951006c0b2e123e94ce11f2a0aac2c673807d3017b` | adapted | only the number functions of `swc_ecma_utils::number`, printed with `rt-jsnum` |
| `crates/swc_ecma_codegen/src/object.rs` | `crates/rtc-swc/src/codegen/object.rs` | `bdf1934292ebe901449378e4bf1ae50013568b0bf07777f94fcab2a512b955a5` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/pat.rs` | `crates/rtc-swc/src/codegen/pat.rs` | `d49881f466d3f3eb86de676c9d3051f7b3ff1ff127494ddc661d26741079154e` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/scope_helpers.rs` | `crates/rtc-swc/src/codegen/scope_helpers.rs` | `ebfe914d6e4868d550ed7e96e85ec0adc55cf043bc27db123b0482ea377f7b91` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/stmt.rs` | `crates/rtc-swc/src/codegen/stmt.rs` | `ff86da8e711a8fc69a67fd686dfe1b415122994f63e78b5284c1422c0ab49cbe` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/template.rs` | `crates/rtc-swc/src/codegen/template.rs` | `ef2dcab8aaffa87da190c9a8758b55b036769849f7def5d8d641ef7c29e21db8` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/text_writer.rs` | `crates/rtc-swc/src/codegen/text_writer.rs` | `018fb997c2e8a46ea1799ce8125ae71debbe0ac723f61c3d1204254426f7244c` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/text_writer/basic_impl.rs` | `crates/rtc-swc/src/codegen/text_writer/basic_impl.rs` | `4fe57942174826cbf90bb3532930e01cb3224b6a2449b00c4abe2b1b351d6238` | adapted | a byte scan instead of `memchr2`; the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/text_writer/semicolon.rs` | `crates/rtc-swc/src/codegen/text_writer/semicolon.rs` | `e84cdd8f6c039967d1a9eb234e74d20216b41abffad3160b0f22d8d76c766598` | removed | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/typescript.rs` | `crates/rtc-swc/src/codegen/typescript.rs` | `fea96636858f5e9b91acc90416fc494749062fed529124b963cbba3f90217db8` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/util.rs` | `crates/rtc-swc/src/codegen/util.rs` | `d70c060f5344eaf4b59df4a1591dd2c20dcc581a27e95a10380cc5c6e55264c9` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_codegen/src/util/token_boundaries.rs` | `crates/rtc-swc/src/codegen/util/token_boundaries.rs` | `7eec4597cf6666f18e5b249281f94d3acfae13b2100eca6da58cd894028bb30a` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; `#[node_impl]` written out as `impl Node`; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_common/src/comments.rs` | `crates/rtc-swc/src/common/comments.rs` | `be6626033e1942a784b4e21d6ba1f2ecdd4e3596db1efcfc6ecee517069c9be4` | adapted | the standard `HashMap`; without `serde`, `CommentsExt` and the test-only scoped global |
| `crates/swc_common/src/input.rs` | `crates/rtc-swc/src/common/input.rs` | `cd70373353477b9f6a96e9ad344ad5e6ee65a2daeef1637cfdbc26a17f21a926` | adapted | checked slices; without `From<&SourceFile>`; `as_str` returns the input's lifetime |
| `crates/swc_common/src/lib.rs` | `crates/rtc-swc/src/common/mod.rs` | `19d859ce962325e755a2e2120095179cd61044a0f5d259c4f0ba8d0aa8eda5b7` | adapted | only the modules the AST and the parser use; `FxHashMap` is the standard map |
| `crates/swc_common/src/pos.rs` | `crates/rtc-swc/src/common/pos.rs` | `7d31e6fde9bbcdd2d6365f1fc3ed68987a606245e0b01633c1f5d6decf8db765` | adapted | `BytePos`, `Span`, `SyntaxContext` and `Spanned` from `syntax_pos.rs`, `hygiene.rs` and `pos.rs`, without the globals, the marks and the source map |
| `crates/swc_common/src/source_map.rs` | `crates/rtc-swc/src/common/source_map.rs` | `62430092be3fd63e23d97523f0daf3139886af197062095533494e23a4020353` | adapted | only the files of a compilation and the text of a span, which the code generator uses, with `SourceMapper`, `LineCol` and the byte order mark dropped as SWC drops it |
| `crates/swc_common/src/sync.rs` | `crates/rtc-swc/src/common/sync.rs` | `16f8178d95970fd3255c098f864aa4d93cb6d4888eb84591e4ad73b70f422ca2` | adapted | only `Lrc`, an `Rc` |
| `crates/swc_common/src/util/mod.rs` | `crates/rtc-swc/src/common/util/mod.rs` | `ae5f49e6c24a0c0a0ec3ccd9a5625a44a6cf0dfb98f4e814c4ba33bacfa5be62` | adapted | only `take` |
| `crates/swc_common/src/util/take.rs` | `crates/rtc-swc/src/common/util/take.rs` | `7c9151f2337c84208f37cb61e98ad2309b608ae5955126b046b10d1ab12fbf0f` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/src/lib.rs` | — | new | |
| — | `crates/rtc-swc/src/macros.rs` | — | new | |
| `crates/swc_ecma_parser/src/context.rs` | `crates/rtc-swc/src/parser/context.rs` | `c21be63b22c5629d5daa89e2e90be367d8078695147b29c60a00faab9648af17` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/src/parser/either.rs` | — | new | |
| `crates/swc_ecma_parser/src/error.rs` | `crates/rtc-swc/src/parser/error.rs` | `cb2604cf592ada0081d8eeac05bb91223b4c0ce41ea479a2ca8df5557e60ced0` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/class_and_fn.rs` | `crates/rtc-swc/src/parser/grammar/class_and_fn.rs` | `4b4549f209dc3bd5dcdcb0262d9dcf12d3cfd60bded7633c5d291bb94a5dbaa5` | adapted | the arguments of `make_property` and `parse_class_member_with_is_static` grouped in two structs; a peek at the end of the file avoided (see the fix log) |
| `crates/swc_ecma_parser/src/parser/context.rs` | `crates/rtc-swc/src/parser/grammar/context.rs` | `c0dc1209f342680b0df694a80a0868a13a082a50fdde1f8d93ededf84f823138` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/expr.rs` | `crates/rtc-swc/src/parser/grammar/expr.rs` | `d2a1c3b6cab641f55c6e06dab179fee5593a7b6084254b767d517e8c72cfd1f0` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/ident.rs` | `crates/rtc-swc/src/parser/grammar/ident.rs` | `006f95b9f7fbadba1b05cfb79e7e32f85837e9de9e997b3f627e1cb7ada837a3` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/input.rs` | `crates/rtc-swc/src/parser/grammar/input.rs` | `a60ce05ad69da96c8001dba006aec54b6f156fb5054dcdbae56f8a3cba62f4a1` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/jsx.rs` | `crates/rtc-swc/src/parser/grammar/jsx.rs` | `b52de3d6aea6c64793461ca35bbfee68796d8fec292571d6a2a8739bc22ca16b` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/lookahead.rs` | `crates/rtc-swc/src/parser/grammar/lookahead.rs` | `321c89a2b691323106ded5b42ea98b35e6d180ff6d638de40cb605ee74672dbd` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/macros.rs` | `crates/rtc-swc/src/parser/grammar/macros.rs` | `7f0313ba9adea037836a2d0d011af1345927eb11ec81cfccd567a079eea7429c` | adapted | `with_grammar_context!` names the flags in upper case |
| `crates/swc_ecma_parser/src/parser/mod.rs` | `crates/rtc-swc/src/parser/grammar/mod.rs` | `fbf2521e137e1fb35b468f16f76000229e0cf5c20e5dcc242a59d3418eeb3163` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/module_item.rs` | `crates/rtc-swc/src/parser/grammar/module_item.rs` | `861dc71aee033f8e23e776128c3f20fb87d64d670b3184025577e7c189bf0d42` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/object.rs` | `crates/rtc-swc/src/parser/grammar/object.rs` | `5628e6e3b80799560ac61c324c6beb5132a970b68a03274ea55bc58741296938` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/pat.rs` | `crates/rtc-swc/src/parser/grammar/pat.rs` | `4f81e21b55f64a79c0f3257eade33d66546589b4b5e20d78db60178e28f99a15` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/speculation.rs` | `crates/rtc-swc/src/parser/grammar/speculation.rs` | `857e960c893c1bc1f7a3932d2c1b226114152cf12bafb72331dcd8a8944eb6d4` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/state.rs` | `crates/rtc-swc/src/parser/grammar/state.rs` | `543250af95b0a8110bc3e8e41bbda003295234c54877da9833c2314da9d25a30` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/stmt.rs` | `crates/rtc-swc/src/parser/grammar/stmt.rs` | `a36b00f59b496e0d5425b1f3f032797aca3da6e887494e4df7ac6bd291350d3a` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/typescript.rs` | `crates/rtc-swc/src/parser/grammar/typescript.rs` | `6fa8722dc507f269a37cefdda85a54d666b09d81e9f5d16106e6f81afc03ab59` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/typescript/flow.rs` | `crates/rtc-swc/src/parser/grammar/typescript/flow.rs` | `305faf910d6d4302c799029411b35974e3f35ef20351cb3826d056423e743132` | removed | the Flow parser, gone with Flow syntax (006 research R4) |
| `crates/swc_ecma_parser/src/parser/typescript/lookahead.rs` | `crates/rtc-swc/src/parser/grammar/typescript/lookahead.rs` | `917ec726a38d7d037e68cc6879251ded40782df2edf1813d02e91bbc945b5918` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/parser/util.rs` | `crates/rtc-swc/src/parser/grammar/util.rs` | `091a6f7556d80742f9e1c1b211c07a9ad5776ae3c0d6743798cb5a1c89e84861` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/jsx.rs` | `crates/rtc-swc/src/parser/jsx.rs` | `34ea61fac6a2021585bcba4a8e72f74ccfca33301a2556415b8710feed41d87e` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/legacy.rs` | `crates/rtc-swc/src/parser/legacy.rs` | `cfc5c859c455e8d8d157ab1270eb9754391bb31d974a4153ab02d4fcbfc1177b` | removed | a `match` instead of the `phf` map of known identifiers |
| `crates/swc_ecma_parser/src/lexer/char_ext.rs` | `crates/rtc-swc/src/parser/lexer/char_ext.rs` | `1faf54918728a91f04328007a9be99d410b0cde072232619f55837a04db73ab5` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/comments_buffer.rs` | `crates/rtc-swc/src/parser/lexer/comments_buffer.rs` | `a67811f59de745f5ff72c3e4bff32dd15bbe6763d81739823dd9e54f47c83c97` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/mod.rs` | `crates/rtc-swc/src/parser/lexer/mod.rs` | `00cc3cd1d0bcec6804a04e44dbd4f657e00314042a42aaec78a97763cc5c280e` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/number.rs` | `crates/rtc-swc/src/parser/lexer/number.rs` | `ba4f89c71f7bfb14fa519a60c233a89ab67ea7aacb49b59a5fe71fdf64665ae5` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/search.rs` | `crates/rtc-swc/src/parser/lexer/search.rs` | `c8dbbdb78112d377ac35fc0ea8ed95285495da9552eb4769eaec55020ec03d21` | adapted | checked indexes; a `const` loop instead of `seq-macro` |
| `crates/swc_ecma_parser/src/lexer/state.rs` | `crates/rtc-swc/src/parser/lexer/state.rs` | `97821165e3cc05b47dfb933f2c2222f57e75f0631f9b256b8794cd0364ee6fb7` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/table.rs` | `crates/rtc-swc/src/parser/lexer/table.rs` | `5f3d13d2b2d156b5e4690a07e942008ba525e30a73e5220279651b0926eaa0c7` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/token.rs` | `crates/rtc-swc/src/parser/lexer/token.rs` | `093ad47de7422f54ecbcbcf6714a7acaa3fba9da78aa9d7b1be01a81a8eaad32` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lexer/whitespace.rs` | `crates/rtc-swc/src/parser/lexer/whitespace.rs` | `be321ed84a4f2f9265564d49acd0313f055fc0c542b11a588fad36fad63d20a5` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| `crates/swc_ecma_parser/src/lib.rs` | `crates/rtc-swc/src/parser/mod.rs` | `7881d6d2259b34c5eaf9392d6b865041597c64ec1ef3ffcc608aad5e3b137662` | adapted | `with_file_parser` and the `parse_file_as_*` functions take a `StringInput`; the inner module is `grammar`; the example uses the copy |
| `crates/swc_ecma_parser/src/syntax.rs` | `crates/rtc-swc/src/parser/syntax.rs` | `caaa3596f1dccdcc437bfc9a4dbb0d07f87a1abf9aec1685a57d12e6f39d71b0` | adapted | the module paths of the merged crate; SWC's features evaluated with only `typescript` on; derive macros written out; checked code in place of `unsafe`; edition 2024 patterns; clippy findings fixed (006 research R4) |
| — | `crates/rtc-swc/tests/ast_conversions.rs` | — | new | |
| — | `crates/rtc-swc/tests/ast_literal_conversions.rs` | — | new | |
| — | `crates/rtc-swc/tests/codegen_built_trees.rs` | — | new | |
| — | `crates/rtc-swc/tests/codegen_leading_comments.rs` | — | new | |
| — | `crates/rtc-swc/tests/codegen_source_map_scopes.rs` | — | new | |
| — | `crates/rtc-swc/tests/common_comments_store.rs` | — | new | |
| — | `crates/rtc-swc/tests/data/divergences.tsv` | — | new | |
| — | `crates/rtc-swc/tests/data/record.sh` | — | new | |
| — | `crates/rtc-swc/tests/data/reference.tsv` | — | new | |
| — | `crates/rtc-swc/tests/data/rt_record.rs` | — | new | |
| — | `crates/rtc-swc/tests/data/test262.LICENSE` | — | new | |
| — | `crates/rtc-swc/tests/data/typescript.LICENSE` | — | new | |
| — | `crates/rtc-swc/tests/defect_ascii_only_astral.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_escape.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_export_default_from.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_jsx_type_args.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_jsx_unclosed.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_mid_char.rs` | — | new | |
| — | `crates/rtc-swc/tests/defect_negative_literal.rs` | — | new | |
| `crates/swc_ecma_parser/tests/` | `crates/rtc-swc/tests/fixtures/` | `364aa6a60195d1c65491de5d371f4cf52eda0cdc79d3fc2eb2bb3e5402340a49` | kept | the source files of the folders `typescript`, `typescript-errors`, `typescript-recovery`, `tsc`, `jsx`, `js`, `errors`, `span`, `comments` and `binding-pattern` |
| — | `crates/rtc-swc/tests/found/arrow-after-two-items.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/bigint-separator.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/conflict-marker-slash.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/conflict-marker-template.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/000186be78345920.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/000186be78345920.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0003dec66c4945e0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0003dec66c4945e0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00243f44e9787961.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00243f44e9787961.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0026262dcf30de33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0026262dcf30de33.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0065266f1350f93a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0065266f1350f93a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00762750de22a265.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00762750de22a265.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0084370e9132f681.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0084370e9132f681.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00b74b60bff55969.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00b74b60bff55969.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00b9891ffc011c9c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00b9891ffc011c9c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00dbe5f7421d1a7c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00dbe5f7421d1a7c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00dfd131cd05a1ae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00dfd131cd05a1ae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00e11fdb00651c79.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/00e11fdb00651c79.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/012064ac05a9afc6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/012064ac05a9afc6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01400a079e52ad05.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01400a079e52ad05.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/015307d4a888aec9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/015307d4a888aec9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01585dc096c7224d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01585dc096c7224d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/016929236e6a4e84.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/016929236e6a4e84.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/018bc1e48539918d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/018bc1e48539918d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01bcc34fcef251e0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01bcc34fcef251e0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01efd4b29ebbe48b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/01efd4b29ebbe48b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/021fb596db81e6d0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/021fb596db81e6d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0222e20cd718655c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0222e20cd718655c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/022618b1350741c6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/022618b1350741c6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/023451fcf9e0008d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/023451fcf9e0008d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/024bfcd11b729f7f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/024bfcd11b729f7f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0250a5290da1eba4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0250a5290da1eba4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/025e2765e8ced1d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/025e2765e8ced1d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0262b6cfcc7971f6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0262b6cfcc7971f6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0290c0125311a625.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0290c0125311a625.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/029b30ab9c22fd68.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/029b30ab9c22fd68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/029c266d19b492dd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/029c266d19b492dd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02ab8592d643890f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02ab8592d643890f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02d3bddc0d54ff16.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02d3bddc0d54ff16.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02ed9cdb9f102afd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/02ed9cdb9f102afd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0305a71dbb687bbf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0305a71dbb687bbf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/031d5ebb84ea2508.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/031d5ebb84ea2508.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/03221403317fb3a8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/03221403317fb3a8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0328013a6d2c5763.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0328013a6d2c5763.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036a223ac0aca9b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036a223ac0aca9b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036b0a42a3793603.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036b0a42a3793603.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036d2a0da27d1f2b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/036d2a0da27d1f2b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0381b4eb48481a22.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0381b4eb48481a22.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/039378456d6d8f2b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/039378456d6d8f2b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/03adcfb2e38b908a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/03adcfb2e38b908a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/041406a2ff397b55.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/041406a2ff397b55.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/042b033122fba742.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/042b033122fba742.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04691ec224e2b601.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04691ec224e2b601.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/047101214be7e465.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/047101214be7e465.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04871a7f67e34cf1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04871a7f67e34cf1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04b61818181c5916.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04b61818181c5916.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04ba0eca9a500ecf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04ba0eca9a500ecf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04bca8057bbb2ae0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04bca8057bbb2ae0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04c1f9f4d7ef446b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04c1f9f4d7ef446b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04d6517245dfd4f0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04d6517245dfd4f0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04e165646e5c2316.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04e165646e5c2316.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04f145c567524f9f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/04f145c567524f9f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05093382dcb867a7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05093382dcb867a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05151ee3b6c8655a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05151ee3b6c8655a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/052d6a0cc46a11af.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/052d6a0cc46a11af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05687fc2fff90889.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05687fc2fff90889.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05952068220f11c2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05952068220f11c2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05af99c044f2c478.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05af99c044f2c478.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05c68c8f0a17db9f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05c68c8f0a17db9f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05d769f932844d1e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/05d769f932844d1e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06013ba8d0f5ef25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06013ba8d0f5ef25.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0637a9773942f9cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0637a9773942f9cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06603ec046845a8a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06603ec046845a8a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/067e339098054d36.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/067e339098054d36.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/069eb1ce042462d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/069eb1ce042462d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06a1443c8b6d0320.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06a1443c8b6d0320.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06d7542adfc38a52.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06d7542adfc38a52.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06ecc39d68d8da3f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06ecc39d68d8da3f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06f909922b942ef0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/06f909922b942ef0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0720f2dee7400896.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0720f2dee7400896.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/072f7294118cdd74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/072f7294118cdd74.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/073751e8b8515fe6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/073751e8b8515fe6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/075b5b8b385bb75e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/075b5b8b385bb75e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/076c1b62aaf5c1c6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/076c1b62aaf5c1c6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/076d099f5829ae5a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/076d099f5829ae5a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/079f74fe491935f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/079f74fe491935f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07a17f2c946b02af.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07a17f2c946b02af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07d1b8df399a7bbb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07d1b8df399a7bbb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07da56376c7701d0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/07da56376c7701d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08a74c318a3f4c47.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08a74c318a3f4c47.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08c6ac0b7f4f7731.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08c6ac0b7f4f7731.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08d6207caa3019c1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08d6207caa3019c1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08d7a087753b771a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08d7a087753b771a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08e206e98652848e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08e206e98652848e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08fe525e490b870c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/08fe525e490b870c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/090825a7b8deb533.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/090825a7b8deb533.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0919ea58fa5a5b7e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0919ea58fa5a5b7e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0941c7e9073fd135.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0941c7e9073fd135.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/09a96df38e708907.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/09a96df38e708907.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/09fc96082d34c2df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/09fc96082d34c2df.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a30b10f54346d33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a30b10f54346d33.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a449dff12c204f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a449dff12c204f9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a47db6218893167.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a47db6218893167.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a84ccdea059d9e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a84ccdea059d9e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a91a72b5419740f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0a91a72b5419740f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ae257d716d6c12c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ae257d716d6c12c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0afbc7619c02175e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0afbc7619c02175e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b06cb3c39dd9670.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b06cb3c39dd9670.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b58ce4dc37451a2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b58ce4dc37451a2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b81e1976204e1d8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0b81e1976204e1d8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0be035517d24811d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0be035517d24811d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0be09d8990710ef9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0be09d8990710ef9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c024378266b09c0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c024378266b09c0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c059166378dcf4c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c059166378dcf4c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c62a547156430a0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0c62a547156430a0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ca5c162b6f96e68.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ca5c162b6f96e68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0cc5c4181aefd2b7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0cc5c4181aefd2b7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0d0065b500acff8c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0d0065b500acff8c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0d56279e70bd128c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0d56279e70bd128c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0db4c26e47941b7e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0db4c26e47941b7e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ded893a142db1e4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ded893a142db1e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e3f82f19db56195.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e3f82f19db56195.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e5ee1e7a95ce714.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e5ee1e7a95ce714.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e60c24c164467fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e60c24c164467fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e85cdc470c64737.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0e85cdc470c64737.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ea17e29970f3519.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ea17e29970f3519.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ee002c5775180fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0ee002c5775180fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0f02c6bad08d9ff1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/0f02c6bad08d9ff1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1035ee67e157f239.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1035ee67e157f239.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10496847aa3ce17a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10496847aa3ce17a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10abe9a97a4d24b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10abe9a97a4d24b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10bec6a28378091d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10bec6a28378091d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10c002257635d952.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/10c002257635d952.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1112f0af18b114ed.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1112f0af18b114ed.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1121a614fc957eee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1121a614fc957eee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/112677edfd07a574.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/112677edfd07a574.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1161206ecb78f530.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1161206ecb78f530.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11a9bb92259cc9e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11a9bb92259cc9e7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11db90549ed49ac3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11db90549ed49ac3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11f3eadfd56951d0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/11f3eadfd56951d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1230e1e20db8c1d0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1230e1e20db8c1d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/123d11315f239543.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/123d11315f239543.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/124008fbc34b7158.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/124008fbc34b7158.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/126f1edb76c33dc4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/126f1edb76c33dc4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12818bd8878fe34a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12818bd8878fe34a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12c4a4758bc975a0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12c4a4758bc975a0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12ce7df2f9669d3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12ce7df2f9669d3e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12f415399a41a529.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12f415399a41a529.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12fda48cb5f15c76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/12fda48cb5f15c76.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13136822328ad9fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13136822328ad9fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1323559fa6e2c26c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1323559fa6e2c26c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/132b69b4c6342d42.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/132b69b4c6342d42.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13413504fa58339d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13413504fa58339d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/134f0e1aea607ff4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/134f0e1aea607ff4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1357fe1ba77b5ecd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1357fe1ba77b5ecd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13609ba91298eb68.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13609ba91298eb68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1366194e98ea67d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1366194e98ea67d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13727bb5f6f39732.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13727bb5f6f39732.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/138351b5371c5e32.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/138351b5371c5e32.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/138c2823d9aa8f14.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/138c2823d9aa8f14.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13952c2123bfcd8b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13952c2123bfcd8b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13e77d63dbb65797.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/13e77d63dbb65797.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/145d6bb36f8bf9bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/145d6bb36f8bf9bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1497e1b899396323.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1497e1b899396323.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/14b65ac9f0c880f4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/14b65ac9f0c880f4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1548f9c735d2bbc4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1548f9c735d2bbc4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/155292974b762471.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/155292974b762471.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15860c6917927b47.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15860c6917927b47.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1588fa634e58dd95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1588fa634e58dd95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1599e0ac82bd34cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1599e0ac82bd34cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15b4b66f56dbed5d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15b4b66f56dbed5d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15f15ed488d856e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/15f15ed488d856e5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/161f5e5a086c62da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/161f5e5a086c62da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/166bebb1d378a2e9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/166bebb1d378a2e9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/166cb94a596c2144.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/166cb94a596c2144.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/168a64eaff12b67c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/168a64eaff12b67c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1691b02ddb4b1eae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1691b02ddb4b1eae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/169bb1186d925b29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/169bb1186d925b29.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16a3dca4d0d0192d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16a3dca4d0d0192d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16bf09952610c349.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16bf09952610c349.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16c07f0b3b1594ab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/16c07f0b3b1594ab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1748588701a5cb33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1748588701a5cb33.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/175895453237d43f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/175895453237d43f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1782a9021d46bdd9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1782a9021d46bdd9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/178d06b5b31de15e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/178d06b5b31de15e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1798f07a1efc43aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1798f07a1efc43aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/17a85b5d14c9a7b4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/17a85b5d14c9a7b4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/17ebf9b454f88b92.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/17ebf9b454f88b92.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/18270e2e2bd9512d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/18270e2e2bd9512d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/185eee338f764ea4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/185eee338f764ea4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/185f370b8e2d66a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/185f370b8e2d66a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/18de057781fcc64c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/18de057781fcc64c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1907c413c6f6ff58.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1907c413c6f6ff58.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19291c9742511203.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19291c9742511203.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/193462cf5a0c461f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/193462cf5a0c461f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19926229d7a6af61.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19926229d7a6af61.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19c6284bf1461563.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/19c6284bf1461563.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1b19332fe0a539e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1b19332fe0a539e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1b9f6b475a6be66d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1b9f6b475a6be66d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1bed73bb2a7debbc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1bed73bb2a7debbc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c3296e0cb3094a0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c3296e0cb3094a0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c41425fe005d379.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c41425fe005d379.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c99f2c108a28acd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1c99f2c108a28acd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1cdf9aaf0822b841.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1cdf9aaf0822b841.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d2e6863f1697e38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d2e6863f1697e38.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d33fddeac29e12a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d33fddeac29e12a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d390f0b8303d9a2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d390f0b8303d9a2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d55e8864d69cc3a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d55e8864d69cc3a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d5a65a52e6ca5e9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1d5a65a52e6ca5e9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1da6519e38c8c54f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1da6519e38c8c54f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1dae5c11451cd213.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1dae5c11451cd213.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1db05824cbad77ca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1db05824cbad77ca.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1dc46dd906077480.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1dc46dd906077480.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e31aed29d04a3c0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e31aed29d04a3c0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e4bf558efb5c22b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e4bf558efb5c22b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e6759aa588a9748.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e6759aa588a9748.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e802e85463e8b28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1e802e85463e8b28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1eb14fe0236c2e6d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1eb14fe0236c2e6d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1efdb1d8d4c07d25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1efdb1d8d4c07d25.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f0cf4df137d4aac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f0cf4df137d4aac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f3124778089641d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f3124778089641d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f6e5da7806720bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f6e5da7806720bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f74b897757e134f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f74b897757e134f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f7527764211cb7e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f7527764211cb7e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f8338ec504b1275.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f8338ec504b1275.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f960a372786ad49.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f960a372786ad49.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f9a9ade7c58cb1d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1f9a9ade7c58cb1d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1faf5d4a53601c29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1faf5d4a53601c29.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fb9a98fa3d2e683.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fb9a98fa3d2e683.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fbb4e935e45eb09.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fbb4e935e45eb09.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fc9d09405b61a93.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fc9d09405b61a93.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fceafaa9241208e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fceafaa9241208e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fd3649b06242f91.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/1fd3649b06242f91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/203cbcef79054179.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/203cbcef79054179.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/205e066542650e32.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/205e066542650e32.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/206faf4482a99d47.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/206faf4482a99d47.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/207851fad52bd1e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/207851fad52bd1e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/207d5e5eac9a28d8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/207d5e5eac9a28d8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/20aaaf5b38c97692.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/20aaaf5b38c97692.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/20caf9e33645a471.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/20caf9e33645a471.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2141916411eec08a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2141916411eec08a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/219e072f0fbe83c6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/219e072f0fbe83c6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21a159cfce09cc76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21a159cfce09cc76.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21ca6582f0bfe963.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21ca6582f0bfe963.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21cd8c77230f4c2d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21cd8c77230f4c2d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21f354f6c190c7a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/21f354f6c190c7a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/22089f191d720a18.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/22089f191d720a18.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2312bee0f6b633b0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2312bee0f6b633b0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/234af52c257bbebe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/234af52c257bbebe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/238a5429b1b8bec4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/238a5429b1b8bec4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/23b88cbee619d3cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/23b88cbee619d3cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/23c343862b60369b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/23c343862b60369b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/248fccf4365ebad5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/248fccf4365ebad5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/24a102fa6ff724a8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/24a102fa6ff724a8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/24fcb75227a86aff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/24fcb75227a86aff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/254f2f40089db003.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/254f2f40089db003.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/256416ba87667a80.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/256416ba87667a80.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/257a872a2e443a69.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/257a872a2e443a69.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25953adb4073557f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25953adb4073557f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2596ecdd72ab60f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2596ecdd72ab60f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25c69fbfe5fcefe0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25c69fbfe5fcefe0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25d761c87978e9f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25d761c87978e9f9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25e38e5496e8a4d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/25e38e5496e8a4d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26093cbcf66193cb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26093cbcf66193cb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/262eb6c5e361db9a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/262eb6c5e361db9a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2647a8b5fbba3efa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2647a8b5fbba3efa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26552d4921c5f5b3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26552d4921c5f5b3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2682cb33b6165761.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2682cb33b6165761.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2685db4887c46a3b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2685db4887c46a3b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26876f85da6c6469.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26876f85da6c6469.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26ba1718706ecd29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/26ba1718706ecd29.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27104bf2b6c0c809.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27104bf2b6c0c809.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/271a6171aabc73c2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/271a6171aabc73c2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27228746dca9506e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27228746dca9506e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/274a5ffe317f5194.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/274a5ffe317f5194.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/274c03dead46e65f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/274c03dead46e65f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2755e899a8b892bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2755e899a8b892bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27c472885b55f517.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27c472885b55f517.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27cafb1dc50b3b0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27cafb1dc50b3b0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27d0ec45408b05c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27d0ec45408b05c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27d5c7c6ef48cec7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/27d5c7c6ef48cec7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/280ebf02e62bc428.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/280ebf02e62bc428.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2825c96dfb402125.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2825c96dfb402125.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28606960e21d82a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28606960e21d82a3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28abc83c42f60d27.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28abc83c42f60d27.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28dd3dac339b3343.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28dd3dac339b3343.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28e908e8b3c3aa9b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/28e908e8b3c3aa9b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2900f5862204c49a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2900f5862204c49a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29094abea1188b63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29094abea1188b63.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2934bfd6433ac1a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2934bfd6433ac1a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/293ad55ddffe9a7a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/293ad55ddffe9a7a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29534d4c463271a7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29534d4c463271a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/296daa88147e7e33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/296daa88147e7e33.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29787d2181ab1749.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29787d2181ab1749.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29a4312058063932.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/29a4312058063932.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2a3427749a81d4cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2a3427749a81d4cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2a8b876d1fb0dae8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2a8b876d1fb0dae8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ab7214d71268709.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ab7214d71268709.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ab8fbe9eeb36bc6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ab8fbe9eeb36bc6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2abb13db82e99f21.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2abb13db82e99f21.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ac603f15735c720.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ac603f15735c720.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ae83f78a9303371.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ae83f78a9303371.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b08a68d5068632b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b08a68d5068632b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b32639b7aa5eef5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b32639b7aa5eef5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b76961d35230d15.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b76961d35230d15.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b803e1eb86befc2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2b803e1eb86befc2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2bc5d0c4e58ae3b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2bc5d0c4e58ae3b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c0723b1abd94246.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c0723b1abd94246.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c2db14ef0e37276.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c2db14ef0e37276.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c583271e28984ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c583271e28984ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c94130a672d4cf9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2c94130a672d4cf9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cbe26708db3ec4c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cbe26708db3ec4c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ccf05bce40f3525.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ccf05bce40f3525.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cf1d05bbb2c933e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cf1d05bbb2c933e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cf2b04b1bae57d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cf2b04b1bae57d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cfb2b0b56d01524.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2cfb2b0b56d01524.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d47c1075380017d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d47c1075380017d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d76d4cf6ef600ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d76d4cf6ef600ff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d7d82222f451dfd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d7d82222f451dfd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d9301ed15e89329.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2d9301ed15e89329.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2db1f37e6f7d3293.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2db1f37e6f7d3293.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2dd0582d7987097a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2dd0582d7987097a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e0ea7467fa522da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e0ea7467fa522da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e13ff50d6920be7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e13ff50d6920be7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e1a858b1b5f1122.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e1a858b1b5f1122.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e31c371447d7379.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e31c371447d7379.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e4035b303efe4e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e4035b303efe4e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e76271355626ffa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e76271355626ffa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e8938274a73f50b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e8938274a73f50b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e92992941e1d29a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2e92992941e1d29a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ea32a0c50436a01.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ea32a0c50436a01.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ed249568c8b2223.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2ed249568c8b2223.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2efd51afd015e708.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2efd51afd015e708.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f08285339719753.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f08285339719753.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f4cc2e4637869d7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f4cc2e4637869d7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f78738ca0fa6a3d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2f78738ca0fa6a3d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2fa2f3ebca8aec73.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/2fa2f3ebca8aec73.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/301b241acfa332c6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/301b241acfa332c6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3088fe84efdbf7c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3088fe84efdbf7c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/308adc56735bf490.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/308adc56735bf490.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/30b11c714e19ae10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/30b11c714e19ae10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/30f77649cdaf55ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/30f77649cdaf55ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/310ebd3f8edf29eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/310ebd3f8edf29eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3125c5782a9751df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3125c5782a9751df.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31380b2f7c56b025.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31380b2f7c56b025.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31c8150aa7b31a77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31c8150aa7b31a77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31cb2bcd676cdbaf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/31cb2bcd676cdbaf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/323064d0d7808859.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/323064d0d7808859.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32476e7cea312688.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32476e7cea312688.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/325ad8a07ecaeadc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/325ad8a07ecaeadc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/326e87e593bfde4e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/326e87e593bfde4e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/329c22a348cc0dd6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/329c22a348cc0dd6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32aaa7a94c0d0e24.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32aaa7a94c0d0e24.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32d67b3fcc6100a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32d67b3fcc6100a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32f5dc5ef1f74ede.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/32f5dc5ef1f74ede.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/33faf0a11450908d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/33faf0a11450908d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/340792a7a42feffa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/340792a7a42feffa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/344075e35e5e0f3b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/344075e35e5e0f3b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/349019afd424282f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/349019afd424282f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35a7e3b95d0526b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35a7e3b95d0526b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35a8d36c253459d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35a8d36c253459d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35bb1ca456a811fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35bb1ca456a811fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35bd8702a1343ee1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35bd8702a1343ee1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35d600fdad7f371e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/35d600fdad7f371e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3612ddaf46e149a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3612ddaf46e149a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36463f349484f5e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36463f349484f5e7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/364e564261df0fec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/364e564261df0fec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36553200f4be446f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36553200f4be446f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36de400aa0255856.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/36de400aa0255856.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3703921ab049d79a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3703921ab049d79a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3739bdb569a240c1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3739bdb569a240c1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/376f55c6a3755e12.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/376f55c6a3755e12.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37914fc68858e63e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37914fc68858e63e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/379fd0f70dec5fc1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/379fd0f70dec5fc1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37bc5edbf954882c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37bc5edbf954882c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37dd9a3374125679.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37dd9a3374125679.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37f834ed7bdaca3d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/37f834ed7bdaca3d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3802eb3d6413d916.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3802eb3d6413d916.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/380918b946a52664.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/380918b946a52664.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3828760bb1fcb551.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3828760bb1fcb551.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3838b2bb47e146fe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3838b2bb47e146fe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/384cc1fa2b4e3e48.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/384cc1fa2b4e3e48.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3866794bf05ddcb7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3866794bf05ddcb7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/387d713ae68c8fc3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/387d713ae68c8fc3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/38c569123d2a86f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/38c569123d2a86f8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3931130e85f1a5ed.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3931130e85f1a5ed.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/396d83651ef1b806.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/396d83651ef1b806.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3973e022e93220f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3973e022e93220f9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39757be0d478424f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39757be0d478424f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3990d5bb0dcceafe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3990d5bb0dcceafe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39b7b051a136a692.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39b7b051a136a692.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39b7f871cdc149e6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39b7f871cdc149e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39c6d83460f27037.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39c6d83460f27037.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39cf3209978ac265.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39cf3209978ac265.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39d98585ad17ee77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39d98585ad17ee77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39f957418925c3da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/39f957418925c3da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a4466afe50e4c9a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a4466afe50e4c9a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a592791e6a80580.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a592791e6a80580.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a75fcf964859124.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a75fcf964859124.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a8436df8faa9f7b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3a8436df8faa9f7b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3aad792dd99d4039.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3aad792dd99d4039.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3acec7c0470fed61.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3acec7c0470fed61.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3addac3430ec15de.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3addac3430ec15de.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae1f23ff2cf107e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae1f23ff2cf107e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae3c75a16eacf4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae3c75a16eacf4d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae5e84069c3d5c1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3ae5e84069c3d5c1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3afbbc31babffb38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3afbbc31babffb38.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b1247281f1d527b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b1247281f1d527b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b20086a48e7c498.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b20086a48e7c498.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b9779d2e19376a1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b9779d2e19376a1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b9be4e147587a24.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3b9be4e147587a24.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3baff993e8e58349.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3baff993e8e58349.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c1e9b857ae3580b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c1e9b857ae3580b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c3115cbd398007d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c3115cbd398007d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c94b8897cd7fd79.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3c94b8897cd7fd79.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cd13a18834378ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cd13a18834378ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cd4d6bebe1357dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cd4d6bebe1357dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cf6e0fb5d9aab43.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cf6e0fb5d9aab43.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cfba3df4eca5d95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3cfba3df4eca5d95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d0809bd84740e97.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d0809bd84740e97.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d259fff637874fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d259fff637874fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d444c4086de8d0f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d444c4086de8d0f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d7c5b06de17bd0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d7c5b06de17bd0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d7cd83772d575ab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d7cd83772d575ab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d8bbc33932c9ae3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3d8bbc33932c9ae3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3dca8d113a342386.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3dca8d113a342386.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3df2dae968f6faa1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3df2dae968f6faa1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3e1147a63cf2f0a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3e1147a63cf2f0a3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3e599c08c8d9c1ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3e599c08c8d9c1ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3edffa5698bf3956.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3edffa5698bf3956.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f023f79ab4b8b63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f023f79ab4b8b63.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f26a55278ce5e4e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f26a55278ce5e4e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f4e2d809d9c3949.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f4e2d809d9c3949.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f64eed0f75c4e45.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f64eed0f75c4e45.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f77d2164a11c669.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f77d2164a11c669.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f92b022742a730c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3f92b022742a730c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3fca849ead137e54.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/3fca849ead137e54.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/408acb9062b43e65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/408acb9062b43e65.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/413c1312f4cd655b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/413c1312f4cd655b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/414aa6c28fb886ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/414aa6c28fb886ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41521a65cc64e72f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41521a65cc64e72f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/418e38487957c52e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/418e38487957c52e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/419cba2903a6388d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/419cba2903a6388d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41b87374f8b71b85.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41b87374f8b71b85.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c1c53048a504ab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c1c53048a504ab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c4a52c0fb3ac95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c4a52c0fb3ac95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c9ef0039c6eb2a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41c9ef0039c6eb2a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41d25e395f3d6905.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/41d25e395f3d6905.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/425e18de701186a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/425e18de701186a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4267dc3521db235e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4267dc3521db235e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/42cc30f4e71c7eb3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/42cc30f4e71c7eb3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/42e28e52a2cffb21.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/42e28e52a2cffb21.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4333ae2c1c8fbc04.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4333ae2c1c8fbc04.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43420944b69d26ec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43420944b69d26ec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43a8e54d4a5936cf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43a8e54d4a5936cf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43b29ae5eb721477.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43b29ae5eb721477.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43cd548e54a3da98.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43cd548e54a3da98.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43d049f8f1940487.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43d049f8f1940487.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43e8a037e99fcbd1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/43e8a037e99fcbd1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44390a821e4c1a80.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44390a821e4c1a80.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4468ee815c8b71d2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4468ee815c8b71d2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44929a3db4a424e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44929a3db4a424e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44a23daf3968ea0b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44a23daf3968ea0b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44a673e207ad4335.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44a673e207ad4335.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44de9b9a3e6bc95c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44de9b9a3e6bc95c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44f86bfb416e2c84.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/44f86bfb416e2c84.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/452251ba81e148d4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/452251ba81e148d4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4573cc817cb25c63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4573cc817cb25c63.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4573d23c3c7dc033.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4573d23c3c7dc033.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45939f31bee6de28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45939f31bee6de28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/459e3cd1c933fc02.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/459e3cd1c933fc02.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45b67e992f85efd0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45b67e992f85efd0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45d279ef70549df6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45d279ef70549df6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45d80e7b2351ecd3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/45d80e7b2351ecd3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460041348ea2e11b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460041348ea2e11b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460ce619594b7832.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460ce619594b7832.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460e426bdf8b0ea1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/460e426bdf8b0ea1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46416cf5de329498.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46416cf5de329498.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46a978ba12102548.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46a978ba12102548.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46bd4304143b433d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46bd4304143b433d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46e2ed5e238b7f4e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/46e2ed5e238b7f4e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/472e712f31871048.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/472e712f31871048.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4754119c8c214510.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4754119c8c214510.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4762f481ea6249ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4762f481ea6249ff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47775cabbc6b462b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47775cabbc6b462b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47be35d622d0fcf8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47be35d622d0fcf8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47ede98642f4eca2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/47ede98642f4eca2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4802a7f79a46fa39.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4802a7f79a46fa39.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/480b3170867b6d39.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/480b3170867b6d39.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/480d95ce285720bd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/480d95ce285720bd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4819f5315cb49422.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4819f5315cb49422.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/48599cc44f33036d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/48599cc44f33036d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4875e5a8f68fbdfe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4875e5a8f68fbdfe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/48bee13d4fc00b4a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/48bee13d4fc00b4a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49298099aaa26ede.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49298099aaa26ede.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/497add7a3f2750c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/497add7a3f2750c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/498f02d2dce99d6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/498f02d2dce99d6a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49aea1842299fe86.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49aea1842299fe86.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49be7d42f8a36a05.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49be7d42f8a36a05.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49d7aa48db6c55f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/49d7aa48db6c55f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4a0f7160d0eb7db1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4a0f7160d0eb7db1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4af7b9ed4c460b78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4af7b9ed4c460b78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4b55ef0d123ee775.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4b55ef0d123ee775.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4b78df971762e5c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4b78df971762e5c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c1a7f94a43fddbd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c1a7f94a43fddbd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c27c29adce87416.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c27c29adce87416.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c4a96667c2d82a6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4c4a96667c2d82a6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cd7782d34ab650a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cd7782d34ab650a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cee5b08330e88bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cee5b08330e88bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cf3dfb3a68a47aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4cf3dfb3a68a47aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d10eadae4f703bc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d10eadae4f703bc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d12d24b4dadb58a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d12d24b4dadb58a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d47956638b32414.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4d47956638b32414.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4dcff75c74269b29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4dcff75c74269b29.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4df1864ab1839490.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4df1864ab1839490.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e0415ae710a70db.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e0415ae710a70db.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e551b67f4bbf754.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e551b67f4bbf754.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e5c8d36a3276eff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4e5c8d36a3276eff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4ea0bb88c2bf4b06.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4ea0bb88c2bf4b06.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4ee735f4321044c9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4ee735f4321044c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4f970b68bdcdccab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/4f970b68bdcdccab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/506a3b29ef163b80.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/506a3b29ef163b80.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/508a5fbc820ea8b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/508a5fbc820ea8b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50e9336583840b06.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50e9336583840b06.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50ecaf3d0add9cfd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50ecaf3d0add9cfd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50f86d0099ba8c6f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50f86d0099ba8c6f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50fe58607918d600.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/50fe58607918d600.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/51427a887d66b62e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/51427a887d66b62e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/515b284d49c2ac95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/515b284d49c2ac95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/516ec14e5e86c919.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/516ec14e5e86c919.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518470b9134aec75.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518470b9134aec75.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518c6083647abc32.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518c6083647abc32.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518ea589a045b1d8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/518ea589a045b1d8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/51d2c2981d9c3fe6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/51d2c2981d9c3fe6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52022183246e2ff5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52022183246e2ff5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/521bb9e0451d8c62.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/521bb9e0451d8c62.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/523bdf4a92800ca9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/523bdf4a92800ca9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52405883cee839f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52405883cee839f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52771291d9af59fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52771291d9af59fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52a400d37368fb7c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52a400d37368fb7c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52ad296654cf3c78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52ad296654cf3c78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52d924b070afd177.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52d924b070afd177.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52f67704d5fe8dda.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/52f67704d5fe8dda.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5319f6797c66e17e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5319f6797c66e17e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53225dac837228d4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53225dac837228d4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53274bcd1f4b1081.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53274bcd1f4b1081.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/532899d70f1e5432.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/532899d70f1e5432.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/533eaab7766bb67e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/533eaab7766bb67e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5367259827e79323.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5367259827e79323.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/536a4cbfa8cdf936.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/536a4cbfa8cdf936.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5372be66bb374dc4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5372be66bb374dc4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53745782167d3252.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53745782167d3252.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53749196c1143c45.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53749196c1143c45.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53771403f32634ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53771403f32634ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/539120a907bb36fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/539120a907bb36fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53b947d5c99ec5fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53b947d5c99ec5fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53dfce7513f0c022.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53dfce7513f0c022.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53f911ddeb8f4029.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/53f911ddeb8f4029.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/542d22e6f34ba8b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/542d22e6f34ba8b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/545b57cfe3dcaa45.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/545b57cfe3dcaa45.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/54a7f2ef9ba58b41.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/54a7f2ef9ba58b41.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/54e9a557edbf3a4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/54e9a557edbf3a4d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55246dc21a5abf0b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55246dc21a5abf0b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/553fdcaf80238bc1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/553fdcaf80238bc1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5588dff07155b698.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5588dff07155b698.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55d46d177701e1d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55d46d177701e1d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55dd31cf8d2ac165.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/55dd31cf8d2ac165.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5615cb71b0a14df1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5615cb71b0a14df1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/562f1ada0b407b59.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/562f1ada0b407b59.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/565d240f5343e625.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/565d240f5343e625.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/56cc0b2fd5b40680.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/56cc0b2fd5b40680.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/56d4c7a8a59380fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/56d4c7a8a59380fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/571e2ddf59fb566b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/571e2ddf59fb566b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5739479a9878f3ef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5739479a9878f3ef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57751706b57bd418.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57751706b57bd418.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57b97136c65926e6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57b97136c65926e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57dd36c1b2117167.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57dd36c1b2117167.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57f3d3b433deaaf4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57f3d3b433deaaf4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57fa49ecb27b886a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57fa49ecb27b886a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57ff5e94f1f3f3e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/57ff5e94f1f3f3e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5820b8704f3e8416.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5820b8704f3e8416.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/587dfd4981223795.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/587dfd4981223795.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58a56409588318bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58a56409588318bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58f6d9f6daed8ff1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58f6d9f6daed8ff1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58f701430468e0a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/58f701430468e0a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/590b6eb50040dfd7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/590b6eb50040dfd7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5916937138f39ccf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5916937138f39ccf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/593331d213e83abc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/593331d213e83abc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/59597cec28a70744.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/59597cec28a70744.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/59bc99b63a62ddfb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/59bc99b63a62ddfb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a5df916220e9f90.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a5df916220e9f90.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a723b4eec79688a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a723b4eec79688a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a779721c73e28be.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a779721c73e28be.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a94856320b6d85b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5a94856320b6d85b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5addb077ad3e7ad1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5addb077ad3e7ad1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ae189309a675721.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ae189309a675721.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b23bc3baab9774c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b23bc3baab9774c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b5bb715dcbadac9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b5bb715dcbadac9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b64368050947a97.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b64368050947a97.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b6581d29e91301f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b6581d29e91301f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b798e8e9dcbd31a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5b798e8e9dcbd31a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c39ec80c0e972ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c39ec80c0e972ff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c46fe92fcce85a8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c46fe92fcce85a8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c4e6e9686a3f02e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c4e6e9686a3f02e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c5c5bc79133a46c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5c5c5bc79133a46c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ca1618076b927c8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ca1618076b927c8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ca193132ebeaebb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ca193132ebeaebb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5cc516836970e6c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5cc516836970e6c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ccde60ec61db8f6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ccde60ec61db8f6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ce9765716232508.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ce9765716232508.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ceaf09b289ab9f3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ceaf09b289ab9f3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5d5b9de6d9b95f3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5d5b9de6d9b95f3e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5d82912cac4c321b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5d82912cac4c321b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5db92390054e771c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5db92390054e771c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5dc3eeb9dfa44cec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5dc3eeb9dfa44cec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5dcff6f758768ae1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5dcff6f758768ae1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e0cac9b619254f7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e0cac9b619254f7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e1b27db9f5ee540.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e1b27db9f5ee540.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e44be9f834d020e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e44be9f834d020e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e4705b94c9f2ca4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e4705b94c9f2ca4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e47f7b06215dbba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e47f7b06215dbba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e8191e218b48f20.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5e8191e218b48f20.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ea87419490957b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ea87419490957b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5eae33c0307859c9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5eae33c0307859c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebc0cfbd7470081.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebc0cfbd7470081.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebc244ba99cbc8c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebc244ba99cbc8c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebd3406f2b7397e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ebd3406f2b7397e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ec1f7e700f37c3d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ec1f7e700f37c3d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5eca792d33171b15.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5eca792d33171b15.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ecb1cb48762e37d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5ecb1cb48762e37d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5f1a1f104ee4e249.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/5f1a1f104ee4e249.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6012e6e549c3edbb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6012e6e549c3edbb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60d14ce108f783b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60d14ce108f783b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60e0158dedd55137.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60e0158dedd55137.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60f3cf34c4fbe780.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/60f3cf34c4fbe780.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/610fe4450d41c81e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/610fe4450d41c81e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/611fbe8854104fe6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/611fbe8854104fe6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6179d7b2295549fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6179d7b2295549fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6187cc53adedf554.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6187cc53adedf554.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61a181542b8a2744.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61a181542b8a2744.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61b72f954b679c22.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61b72f954b679c22.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61e02ac4c19d3a06.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61e02ac4c19d3a06.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61f5968453764214.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/61f5968453764214.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/623eb4a537c39d44.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/623eb4a537c39d44.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/62878e26a0e7c8aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/62878e26a0e7c8aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/62e087191a97efc6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/62e087191a97efc6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/632bad4ddb967f3a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/632bad4ddb967f3a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/635378ddae2993be.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/635378ddae2993be.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/635ca73d00d4f28b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/635ca73d00d4f28b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/639218c06a75bcac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/639218c06a75bcac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/63ca43d5961d075e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/63ca43d5961d075e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6418e00963f7f871.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6418e00963f7f871.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/64473f5acb295633.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/64473f5acb295633.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/644d8ac267aacceb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/644d8ac267aacceb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6452754b7dd4d734.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6452754b7dd4d734.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/64c69cbce02dfafa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/64c69cbce02dfafa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6555f2feafbd5812.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6555f2feafbd5812.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/655a146904eba044.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/655a146904eba044.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/655e726a1afd8f91.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/655e726a1afd8f91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65815b4108835f1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65815b4108835f1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/658e69081b131bad.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/658e69081b131bad.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6594032416e1c3fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6594032416e1c3fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/659ff27465bac1dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/659ff27465bac1dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65acc7ee95101f65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65acc7ee95101f65.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65b21357975bc10e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65b21357975bc10e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65cc180d6a879bfe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/65cc180d6a879bfe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66004e9b00ba90a7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66004e9b00ba90a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/660ae203ecdf66c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/660ae203ecdf66c3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66122472ccb9d30a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66122472ccb9d30a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/662ae7e1437d5fc1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/662ae7e1437d5fc1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66a048050f35b821.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66a048050f35b821.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66a5d6e8b5fd8f69.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/66a5d6e8b5fd8f69.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6736d197b36d7e63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6736d197b36d7e63.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67516a644292b727.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67516a644292b727.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/675373599d0ad1b3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/675373599d0ad1b3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67ec02a6480626bd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67ec02a6480626bd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67f8061baaa2a8aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/67f8061baaa2a8aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/680b4325838f60dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/680b4325838f60dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68154132a58c1349.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68154132a58c1349.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/684888c0ebb17f37.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/684888c0ebb17f37.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6858865b3fdb97a1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6858865b3fdb97a1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/686beeb83bd19e8b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/686beeb83bd19e8b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/689d1dc1271e1e75.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/689d1dc1271e1e75.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68c119de25920c8f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68c119de25920c8f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68ce51637b821bd8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68ce51637b821bd8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68d1753befc5dd1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/68d1753befc5dd1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6974cafecfd76821.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6974cafecfd76821.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/698e3f285b507b94.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/698e3f285b507b94.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/69cdd120530edaea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/69cdd120530edaea.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/69f0adf1999cadd7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/69f0adf1999cadd7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a1b422221745c90.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a1b422221745c90.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a47d9b39906b1d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a47d9b39906b1d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a76adeb777b6e60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6a76adeb777b6e60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6abd72f941523c8a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6abd72f941523c8a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ad24592db22283f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ad24592db22283f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ae14bf2b982c7a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ae14bf2b982c7a3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ae834b59ce6aa89.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6ae834b59ce6aa89.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b06d23d8474b7b0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b06d23d8474b7b0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b1518ee04fcae1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b1518ee04fcae1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b458a3405524434.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b458a3405524434.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b59941b4d08eb64.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b59941b4d08eb64.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b6c7074e127d1df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b6c7074e127d1df.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b7c3c815a5726bc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b7c3c815a5726bc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b836b2eb0b3f1a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b836b2eb0b3f1a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b978f6b984edb40.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6b978f6b984edb40.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bb0123c03e1b240.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bb0123c03e1b240.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bc64e311a411fc2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bc64e311a411fc2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bf9387d15dfb5ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6bf9387d15dfb5ff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c27a705beb584e8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c27a705beb584e8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c2f5cc3bbc1a465.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c2f5cc3bbc1a465.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c30b47620ee894d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c30b47620ee894d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c7ea18778c29792.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6c7ea18778c29792.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6cab123ebc387aee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6cab123ebc387aee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6cb710f8054d9f6e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6cb710f8054d9f6e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d006220f4f0c6c5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d006220f4f0c6c5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d0684325c9534f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d0684325c9534f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d72ee62a305b674.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d72ee62a305b674.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d8a9de40cd7301a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d8a9de40cd7301a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d9b99b4fd74b218.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6d9b99b4fd74b218.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6df710d071e8d999.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6df710d071e8d999.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e495239f0957385.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e495239f0957385.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e5286baf9c6e058.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e5286baf9c6e058.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e8ef3566c8ce9da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6e8ef3566c8ce9da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f07efe9e4e32562.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f07efe9e4e32562.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f2384c860c05443.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f2384c860c05443.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f330a840e65c567.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f330a840e65c567.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f5d0088376a47a6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f5d0088376a47a6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f8a2c0544a6e951.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/6f8a2c0544a6e951.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/70149fcfe684c1d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/70149fcfe684c1d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7016b1e4bc9a7ae3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7016b1e4bc9a7ae3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/704e9cbf698e494b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/704e9cbf698e494b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7062867242ed2de6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7062867242ed2de6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7097a2a6a69f6819.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7097a2a6a69f6819.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/70f3d12213bc4fe4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/70f3d12213bc4fe4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/712338067cfa41f0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/712338067cfa41f0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/719d2350abe9447c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/719d2350abe9447c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/71a4d1393bea5377.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/71a4d1393bea5377.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/71ba55c709536053.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/71ba55c709536053.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/720133ce22b92ba7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/720133ce22b92ba7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/720cbe8e48535dcc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/720cbe8e48535dcc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/72290546e464276a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/72290546e464276a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724387e546fe31f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724387e546fe31f8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724c83e2cbeda26c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724c83e2cbeda26c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724f573edb30d837.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/724f573edb30d837.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/727af449b92871b7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/727af449b92871b7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7295865754ff9161.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7295865754ff9161.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73350bf6e73566ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73350bf6e73566ff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7342076a7e962e30.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7342076a7e962e30.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/735cbe431bdf40da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/735cbe431bdf40da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73d7d59b6d7ded77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73d7d59b6d7ded77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73da1290f20ec632.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73da1290f20ec632.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73e7b6f86214bc78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73e7b6f86214bc78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73fd4458d2299e17.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/73fd4458d2299e17.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74052ec322c05837.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74052ec322c05837.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7427169cd8f46987.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7427169cd8f46987.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7452302c5519df6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7452302c5519df6a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/746dbfde24996718.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/746dbfde24996718.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74783b3e2c122047.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74783b3e2c122047.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74a00d2112f44ec5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74a00d2112f44ec5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74cd9ef9c7e15f57.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74cd9ef9c7e15f57.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74db7bd10d16fbe8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74db7bd10d16fbe8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74ec9bce99373ecd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74ec9bce99373ecd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74f33d55467848d5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74f33d55467848d5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74f46d2bbeccd2cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/74f46d2bbeccd2cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/751fd9d1300297d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/751fd9d1300297d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7521deb22d446d2b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7521deb22d446d2b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7528314890827144.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7528314890827144.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/759efd1610c7a62d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/759efd1610c7a62d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/75d5cbea2f6dce18.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/75d5cbea2f6dce18.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7625b7b472590265.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7625b7b472590265.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/762db62848eaea65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/762db62848eaea65.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7647bd68a9704b0e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7647bd68a9704b0e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/766e0153d3f7ec95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/766e0153d3f7ec95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76aaf213c4b1bf81.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76aaf213c4b1bf81.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76abd654e055d3a9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76abd654e055d3a9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76fc04d60d8b95ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/76fc04d60d8b95ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7707ac4a35249e27.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7707ac4a35249e27.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7734350aad6abc3a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7734350aad6abc3a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/774ba52398914c2f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/774ba52398914c2f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/775279d455e80371.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/775279d455e80371.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77565b3623604bd1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77565b3623604bd1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7782c1344462f3af.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7782c1344462f3af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/778ff12e5c3e257c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/778ff12e5c3e257c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/779b5db64acf2359.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/779b5db64acf2359.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77ad0dff857bae08.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77ad0dff857bae08.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77da71b465bd5527.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/77da71b465bd5527.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/781f0a678db1b19c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/781f0a678db1b19c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78285987d39d97cf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78285987d39d97cf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7834a7855dedffb1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7834a7855dedffb1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7897d30984d42753.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7897d30984d42753.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78b86c1673c23735.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78b86c1673c23735.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78d6be2cc43c0525.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/78d6be2cc43c0525.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/791b9b1a37a11a54.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/791b9b1a37a11a54.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/795a410cb276a9b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/795a410cb276a9b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7973a7016bbeee9e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7973a7016bbeee9e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/79e1948e996df077.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/79e1948e996df077.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a106d9bd08ed3eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a106d9bd08ed3eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a1e2c33a608e61a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a1e2c33a608e61a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a3d4fe5fc9fbf44.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a3d4fe5fc9fbf44.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a6117d9568cc0a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a6117d9568cc0a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a71e133e238cf8d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a71e133e238cf8d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a7b1c66eb2146c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7a7b1c66eb2146c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7aeea9acd9d75516.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7aeea9acd9d75516.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b08f7e63cf3688c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b08f7e63cf3688c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b0f24679ff739eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b0f24679ff739eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b9f8552c208efae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7b9f8552c208efae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7be0d8e49094f3b0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7be0d8e49094f3b0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7bf7dbdffee3c737.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7bf7dbdffee3c737.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c139427ee6d6c33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c139427ee6d6c33.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c19670fb4c90375.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c19670fb4c90375.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c90111ef58826e4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7c90111ef58826e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ca1e142da5bc944.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ca1e142da5bc944.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7cd9f13b5d2f3f13.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7cd9f13b5d2f3f13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7cee37a84ee0544b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7cee37a84ee0544b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d02a98df1e6ac96.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d02a98df1e6ac96.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d187d62c6b44b97.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d187d62c6b44b97.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d2fd3bb29174b0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d2fd3bb29174b0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d87d3c13a3b356c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d87d3c13a3b356c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d8c843cf612dc08.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d8c843cf612dc08.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d93ba01e6ef1bec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d93ba01e6ef1bec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d9515825784ea98.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7d9515825784ea98.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7da639ea2a9824a2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7da639ea2a9824a2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7de0defb4b556ed7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7de0defb4b556ed7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7dfacb8b384c272f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7dfacb8b384c272f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e0cafb63fd33b54.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e0cafb63fd33b54.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e1bf5470b13cd4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e1bf5470b13cd4d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e27e27aa33a0ce0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7e27e27aa33a0ce0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7eae050c5957f969.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7eae050c5957f969.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7eb3f1c85a62e80e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7eb3f1c85a62e80e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ebe6e35ef5a015c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ebe6e35ef5a015c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ebee3973fc1ecb0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7ebee3973fc1ecb0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f4e37a2968b3fdc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f4e37a2968b3fdc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f55f95d0467b410.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f55f95d0467b410.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f72c74fdb3fb26f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7f72c74fdb3fb26f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7fff0ef40dfbdd2f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/7fff0ef40dfbdd2f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/800b2423a8cde607.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/800b2423a8cde607.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/800e1fb5442a6f0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/800e1fb5442a6f0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/801dba8145acd006.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/801dba8145acd006.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806459049528d510.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806459049528d510.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8068b8313b0c2891.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8068b8313b0c2891.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806b044d77a8e6ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806b044d77a8e6ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806f1c1b1495c920.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/806f1c1b1495c920.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8071592032e608ae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8071592032e608ae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/807aac4c5f3de6c1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/807aac4c5f3de6c1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/808e7d89be51affa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/808e7d89be51affa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/80e02e2af2070483.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/80e02e2af2070483.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/80f75230535a4a6c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/80f75230535a4a6c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/815a70bc64921125.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/815a70bc64921125.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/816c04ba65638444.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/816c04ba65638444.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/81e60eb75e176ff2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/81e60eb75e176ff2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/81ff167077a954f0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/81ff167077a954f0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/820c49d8eeee261a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/820c49d8eeee261a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8255af72dd5bcee1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8255af72dd5bcee1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/827748d2c0ed8e66.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/827748d2c0ed8e66.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8285b731833b74e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8285b731833b74e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82bcf5a7b83603aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82bcf5a7b83603aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82cb0d7e553a5c25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82cb0d7e553a5c25.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82df9754cd288429.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/82df9754cd288429.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/837064ff0a1ddc62.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/837064ff0a1ddc62.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8372d98aa29d9fba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8372d98aa29d9fba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/838611d9d8e9f8d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/838611d9d8e9f8d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/838c7071827cd87c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/838c7071827cd87c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/83e3c620cca0ff96.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/83e3c620cca0ff96.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/83ff63d6d333c972.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/83ff63d6d333c972.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8411eb06d68caf5d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8411eb06d68caf5d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8441f58194a9a4d5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8441f58194a9a4d5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/844ed03da8b68ea5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/844ed03da8b68ea5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/845e2781a1cdf365.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/845e2781a1cdf365.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/847cbbc421776d15.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/847cbbc421776d15.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84b004317af070f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84b004317af070f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84bcc262deb6196f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84bcc262deb6196f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84d498d0285fc95a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84d498d0285fc95a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84f0f9b1d38eac4a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/84f0f9b1d38eac4a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/853b08549b3464a7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/853b08549b3464a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8549c7f797849e41.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8549c7f797849e41.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/854daf94c2420333.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/854daf94c2420333.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/855265a0a41c619e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/855265a0a41c619e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8563ffd1461e5a40.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8563ffd1461e5a40.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85925f2650aa5fa2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85925f2650aa5fa2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85b9a69394754b13.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85b9a69394754b13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85d4360f6af3ffc6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85d4360f6af3ffc6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85d90bffbdeb72aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85d90bffbdeb72aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85f487a7bca5fc81.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85f487a7bca5fc81.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85fb5505de2b396a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/85fb5505de2b396a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/862e3b6734ec3b26.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/862e3b6734ec3b26.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86342cee9442fba2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86342cee9442fba2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8640a3cd32526ce9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8640a3cd32526ce9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/864b5008fb05e99c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/864b5008fb05e99c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8659910bc68bf3d8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8659910bc68bf3d8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8684c443b65ef56b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8684c443b65ef56b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/868b6e59a9e4569f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/868b6e59a9e4569f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86b722e041422515.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86b722e041422515.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86f9b5fecba04275.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/86f9b5fecba04275.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87219d2b3928fedd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87219d2b3928fedd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8726ad7edd4fe7e9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8726ad7edd4fe7e9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87315a6453dec138.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87315a6453dec138.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87397b69bc731bd2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87397b69bc731bd2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8743c041d3f9741d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8743c041d3f9741d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8769bba157c04838.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8769bba157c04838.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8788fbb13fb385b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8788fbb13fb385b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87a0af9cf8c342f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/87a0af9cf8c342f8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88014397134eb571.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88014397134eb571.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/880b69183434f35b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/880b69183434f35b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/882e62a6344d9415.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/882e62a6344d9415.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/884dfaaee0488092.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/884dfaaee0488092.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/886d64aed01f83c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/886d64aed01f83c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8873c150a55e5d28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8873c150a55e5d28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/888bc7e10708eff0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/888bc7e10708eff0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88c8552ef429b685.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88c8552ef429b685.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88ffa00fa0ad8441.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/88ffa00fa0ad8441.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/890443e875e25b7c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/890443e875e25b7c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/890e0f4f5a8f7cb1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/890e0f4f5a8f7cb1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/891aea4554b05db9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/891aea4554b05db9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/892853b2a010c164.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/892853b2a010c164.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/893cdc638eb38ae5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/893cdc638eb38ae5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/896775f4736bce1a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/896775f4736bce1a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/89b0acc8d45bb659.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/89b0acc8d45bb659.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/89d37baf57ea3f6b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/89d37baf57ea3f6b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a11e0a2b865f18a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a11e0a2b865f18a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a45b211c850cb58.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a45b211c850cb58.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a68e7b155bb26eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a68e7b155bb26eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6b4472924e06d6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6b4472924e06d6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6d0708bdb33822.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6d0708bdb33822.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6eb8bbcf69323a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a6eb8bbcf69323a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a7b8172360c09d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a7b8172360c09d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a8de823d5ed3e12.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8a8de823d5ed3e12.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ab98d7f272c9429.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ab98d7f272c9429.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ac13c0b4dca62d4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ac13c0b4dca62d4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8b724c3cd7990f3c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8b724c3cd7990f3c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c128b9c1f310348.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c128b9c1f310348.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c1710c37003e1cb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c1710c37003e1cb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c3a4ce2d9beb5fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c3a4ce2d9beb5fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c3e927426b9eaf2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c3e927426b9eaf2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c5d8ca846ef8f1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c5d8ca846ef8f1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c9b10c5f298aa55.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8c9b10c5f298aa55.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cc70cd02132b72f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cc70cd02132b72f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cedc6038eb4b1b2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cedc6038eb4b1b2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cf97a0b3285b712.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8cf97a0b3285b712.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8d6c85db6182c880.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8d6c85db6182c880.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8dcddb8321f6eb5a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8dcddb8321f6eb5a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e5b8a412fff38c0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e5b8a412fff38c0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e667053b72a3748.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e667053b72a3748.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e75670d18a12607.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e75670d18a12607.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e8ac5fbffc2df71.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e8ac5fbffc2df71.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e8d56a42ddb0701.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8e8d56a42ddb0701.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8eb85a09a57ba78f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8eb85a09a57ba78f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ec350d11b728378.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ec350d11b728378.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ee9e022aebe01ad.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8ee9e022aebe01ad.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f125fd33a2d7486.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f125fd33a2d7486.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f21f9088b1019d0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f21f9088b1019d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f255c39bace7eda.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f255c39bace7eda.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f278b2657faf397.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f278b2657faf397.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f7d443e3d7f93f4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f7d443e3d7f93f4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f82985cf6668644.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8f82985cf6668644.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8fcb76f0b15ce97f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/8fcb76f0b15ce97f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/904800a7d8d4e807.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/904800a7d8d4e807.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/910a04d13e1f2fd2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/910a04d13e1f2fd2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/915b08460505901b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/915b08460505901b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/916752536fb3ada3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/916752536fb3ada3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/91a3b01305392cae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/91a3b01305392cae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/91e8ef42032cb113.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/91e8ef42032cb113.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9260bf306a044dc3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9260bf306a044dc3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/928180db600d1dc3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/928180db600d1dc3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9298de2a644e4879.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9298de2a644e4879.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92b2c6c247f4f732.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92b2c6c247f4f732.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92d57d021beba29a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92d57d021beba29a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92e90b555e72cbaf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92e90b555e72cbaf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92fa08a8e6a5e292.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92fa08a8e6a5e292.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92fc11ab35882b46.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/92fc11ab35882b46.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/933a0f4b74fa9048.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/933a0f4b74fa9048.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/934918c8578fd0f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/934918c8578fd0f9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/935cc70037bb2b98.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/935cc70037bb2b98.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/935f68319d4f227e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/935f68319d4f227e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/93c4f2c1b85dca68.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/93c4f2c1b85dca68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/93ed2907ed8d9e3c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/93ed2907ed8d9e3c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/940a30b7bb23b915.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/940a30b7bb23b915.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/941bbae0ba7349a9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/941bbae0ba7349a9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9427199da3cdd85e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9427199da3cdd85e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9478b04ed3c2a0ec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9478b04ed3c2a0ec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/947eaffeeac18ffe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/947eaffeeac18ffe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/948ac05bfb24b5a6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/948ac05bfb24b5a6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/94c68f313523dcb3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/94c68f313523dcb3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/94f9d8cf2bb80804.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/94f9d8cf2bb80804.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95012209a668ca91.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95012209a668ca91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/951dcee3a7a4f3aa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/951dcee3a7a4f3aa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/953d2ec47c634b79.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/953d2ec47c634b79.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95416be84c17d35b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95416be84c17d35b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/958943860de1945b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/958943860de1945b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9597606e0a54bfbe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9597606e0a54bfbe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95a620df1f3d599e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95a620df1f3d599e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95b23ca4dc39dad1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95b23ca4dc39dad1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95d4d445bd94ea9d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/95d4d445bd94ea9d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9632cd1111c4507e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9632cd1111c4507e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/969a8cd1331b1924.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/969a8cd1331b1924.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96b4f956899be79b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96b4f956899be79b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96bf740bc1dbdc31.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96bf740bc1dbdc31.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96cee1170aa7be6e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96cee1170aa7be6e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96f442f78d923d66.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/96f442f78d923d66.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/971d3c0e979d72fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/971d3c0e979d72fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9734b72fd636f344.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9734b72fd636f344.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97430a21bc84256a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97430a21bc84256a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9743151e6edafa7d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9743151e6edafa7d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97475cfa2f314aa7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97475cfa2f314aa7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/974a469fcd05551e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/974a469fcd05551e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97851d3e012024e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97851d3e012024e7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/978651bbde48a37d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/978651bbde48a37d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97929412d0e086f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97929412d0e086f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97bf604b025bba5b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97bf604b025bba5b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97f4c5185ae9db13.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97f4c5185ae9db13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97f6899f5d67420d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/97f6899f5d67420d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/983987033f0e1170.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/983987033f0e1170.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9886aad7fec895fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9886aad7fec895fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98d67ab1b15b4fdf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98d67ab1b15b4fdf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98e5f935ffa7a265.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98e5f935ffa7a265.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98e8fe558100d949.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98e8fe558100d949.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98fd74a06f7c5952.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/98fd74a06f7c5952.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99141b05ac389d16.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99141b05ac389d16.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/996e1bbb2225597e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/996e1bbb2225597e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/998425132f656b21.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/998425132f656b21.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9994f96a2217c199.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9994f96a2217c199.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9998564d0f6a172f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9998564d0f6a172f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99b2f7317df0fbba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99b2f7317df0fbba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99c2f6a771aac327.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99c2f6a771aac327.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99fa1eba3a3ccbe8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/99fa1eba3a3ccbe8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a198a2072669558.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a198a2072669558.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7069ed801abe2c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7069ed801abe2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a749ddaa467401f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a749ddaa467401f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a758aa601699e9e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a758aa601699e9e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7c756a02ab6deb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7c756a02ab6deb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7d3c534aebf13e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a7d3c534aebf13e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a86574d006839bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a86574d006839bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a91d183c277c724.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9a91d183c277c724.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9aa5328e9001a8e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9aa5328e9001a8e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b3a8c107690ccdf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b3a8c107690ccdf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b4be115672260da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b4be115672260da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b4f76f5768822e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9b4f76f5768822e5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9baf8f294340c084.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9baf8f294340c084.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9baf9fa30c645da6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9baf9fa30c645da6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9be535237e3b31c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9be535237e3b31c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c3e9886a3146fca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c3e9886a3146fca.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c4c504f613a7fba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c4c504f613a7fba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c55abd4638f4f29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c55abd4638f4f29.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c66746dc14e5eff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c66746dc14e5eff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c86ba32e9d24781.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c86ba32e9d24781.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c876532db5e80c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c876532db5e80c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c8ad02d96ee45b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c8ad02d96ee45b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c9a6b7a1aaa8a51.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9c9a6b7a1aaa8a51.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9cd5946f7692814b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9cd5946f7692814b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9ce4541750b73d9c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9ce4541750b73d9c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d1ec8b6918a412a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d1ec8b6918a412a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d2c2e6a68fd4924.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d2c2e6a68fd4924.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d31117806869f61.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d31117806869f61.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d508041e73ce151.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d508041e73ce151.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d65f7a57c1cf7c8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d65f7a57c1cf7c8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d7a01428863ff24.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9d7a01428863ff24.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de05d32b8593e37.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de05d32b8593e37.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de104cff8dc9d40.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de104cff8dc9d40.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de73f99fb81c83a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9de73f99fb81c83a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9e1cd7282f8264bf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9e1cd7282f8264bf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9e264e2df2eea3b4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9e264e2df2eea3b4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9eacace06195cd0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9eacace06195cd0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9eb608ab8c05b203.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9eb608ab8c05b203.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9ef0b12ce3477464.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9ef0b12ce3477464.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f36d4e12a076aae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f36d4e12a076aae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f62bd91c69c17c9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f62bd91c69c17c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f850c02e6986117.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/9f850c02e6986117.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a02ff4fdcf0f1997.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a02ff4fdcf0f1997.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0594b1ac3acf013.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0594b1ac3acf013.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a085a260ab444401.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a085a260ab444401.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0a3a36e4981a050.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0a3a36e4981a050.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0a8057ef7c9271a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0a8057ef7c9271a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0af9526a42e108b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0af9526a42e108b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0f3cf98d77b7c77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a0f3cf98d77b7c77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a189fe39bfff5b67.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a189fe39bfff5b67.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1971f8bd8fb161c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1971f8bd8fb161c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a197770b3c196078.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a197770b3c196078.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1ea94b78605df34.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1ea94b78605df34.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1fd4fb148084c10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a1fd4fb148084c10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a22794625d1ddbed.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a22794625d1ddbed.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a23f8d20b506e8df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a23f8d20b506e8df.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a243009c1071d816.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a243009c1071d816.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a262f1d481e1aebd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a262f1d481e1aebd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a28641ea85cf5d0b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a28641ea85cf5d0b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2920c26a1056d99.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2920c26a1056d99.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2c0397480aa3323.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2c0397480aa3323.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2c2339691fc48fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a2c2339691fc48fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a318c24216defe20.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a318c24216defe20.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a330c363172e9dda.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a330c363172e9dda.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a343eaa73cd020ad.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a343eaa73cd020ad.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a34623591a934713.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a34623591a934713.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3b052b035bf712d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3b052b035bf712d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3c1091d32f03fb9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3c1091d32f03fb9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3fd4f0bd0e45a3c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a3fd4f0bd0e45a3c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a4036081836a10d4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a4036081836a10d4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a407e073f20e20ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a407e073f20e20ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a431a12eb30df1e6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a431a12eb30df1e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a444e16b54f244dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a444e16b54f244dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a448d128235370b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a448d128235370b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a4563c4b87cab94b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a4563c4b87cab94b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a45b0634720eefdf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a45b0634720eefdf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a490ca858105477f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a490ca858105477f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a50099e05848f1b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a50099e05848f1b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a50cd1890d4b38d9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a50cd1890d4b38d9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a53244e273029176.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a53244e273029176.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a55063a38672aec7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a55063a38672aec7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5555f9bcf9742d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5555f9bcf9742d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a57567c476ccb3ef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a57567c476ccb3ef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a595d4ea2782572c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a595d4ea2782572c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5c57e373fd09953.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5c57e373fd09953.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5cfa700afe2aaa4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5cfa700afe2aaa4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5e11e007c709545.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a5e11e007c709545.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6075ef354878593.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6075ef354878593.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a654216ee2fc9223.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a654216ee2fc9223.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6768f6d82ad1f9e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6768f6d82ad1f9e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6b6433d7f638f59.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6b6433d7f638f59.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6c17a8768bd9c7f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a6c17a8768bd9c7f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7728e47267ab914.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7728e47267ab914.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7b21c74bb66df60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7b21c74bb66df60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7b5a9248c588097.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7b5a9248c588097.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7e20d025082c4fd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7e20d025082c4fd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7e4c59afecada2e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7e4c59afecada2e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7f67c814870bfe1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a7f67c814870bfe1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a816926f075e8bdc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a816926f075e8bdc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a82f0dc0cf24edb6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a82f0dc0cf24edb6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a8cee208ba77c8fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a8cee208ba77c8fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a8ea1d4b6c6b05f6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a8ea1d4b6c6b05f6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a90586e090a97a09.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a90586e090a97a09.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a90c660e2b317ea8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a90c660e2b317ea8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9173a2c68234e04.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9173a2c68234e04.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9253dc8529dd214.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9253dc8529dd214.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a953f09a1b6b6725.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a953f09a1b6b6725.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a955ff69fd28fa60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a955ff69fd28fa60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ad8520a2e22ab1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ad8520a2e22ab1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ba095a58c1ffef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ba095a58c1ffef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9e03a27f01196bd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9e03a27f01196bd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9eb9428f0dd604d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9eb9428f0dd604d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ec49065c018076.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9ec49065c018076.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9f40041b02dfee3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/a9f40041b02dfee3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa09e79f9995606a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa09e79f9995606a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa0d1ff68c05548b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa0d1ff68c05548b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa44f3946d0203e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa44f3946d0203e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa5c48c8a4731cdb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aa5c48c8a4731cdb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aab62127a6518f34.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aab62127a6518f34.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aac99b5faae84242.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aac99b5faae84242.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab61fa17231fe8fe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab61fa17231fe8fe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab6eab73187894e4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab6eab73187894e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab7cde38046220c2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab7cde38046220c2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab7d8b6d94bf4adf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab7d8b6d94bf4adf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab9100049f837356.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ab9100049f837356.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abd01bd892dadf61.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abd01bd892dadf61.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abf9bbe120578cd5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abf9bbe120578cd5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abfb790f459c4563.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/abfb790f459c4563.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ac8a386034da0887.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ac8a386034da0887.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/acc97d718e438120.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/acc97d718e438120.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad272c0888f97456.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad272c0888f97456.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad3eb8cf6870dad1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad3eb8cf6870dad1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad60f30aff161861.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad60f30aff161861.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad6a5eede83e248e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ad6a5eede83e248e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/adc9b2891d7add59.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/adc9b2891d7add59.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/add2322889f8dc19.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/add2322889f8dc19.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ade6b4aae591d793.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ade6b4aae591d793.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae13cd8dfa9d8a72.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae13cd8dfa9d8a72.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae3d442a42cebc60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae3d442a42cebc60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae61f1ad98aa107a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae61f1ad98aa107a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae65b449c91ff7ed.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ae65b449c91ff7ed.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aeac5756adcfef00.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aeac5756adcfef00.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aeb1d5984441ba8b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aeb1d5984441ba8b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aebc66e421c95c2d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/aebc66e421c95c2d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af21d1bcb0b28db7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af21d1bcb0b28db7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af396dbd7ac7387c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af396dbd7ac7387c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af79779bd3de4ca4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af79779bd3de4ca4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af8552b25900f18f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af8552b25900f18f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af9b0acd50c5468f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/af9b0acd50c5468f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/afce04ea218d7e4c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/afce04ea218d7e4c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/afe462afe9a83cdb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/afe462afe9a83cdb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b014ef0d28bad78f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b014ef0d28bad78f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0307c81f6ab9d78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0307c81f6ab9d78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b03defd664ed2b89.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b03defd664ed2b89.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b044482994a13a22.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b044482994a13a22.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0793e4d885f0d5b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0793e4d885f0d5b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0972aaf476cf4e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0972aaf476cf4e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0bcad4dbaf1dcd6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0bcad4dbaf1dcd6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0e0e4a38399762e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0e0e4a38399762e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0fc0ea84ccfef74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b0fc0ea84ccfef74.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1169e2d11f68851.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1169e2d11f68851.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b11a5ba486985431.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b11a5ba486985431.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b11b4ca186c00769.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b11b4ca186c00769.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b15eae5831ee6aca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b15eae5831ee6aca.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b18f1a9e939fa991.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b18f1a9e939fa991.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1a6c060f66a6009.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1a6c060f66a6009.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1abd92764c863e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1abd92764c863e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1bced3226ab39e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1bced3226ab39e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1d3257167258705.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b1d3257167258705.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2107a5a146de7ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2107a5a146de7ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b21555967f479246.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b21555967f479246.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b250fdc1e8babb18.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b250fdc1e8babb18.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b262f0122048b5cd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b262f0122048b5cd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b292867ae7e302b9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b292867ae7e302b9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2a2f977c1f21ae8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2a2f977c1f21ae8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2b989a2e754fe73.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2b989a2e754fe73.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2cae20d338037ed.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b2cae20d338037ed.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b30c33cf884308c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b30c33cf884308c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b31247ab87d9605b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b31247ab87d9605b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b318e47ecdde6069.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b318e47ecdde6069.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b32a27bfce13ce6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b32a27bfce13ce6a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b34c748e7b1dc128.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b34c748e7b1dc128.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b354a315eb58e863.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b354a315eb58e863.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b3fb7024d1d348b8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b3fb7024d1d348b8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4091c3a6f17836b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4091c3a6f17836b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4641430dbbab66d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4641430dbbab66d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b491177c89555c01.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b491177c89555c01.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b494392833cf30b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b494392833cf30b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4a368baa9338ce3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4a368baa9338ce3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4d1ef3b087349a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4d1ef3b087349a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4eaaae735ed81c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4eaaae735ed81c3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4ed6dc3dd75cf35.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b4ed6dc3dd75cf35.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b50d9b73517653f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b50d9b73517653f9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5196483f90f6525.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5196483f90f6525.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5d6d6c03381c412.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5d6d6c03381c412.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5e283c7c1d06705.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5e283c7c1d06705.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5ef534865e23f30.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5ef534865e23f30.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5f2e5e7a8b4deb3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5f2e5e7a8b4deb3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5f8ae8a093726fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b5f8ae8a093726fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b629a777e5b16efa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b629a777e5b16efa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b646ce0bb20a3ebc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b646ce0bb20a3ebc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b674e595523d98cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b674e595523d98cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6c490b51fd177df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6c490b51fd177df.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6c5a5daade3c470.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6c5a5daade3c470.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6df9d60208b60fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6df9d60208b60fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6fe0647e7244ced.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b6fe0647e7244ced.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7055e2e549bbfa8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7055e2e549bbfa8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7112b4a725e8341.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7112b4a725e8341.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b72100d3f197437b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b72100d3f197437b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b781c287835ee33c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b781c287835ee33c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b790b628215730b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b790b628215730b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7d80aa94b12c100.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7d80aa94b12c100.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7e2118d13e6028d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7e2118d13e6028d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7f317bd0c3e437f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b7f317bd0c3e437f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8282be811ecc302.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8282be811ecc302.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b874e97e21fcd8f3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b874e97e21fcd8f3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8b9d2ff94769ca7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8b9d2ff94769ca7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8c247356586c291.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8c247356586c291.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8cd51fff8dddfda.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b8cd51fff8dddfda.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b900bed457a8cc32.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b900bed457a8cc32.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b935c5ea03967fc7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b935c5ea03967fc7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b9417456aeccb8db.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b9417456aeccb8db.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b967942fae6c1c6c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b967942fae6c1c6c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b99735f61c43414d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b99735f61c43414d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b9e151ed1ce9d494.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/b9e151ed1ce9d494.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba129e7cfe7f2cdf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba129e7cfe7f2cdf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba3470d0c2f6483d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba3470d0c2f6483d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba854cee8294faf0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba854cee8294faf0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba9c5c0e4360f7f7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ba9c5c0e4360f7f7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/badbbe6fd611e348.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/badbbe6fd611e348.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/baeab34db81d0424.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/baeab34db81d0424.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/baf158e4a51e7f78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/baf158e4a51e7f78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb11674074399d19.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb11674074399d19.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb253086cb8ad8ef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb253086cb8ad8ef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb2e872228192351.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb2e872228192351.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb6008ec410d5f0b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb6008ec410d5f0b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb7208bc9b5d7c04.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb7208bc9b5d7c04.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb943977ca081dd9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bb943977ca081dd9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bbd1f7be0d2f7758.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bbd1f7be0d2f7758.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bbf3f11cb5b43e70.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bbf3f11cb5b43e70.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc1b629b843ac4bf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc1b629b843ac4bf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc4e61019c77be18.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc4e61019c77be18.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc651cb42ec80af8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc651cb42ec80af8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc6c925c0718fe25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc6c925c0718fe25.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc92a9bd85e3b7e8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc92a9bd85e3b7e8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc94c22abd5e5a98.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bc94c22abd5e5a98.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcb2c4aa11238fff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcb2c4aa11238fff.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcb4ee6af432d47f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcb4ee6af432d47f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcd690b0d94ebccc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bcd690b0d94ebccc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd38b5ec527131a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd38b5ec527131a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd42de7e589183c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd42de7e589183c3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd55f6a83fe29336.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd55f6a83fe29336.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd6cd9b1ed5f6d10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd6cd9b1ed5f6d10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd8b8d78e36bd212.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd8b8d78e36bd212.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd9e245558e9cfa3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bd9e245558e9cfa3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bdd2a5e0850e029f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bdd2a5e0850e029f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bdeba4d28092dd1f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bdeba4d28092dd1f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/be244332b0e9cae9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/be244332b0e9cae9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/be71f141deb1d8da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/be71f141deb1d8da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/beb9bee0b87ac248.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/beb9bee0b87ac248.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bebb8a215e298c97.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bebb8a215e298c97.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bee4ecbae097d050.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bee4ecbae097d050.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf68939f97283e0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf68939f97283e0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf71aa8d2a6e7cc1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf71aa8d2a6e7cc1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf7e68e26f1fe125.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bf7e68e26f1fe125.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bfd0319815467246.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bfd0319815467246.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bffb8d00377f1d78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/bffb8d00377f1d78.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0287955a094d7d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0287955a094d7d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c033f8e9e326159a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c033f8e9e326159a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c09bcba81b071242.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c09bcba81b071242.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0b6d26469fc5f0b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0b6d26469fc5f0b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0c71b54c6320f10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0c71b54c6320f10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0c86aa734268a75.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c0c86aa734268a75.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c105ab5c4156165b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c105ab5c4156165b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c10987bd7cf853f6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c10987bd7cf853f6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c10d069785412032.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c10d069785412032.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c131c09291995461.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c131c09291995461.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1aa74cb69a2cb4b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1aa74cb69a2cb4b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1ccdf0d7bfc6243.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1ccdf0d7bfc6243.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1e76f82df313c32.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1e76f82df313c32.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1fa62c6187ba56d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c1fa62c6187ba56d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c23c55dc4bde9633.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c23c55dc4bde9633.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c245593913105c10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c245593913105c10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c2479ec6de850686.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c2479ec6de850686.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c283ad5215ec56bc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c283ad5215ec56bc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c32f296ccf4eb5ba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c32f296ccf4eb5ba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c35e2e6789901d77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c35e2e6789901d77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c37f40dc2de1036a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c37f40dc2de1036a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c38c52451544a949.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c38c52451544a949.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3a4296191b3dad0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3a4296191b3dad0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3b9b55994bf674a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3b9b55994bf674a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3efa022d3f0d5cf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c3efa022d3f0d5cf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c48176ed0e258fdb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c48176ed0e258fdb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4a56870409d236c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4a56870409d236c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4c2c4c500503c2c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4c2c4c500503c2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4dd65d127abebd6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4dd65d127abebd6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4e5ba39b44e86a0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c4e5ba39b44e86a0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c516b47853899860.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c516b47853899860.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c53651310d133311.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c53651310d133311.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c5647390aac5dc72.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c5647390aac5dc72.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c5fc41f29d1526f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c5fc41f29d1526f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c6434841995c7e27.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c6434841995c7e27.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c68410dd5223c15d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c68410dd5223c15d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c6b302aabfb05899.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c6b302aabfb05899.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c72bc38824dbc3d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c72bc38824dbc3d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c736d51bffd2f2c5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c736d51bffd2f2c5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7407b89707990fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7407b89707990fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c76004064a1a9e82.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c76004064a1a9e82.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7634f443e5add26.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7634f443e5add26.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c76f442cd5999989.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c76f442cd5999989.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7811c22518c9077.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7811c22518c9077.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c781d527899c10fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c781d527899c10fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7a526db9e21954a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7a526db9e21954a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7fdb7d7005950b9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c7fdb7d7005950b9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c81a6d79b3db588f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c81a6d79b3db588f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8214d4eac2500b7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8214d4eac2500b7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8645172c1476ea7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8645172c1476ea7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c86b18ff6bd924d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c86b18ff6bd924d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c874a119532869f0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c874a119532869f0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c88bb0b043f977ec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c88bb0b043f977ec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8e76e56eab8e6eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8e76e56eab8e6eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8f7bd937cb53b3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c8f7bd937cb53b3e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c924356cab0b743d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c924356cab0b743d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c95641b519b11d0d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c95641b519b11d0d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c9cc635455b8865c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c9cc635455b8865c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c9e23c44d1e24f77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/c9e23c44d1e24f77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca41e887e8e2ef06.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca41e887e8e2ef06.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca6d2f1047c88ad3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca6d2f1047c88ad3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca88ea01a2472787.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ca88ea01a2472787.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cae92eca7c1706c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cae92eca7c1706c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb3f91d54eee30e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb3f91d54eee30e5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb908aa78aaf2bb4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb908aa78aaf2bb4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb96794c493d89e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb96794c493d89e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb9dd2497ae03c4f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cb9dd2497ae03c4f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbb2063cc1b61dea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbb2063cc1b61dea.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbd22807875653c4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbd22807875653c4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbe5cfdf7c2118a9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cbe5cfdf7c2118a9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc2d5ad187fb34d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc2d5ad187fb34d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc37683d732182a4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc37683d732182a4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc3f94156fa7efaf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc3f94156fa7efaf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc50e5d9542e7ad7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc50e5d9542e7ad7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc6b56e06d784592.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc6b56e06d784592.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc8de41df36553c8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc8de41df36553c8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc9ebca0aedbb562.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cc9ebca0aedbb562.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccb67b5053157635.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccb67b5053157635.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccbdd11c4f133d28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccbdd11c4f133d28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cccd2146a30a07f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cccd2146a30a07f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccd48fd450cd7f2c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ccd48fd450cd7f2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cd4e733c5acc948e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cd4e733c5acc948e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdaa8cb703c8fdfd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdaa8cb703c8fdfd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdb4ee2aea69cc6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdb4ee2aea69cc6a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdbe994f8983c756.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdbe994f8983c756.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdf84803347d7cde.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cdf84803347d7cde.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ce54140923e0f54e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ce54140923e0f54e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ce9c422378dcdf4e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ce9c422378dcdf4e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cee72cfbc01c8472.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cee72cfbc01c8472.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cefb29632f940e2f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cefb29632f940e2f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf15b2d238ae27dd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf15b2d238ae27dd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf1b70e711badf53.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf1b70e711badf53.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf4d1494b20cddbd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf4d1494b20cddbd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf4da81e44849059.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf4da81e44849059.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf8edb21c8d876e4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf8edb21c8d876e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf9afb5240cbb67c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cf9afb5240cbb67c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cfc3be019a37fbf8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cfc3be019a37fbf8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cff2a3e73f8000f0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/cff2a3e73f8000f0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0672095135c9ff1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0672095135c9ff1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0a7dd318821e077.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0a7dd318821e077.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0e425e0c82cd27d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0e425e0c82cd27d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0f0c2f1f89fb612.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d0f0c2f1f89fb612.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d12081b0cbb77272.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d12081b0cbb77272.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1407a621bf7b0c9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1407a621bf7b0c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d16480e25c4f0b5f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d16480e25c4f0b5f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d171bfc2ea8ca0c8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d171bfc2ea8ca0c8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d18753921530c2c0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d18753921530c2c0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1d16b3e0bf9d21e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1d16b3e0bf9d21e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1d4700e1af0deec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1d4700e1af0deec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1e46687ab729fcc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1e46687ab729fcc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1ef580db2cfd559.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d1ef580db2cfd559.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d211043dfc071ebb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d211043dfc071ebb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d247d779a18d7b6d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d247d779a18d7b6d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d24f30784f0a2de2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d24f30784f0a2de2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d25815620424a845.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d25815620424a845.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d266e06dab85d61c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d266e06dab85d61c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d2e0a2c2705f545c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d2e0a2c2705f545c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3112eb444da943c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3112eb444da943c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d36b0d8b68822172.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d36b0d8b68822172.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d373fe9a2ae7d014.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d373fe9a2ae7d014.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d38e5165e338b3a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d38e5165e338b3a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3a65497a52ba4c5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3a65497a52ba4c5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3add4dff9dcb5a1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3add4dff9dcb5a1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3c22def263f1aac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3c22def263f1aac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3ee2f54399a8b88.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d3ee2f54399a8b88.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d445cc88bf442cef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d445cc88bf442cef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d44ade4cefb92d7a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d44ade4cefb92d7a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d44d0009906f81cf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d44d0009906f81cf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d46c6496d1c5c5e9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d46c6496d1c5c5e9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d47c1baabb4096ec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d47c1baabb4096ec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d486f1789dc19128.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d486f1789dc19128.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d48f5896df86e403.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d48f5896df86e403.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4dcb5c15f6e6e0f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4dcb5c15f6e6e0f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4f7040861f50b46.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4f7040861f50b46.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4fbbc006ea554b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d4fbbc006ea554b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5086e56cd79ef4b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5086e56cd79ef4b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d538cfdccd3e6602.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d538cfdccd3e6602.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d53b3f9b32a7544e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d53b3f9b32a7544e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d54ddc197a539187.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d54ddc197a539187.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5eb632710b31117.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5eb632710b31117.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5efc34b54222ce1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d5efc34b54222ce1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d62b9278e24d30b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d62b9278e24d30b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d680b1a02d138817.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d680b1a02d138817.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d6e246350f41f3b3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d6e246350f41f3b3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d74b82271c1e4d65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d74b82271c1e4d65.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7639fb65e699fe7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7639fb65e699fe7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d765a501771a184e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d765a501771a184e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d77f6f7f88a630bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d77f6f7f88a630bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d781c2331feb9a86.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d781c2331feb9a86.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d786beaad4e444ce.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d786beaad4e444ce.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7b32ca45198ffdc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7b32ca45198ffdc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7f9f871e14a01e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d7f9f871e14a01e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d808e4d6c46b47da.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d808e4d6c46b47da.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d8156bae0c4243d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d8156bae0c4243d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d88de6954dbaddbf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d88de6954dbaddbf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d8e2804c7070e20c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d8e2804c7070e20c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d90416848219a4f3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d90416848219a4f3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d99283d4429a50b4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d99283d4429a50b4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d99c652d36e91817.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d99c652d36e91817.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d9aff820e9d48143.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d9aff820e9d48143.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d9d18cf7e4d227b8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/d9d18cf7e4d227b8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da0587bbb0241a7e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da0587bbb0241a7e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da10fe75c013904e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da10fe75c013904e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da39868e529433fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/da39868e529433fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dabd3aff769f07eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dabd3aff769f07eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/daf610bf4e74c653.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/daf610bf4e74c653.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/daf9f36d7aa8a2e6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/daf9f36d7aa8a2e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/db05f212fb34a41d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/db05f212fb34a41d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/db2f14d28fcc66bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/db2f14d28fcc66bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbb2f61371e9dda4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbb2f61371e9dda4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbf576082f0bfe76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbf576082f0bfe76.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbfcd90913e74785.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dbfcd90913e74785.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc09b73091fb3733.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc09b73091fb3733.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc0b454c9d073fe9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc0b454c9d073fe9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc548732cd9e2d6b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dc548732cd9e2d6b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcb56ff9a50b412c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcb56ff9a50b412c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcc2f79decedaef5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcc2f79decedaef5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcf877cb5fdb848f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dcf877cb5fdb848f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd054f8749ae18a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd054f8749ae18a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd058d7606f06fd2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd058d7606f06fd2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd1e3b2390f81ce8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd1e3b2390f81ce8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd54882beec6e33b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd54882beec6e33b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd625eab6db5e521.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd625eab6db5e521.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd76c5617aec856a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dd76c5617aec856a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ddfa6a5c2d0edc91.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ddfa6a5c2d0edc91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de02b911aa9afee8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de02b911aa9afee8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de18963b292551f6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de18963b292551f6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de33cecc319473b4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de33cecc319473b4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de34d68bca68d2a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de34d68bca68d2a3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de4fdea744f283e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de4fdea744f283e5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de6815b3da3f5beb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de6815b3da3f5beb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de9f02828fe395bc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/de9f02828fe395bc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/decde93de1ae0432.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/decde93de1ae0432.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dee3002c9df0cc30.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dee3002c9df0cc30.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/deecf3c942be360b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/deecf3c942be360b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df0f611b98bc2fe1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df0f611b98bc2fe1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df46c1a86f352299.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df46c1a86f352299.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df652f5d4037cfb3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df652f5d4037cfb3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df6d0f6452ef6b5c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df6d0f6452ef6b5c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df6e0d0aa1973deb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df6e0d0aa1973deb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df79fa0fcdad6d68.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df79fa0fcdad6d68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df7dfe9d043470e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df7dfe9d043470e5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df98999f13c8ea8f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/df98999f13c8ea8f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dfe1cf1e0a41be8b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dfe1cf1e0a41be8b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dff229bfda7eaa60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/dff229bfda7eaa60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e00bf99507fc072a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e00bf99507fc072a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e014638978f7f327.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e014638978f7f327.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e01bfa1cf37cdf38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e01bfa1cf37cdf38.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e04be973ecef307f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e04be973ecef307f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e064b5bb3035e6b0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e064b5bb3035e6b0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e08ce6acfa0da3c2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e08ce6acfa0da3c2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e09879b5b8c562db.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e09879b5b8c562db.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e0ff86f74d53d2fd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e0ff86f74d53d2fd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e1f2f1873f2cf60a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e1f2f1873f2cf60a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e21b7f89deb68b0f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e21b7f89deb68b0f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e21d8211c11c0010.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e21d8211c11c0010.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2362d7744b441be.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2362d7744b441be.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e23bed44ef399b0c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e23bed44ef399b0c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e24396e8724d9f8c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e24396e8724d9f8c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e248dc80ca06db43.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e248dc80ca06db43.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2557e3ba79026fd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2557e3ba79026fd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e270aeb347f21655.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e270aeb347f21655.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e29890f8c47f5cdb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e29890f8c47f5cdb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2c9925bca843c9e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2c9925bca843c9e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2fdebad7c5ad3dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e2fdebad7c5ad3dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e30f363414d0d569.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e30f363414d0d569.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e375cc7e796acd1e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e375cc7e796acd1e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e3ff003a84058c0a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e3ff003a84058c0a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e42f1fff80e5d7ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e42f1fff80e5d7ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e4434d3500b7d66d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e4434d3500b7d66d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e46824918efc7eea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e46824918efc7eea.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e475399cfa9fd93b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e475399cfa9fd93b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e4f4b2210ae473c7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e4f4b2210ae473c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5467cde633db7a0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5467cde633db7a0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5993b4f3b7389e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5993b4f3b7389e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5e323ec7eb45e10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5e323ec7eb45e10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5ea07c45d58192d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e5ea07c45d58192d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6007a68fd7527dd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6007a68fd7527dd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e60a386d344794e6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e60a386d344794e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e63899f263ad657e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e63899f263ad657e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e64c13909e5a725c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e64c13909e5a725c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e67b82e752d38f30.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e67b82e752d38f30.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e69faf9a35b4e190.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e69faf9a35b4e190.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6c778d81515693c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6c778d81515693c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6c97aecf33d914c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6c97aecf33d914c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6de51ce44d03c94.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6de51ce44d03c94.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6e2208aaa1a31fa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6e2208aaa1a31fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6ee13b5a22bc51d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e6ee13b5a22bc51d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e736687b180cc9f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e736687b180cc9f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e747ae8093dace6d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e747ae8093dace6d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e7571eec3055bce5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e7571eec3055bce5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e782abf9cc12dd12.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e782abf9cc12dd12.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e79ed02095e9aee8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e79ed02095e9aee8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e802f4244422958a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e802f4244422958a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e89f6203113fa282.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e89f6203113fa282.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8a87fe34a5b579b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8a87fe34a5b579b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8d3b13cbebb6208.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8d3b13cbebb6208.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8da9f9ab37467e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8da9f9ab37467e3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8dfb220a688cba0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8dfb220a688cba0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8f2c5e4e4162eea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e8f2c5e4e4162eea.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9087a3d907b875e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9087a3d907b875e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9351e330982c2e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9351e330982c2e7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e93521b2f3992111.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e93521b2f3992111.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9516f04524bfc50.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9516f04524bfc50.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e962d5efbeb27e39.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e962d5efbeb27e39.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e98ef8ca2f2c49d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e98ef8ca2f2c49d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e991964f64e3162c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e991964f64e3162c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9eec32442fff33d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/e9eec32442fff33d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea559db9332fbac6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea559db9332fbac6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea5a6c6d80b762cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea5a6c6d80b762cc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea5db6e96646f126.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea5db6e96646f126.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea8a47522a16d60a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ea8a47522a16d60a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eab55b7136be7f19.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eab55b7136be7f19.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eadbc29f90291d48.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eadbc29f90291d48.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eae5c11a8e5c9916.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eae5c11a8e5c9916.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eaf763258f0e8850.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eaf763258f0e8850.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb04a26f03cafae7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb04a26f03cafae7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb4563f2d524a61d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb4563f2d524a61d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb4a4fbb9258f0cd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb4a4fbb9258f0cd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb5eeb05c9413b56.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb5eeb05c9413b56.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb60f0ea5780287c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eb60f0ea5780287c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eba023e4ca7d02a7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eba023e4ca7d02a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ebe67958c4265b00.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ebe67958c4265b00.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ebe91e70310b17c0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ebe91e70310b17c0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec0a7de2e4865e3d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec0a7de2e4865e3d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec1e11128229a8f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec1e11128229a8f8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec35ff3a6e86cfb1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec35ff3a6e86cfb1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec69d168232f082b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec69d168232f082b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec6f3e340768f532.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec6f3e340768f532.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec7040370077ae11.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ec7040370077ae11.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecb9e638d100c679.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecb9e638d100c679.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecbfb9fbb29bdaba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecbfb9fbb29bdaba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecde63933a9275fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ecde63933a9275fc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ece553b8cf379213.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ece553b8cf379213.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ed1422cd1ea60aec.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ed1422cd1ea60aec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ed72cfa41b37426c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ed72cfa41b37426c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eda769caeef9b243.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eda769caeef9b243.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eddf9ea834f02aa5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eddf9ea834f02aa5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee0cd1ad8b211ec2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee0cd1ad8b211ec2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee35638aa2101e56.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee35638aa2101e56.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee60396dfb70452f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ee60396dfb70452f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eeab82ba3f919f9d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/eeab82ba3f919f9d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef14b650fb8fda8f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef14b650fb8fda8f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef1da5898797c14b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef1da5898797c14b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef538a7a69a27b2a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef538a7a69a27b2a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef68364f3cb32f13.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef68364f3cb32f13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef8e13c88d8dc39c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ef8e13c88d8dc39c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efaa6afbe86aa6b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efaa6afbe86aa6b5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efb622ffc1176d3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efb622ffc1176d3e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efbb9e22438b624f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efbb9e22438b624f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efd9228ca675e6e2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efd9228ca675e6e2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efe762fd3125bc89.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efe762fd3125bc89.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efed7c5fc8f3533e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/efed7c5fc8f3533e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f01659cb1ab7d4d6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f01659cb1ab7d4d6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0a0d0a78141261d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0a0d0a78141261d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0af6e831bc8ec1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0af6e831bc8ec1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0c0f47fce11cdbd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0c0f47fce11cdbd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0f1a8b285e99d5a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0f1a8b285e99d5a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0fe1e4983bab085.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f0fe1e4983bab085.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1210a078ea694a1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1210a078ea694a1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f13b61b3c817ca65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f13b61b3c817ca65.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1534392279bddbf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1534392279bddbf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f16474a9900a4418.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f16474a9900a4418.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f16e7c6b8c9351ae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f16e7c6b8c9351ae.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f19bba04a186a7a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f19bba04a186a7a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1cbcbbf7ecb7a74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1cbcbbf7ecb7a74.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1d3fa96587a72ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1d3fa96587a72ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1f182f9f025a675.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f1f182f9f025a675.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f22268f1eebdea85.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f22268f1eebdea85.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f22f5bda2e36ef8b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f22f5bda2e36ef8b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f249a47b661bdc43.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f249a47b661bdc43.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f279d549a4a69007.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f279d549a4a69007.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2b5a81a4fb1ae38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2b5a81a4fb1ae38.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2c10e4aead3d24e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2c10e4aead3d24e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2fce77e32ac1e5b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f2fce77e32ac1e5b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f30ae36e1f3d7f18.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f30ae36e1f3d7f18.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3561e65319e2e62.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3561e65319e2e62.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3a7b9ca21e8b2b6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3a7b9ca21e8b2b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3a9b8f14aa8cd19.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3a9b8f14aa8cd19.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3c52ee5b9f2a5d2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f3c52ee5b9f2a5d2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f41dace578646f1c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f41dace578646f1c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f420d20cf7b47f63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f420d20cf7b47f63.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f433aefdc3d3153d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f433aefdc3d3153d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f497c3cd9f95d1c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f497c3cd9f95d1c3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4a16d8f274f112e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4a16d8f274f112e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4a3dcda763a5920.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4a3dcda763a5920.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4ce6b34fd53dec9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4ce6b34fd53dec9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4ee49509a5964ef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f4ee49509a5964ef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f50fbd570f6f1f75.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f50fbd570f6f1f75.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f533b7deab94e1bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f533b7deab94e1bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f565f5a37f3e8b42.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f565f5a37f3e8b42.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f59343c10fbacc2c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f59343c10fbacc2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f5d23ade7c4204c5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f5d23ade7c4204c5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f5f7b9c6b55546c8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f5f7b9c6b55546c8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6424ae04beaa0e4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6424ae04beaa0e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f64dea3db4f0c6cf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f64dea3db4f0c6cf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f65d67c5c833a76f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f65d67c5c833a76f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f695ccbe16a13535.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f695ccbe16a13535.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ad04b52c92a782.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ad04b52c92a782.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ad42a6889e0feb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ad42a6889e0feb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6bb7ea617f6db99.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6bb7ea617f6db99.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6da56a97a42ba28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6da56a97a42ba28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6dc6a645384e79e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6dc6a645384e79e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6e4477a1a5cbf76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6e4477a1a5cbf76.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ea6f9d51cd2bb2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f6ea6f9d51cd2bb2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f71aed5292f31b35.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f71aed5292f31b35.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f736c47870b225af.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f736c47870b225af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f73eedd2d46c9693.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f73eedd2d46c9693.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f74cc1c6c647ba17.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f74cc1c6c647ba17.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f774ec379b3edf9b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f774ec379b3edf9b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7968f6dbb16f558.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7968f6dbb16f558.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7a0ca6c4590dfa3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7a0ca6c4590dfa3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7aedca6db0ffe77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7aedca6db0ffe77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7b8a7d957b00908.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7b8a7d957b00908.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7c58f53ad249430.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7c58f53ad249430.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7ec64b1a498f040.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7ec64b1a498f040.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7f4791af8c2fe58.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7f4791af8c2fe58.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7f7a7367d043249.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f7f7a7367d043249.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f80b3f37518f5577.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f80b3f37518f5577.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f81c6e25c392cb4f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f81c6e25c392cb4f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f87ebb135b94ba80.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f87ebb135b94ba80.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f88e19853cd1f5eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f88e19853cd1f5eb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8d1e7fc8b8b482a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8d1e7fc8b8b482a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8f1bd1c79835eb4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8f1bd1c79835eb4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8f697b6f2b9ed28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f8f697b6f2b9ed28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9055e312ff01dfb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9055e312ff01dfb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9654ff73e102b28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9654ff73e102b28.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9d30884abed6dee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/f9d30884abed6dee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa0ab0d54aa61ec2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa0ab0d54aa61ec2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa0d1f301dcb8352.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa0d1f301dcb8352.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa2474122986d67e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa2474122986d67e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa3a422ac5eb440a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa3a422ac5eb440a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa66ec5b453b038b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa66ec5b453b038b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa81e833fb7aa8dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa81e833fb7aa8dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa93625b7ef94560.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa93625b7ef94560.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa9d531e693ab7b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fa9d531e693ab7b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fab0825eb03b6a38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fab0825eb03b6a38.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fabfa0923f41a7f5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fabfa0923f41a7f5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb090ade0999df03.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb090ade0999df03.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb0d2524b14c7951.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb0d2524b14c7951.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb11eea48ca6267d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb11eea48ca6267d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb1caac29f697623.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb1caac29f697623.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb4053e87be92682.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fb4053e87be92682.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbac0dbe859c0c74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbac0dbe859c0c74.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbd5c00fb9a8ab2a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbd5c00fb9a8ab2a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbeb722b1899febb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fbeb722b1899febb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc0553f41e0743f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc0553f41e0743f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc31de0e3da0d3c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc31de0e3da0d3c3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc7e61a6abb8db40.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fc7e61a6abb8db40.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fcbd7101de1f42ba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fcbd7101de1f42ba.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd2ae4e1826e7cc4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd2ae4e1826e7cc4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd5e8725ade87630.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd5e8725ade87630.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd62dbda0968cade.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd62dbda0968cade.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd7df16c8e7a1606.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd7df16c8e7a1606.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd8e929ff2958138.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fd8e929ff2958138.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fda0434434400baa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fda0434434400baa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fda3a19bc4652f1f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fda3a19bc4652f1f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdb48190577342ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdb48190577342ac.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdc6157b177b1b2f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdc6157b177b1b2f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdd43aa0c1021920.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fdd43aa0c1021920.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fddf7558176f07f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fddf7558176f07f8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe00fdd4077a680d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe00fdd4077a680d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe0e676c0a1fd298.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe0e676c0a1fd298.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe98796a19658454.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fe98796a19658454.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fecd04702250378c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fecd04702250378c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fed0f610193a739a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/fed0f610193a739a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff525ce4c06ad0fb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff525ce4c06ad0fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff57bfd780534595.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff57bfd780534595.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff6a489595174d2e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff6a489595174d2e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff6f3f5614bf252a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff6f3f5614bf252a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff7104779691b030.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff7104779691b030.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff83118ff400a800.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ff83118ff400a800.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ffa94b5f41feda69.js` | — | new | |
| — | `crates/rtc-swc/tests/found/fuzz/ffa94b5f41feda69.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/codegen-comments.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/codegen-literals.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/codegen-members.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/codegen-operators.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/codegen-types.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-attributes.mjs` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-01.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-02.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-03.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-04.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-05.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-06.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-07.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-08.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-09.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-10.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-11.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-12.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-class-member-14.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-default-enum.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-expressions.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-for-using-eof.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-for-using-error.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-getter-param.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-jsx-crlf.jsx` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-module-specifiers.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-new-type-args.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-numeric-separators.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-octal-escapes.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-setter-params.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-setter-return.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-01.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-02.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-03.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-04.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-05.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-statement-06.js` | — | new | |
| — | `crates/rtc-swc/tests/found/manual/parser-ts-declarations.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/slash-multibyte.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/020571ca4d534df93ca9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0225047b1f8f884789b1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/062860867dfc13a24131.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/09f3b6eed1b48725c040.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0a65eb322793c158f41b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0b269e565afd5db2c09d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0d22da57e14e7e1dfc15.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0dbe4d04ed78302c6c68.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/0f408633066876b37991.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/136fda72ef307ec1acd6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/13fa50f801147ed824cd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/1add34d88f4482fb9aa7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/21256797a53eddbff3ce.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/2180f4434492f08a917b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/22b8bc478dd86d4e7582.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/22eb8e665a5a56fce6fc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/25089848ccbd2272d6f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/25787b92f28e282d91b2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/27ac042cf0d064c18fbe.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/292a33b4aa4a4ee961ba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/2b9a79c6bd946caee6ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/2d9ffb10b28ee147d092.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/34542ef0a9846ccb8729.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/370054ec12d845398687.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/3a490a8eceb3b547fdbb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/3afd8ce751e69a9727c2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/3b3a0b549d5293b765bd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4049b0bf5695e01193b8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/425db716b18bd8e82696.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4552fd45c9c269436186.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4681f92abe83f72d3e59.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/477f7f744fb0f421fb16.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4961d577ffe9c72ecc35.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4aa938ae19c8b8efacbb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4b577bc83a438fbc0df3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4d434c1ee5e087916592.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4dce05c897a4c5aecdf9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/4e86a9445232d68cfcfc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/5306cb5f33e7af56c2ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/55cd649d7d1c74f1357d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/59e168c376ad4ad60f6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/5d9a84a973c163c8f21b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/5fe2fe3c0c658c1cc4ff.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/6142669449ec79cb005b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/67e9a197e6f831cbb3fe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/68842c93116fa52be790.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/6c3560ba3ca91e5d5edf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/6de370e80f6e209d85c0.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/6e4d0719b97943597bc4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/6ff6dca8cb062355cf83.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7031d47015b2724890d0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7324e4356a5b12385f5b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7785726a12efd6f6a034.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7a089cda2e28cbcff8bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7b39ed9340843af70e9d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7b5b69ffa1cef06f0a3c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7f19ad497d0347ab67a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/7ffafb7ecea768c90d2d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/8290843e210df28bba5d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/86bc3f0db11563ebc08d.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/888707adddbcf8143785.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/899a00c765768bb8656e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/89b429976c0c80315bf8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/8a904e661cc2ffbbc2d8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/8add666562ec3de89ae3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/8f7cc1d79e5946ad36e9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/90be9be7682c6025cb1b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/92b95caa3c541c1c3a62.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/92c9e1b40697ba177d42.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/94d6542a4b07d999acb8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/9a36cd3edf72e9da94cc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/9a4434c7c1e0b1452bb9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/9a50876deb33fe77c010.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/9f270ed33f217370a9ef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/a3a7a5966c91490bed33.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/a4a64c33e9f8768af044.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/a6259fefb2b08c522870.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/af42843b28d7aa328a25.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/bb30de10371c5d909449.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/bd68d83cc17f0efc0e3b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/bd870348bbea193feaab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/bdcc22a06791f2fc41e8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/bfcdd72431df2a39fe1e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/c6af4b045fb2bcc51205.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/ce1bb98cd3ede7931673.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/d5fee0f4af73e976fc13.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/d67be5c8a9997e424bc0.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/dd677ad9ab85c5dde151.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/dea4db4c9a63bfefd464.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/e1d8655ae84f61161454.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/eaa9daa0bfc02bc7598a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/edbe5b7f733081cbd57a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/eee16980e12600c95f9b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/eef639d11ab0cb46b3fa.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/f37aa6771d94cf482033.js` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/f8ee5d7ffdc624f14aa7.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/swc/fd2f2b2331eb8849e51d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/030fb37f1c1f2e1ae7cf2e14785e17c7b504e707.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/045d88922dcb27f9fab95dfa2b85c2676d5cdeab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/047775e78ab65e18d8bb41748e8695a5f2450f8f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/058583eeb46d2e36baaef9aa09512da8929bd53e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/060ae014ea6847f190aa8a9b0dfb93040b2c2e95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/064f560341c7d3cc78c08cc7f1b8ee4c81362fd8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0677cc0ba070a7e519c45d8da21c0762dcb0a46d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/06825f50622717c275fe3d7a4a9f36a606d0b9bf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/073aed08a4e75a0db3598bcba57125bb480308ca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/08c0a8b55dd6471bddbe1b8b1df6c602d589e85d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0914a061b61992c46ffcc1cdabd65933aed8ad36.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/09701ba5bbfac2280abb797b39f6d4eb49b79da6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0a62a69cc5d22b1aec96a9a9da8327e0fa832dca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0aa3e9e4205b4f7df8b4464bca734acd3f6db3a8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0bb7cf67f103ab297baaf22705d6660fa5508a83.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0e54307e10f6e952a868f0d99f31e52e0aa3c122.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0f0afcf904e6453a9a915b18027e5f365e41bae3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0f1bd0a4d21152761ff1057aec93d6cc70d2e4bb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0f2114ec1285223c405252cd5494ae76a0c4fca6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0f511c9c35d85ac0247043af1bd6455ae382bf34.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/0fd9cbbabb2074f78ff02fd88ea91a7492208406.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/13079e1f77ce475f01bda20e26c5612470be7f95.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/149d91f0bb84fb0fefbf9bc351a3e27138657e93.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/15da19e8d78c53069ffa5299322bb9007874fe24.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/166660790e3155d00fd91acbdd70110e62240570.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1688d2bda71caed58d54338b6cfa7d71431ba492.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/175095acaecca092d285344e0ffd342904ea153e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/17b6a3671c9a7c87dcfc0f842fc39a8c3e4dd08c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/19f2f3ef38584271b233d8d806d7d6a54b26df60.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1a2876f9f59bdd77096ff8651cb9d56703e7e3fe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1af671aff41ffdd2443b2590d97ee02d3f03fb45.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1b7af0a4e4b10509166cb085bb2ea255ea0128f4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1f57eeae2c854ac09cb59ab02a146134ae1ce869.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/1f7758fd0df9fc63e079ef56e153e51b71e44180.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/203b850185821c2a558a1abfe90060843ed5d8ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/20d093c27dc9b8a105e92fed3ed4d7604fcf0008.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/20e30dbcdca89430f58e6d13fc602eec04473fd4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/215e1546806c4bb13deb727a0a3931209066eca6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/21b9bf19ea1e688bf322e86d75e6e178149a48f2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/21fc612a208dfd6979db273c95867fba24b20dae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2280a8de38d72f41ccbaadeb9e4decc617cefb7e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/22a4a1abad34982706840cd5cb2260871af0d57b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2387fda97b8f9da99603e253b2b20e4ecb54b41d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/24110954887e555469eae175d77dca5ea5922db0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/24707f6f2bc2f3b9b8833165b8dbe8c44ea9c3f4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/24eddab6f922d58310080042fb88668017e408ba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/26aeb37875f6252eb1c867a95eb6f933dcf67770.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/280b98f85e049f65eda573464acc88d41cc29ab9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2d8f1df450188be69249ad8ee4f29c42f8213b0c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2e04a1bff69e9d47a0afbba3900fe63e9cabe4c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2eb82369a5e0ef52a392af963acb8ebe163b0ac3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/2f7e181884d74c53c34da7f7eca81fdf2bf77a4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/30281fe587f6b9b12789969110f51ea67cb3fb8c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/306e25250f1b83f97a12fd7cff0894d51fc916ba.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/31e06b9eec58df2f124b42af2183dba561723c38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/320363e7f06f9a9b4f2c7db1279d2dac4d60e475.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/32c9ad0047b51e018bf014189a2d5a3c61482eaa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3321cf12c4f35ae7a6055dd2bf0755759c7a1eb4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/33f304a4edfe78b9f0640cb9b9f063c435eb4d28.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/35b2e66090c9b731f8df8ee5ed50d9e5b6ac2dc7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/372a72da6d58bd540ccf6c1191df826adb0bee76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/397cb94c32fe0131af1e46150e626546d4702167.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/39f42bf171b5655a9bfbea9b71430af2dd71b546.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3a668a339627e5cc0d783e07c90ff039a775f078.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3d1d8ac51ae72406cef0287ee29cdae9b151447f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3d647d368e4cd43be1ae5867be34e6c78f4c531d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3de1215bf998d55b5cfcd193bf25895e4af5a029.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3e1a395e96fb15306866cfe0a2fb0ea651fdcd16.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3f3f28ed57d7f11ca5b8c8c65ecc3b4f7df5936f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/3f62bb8ed2a1a7408ed637d78073b4881b6c2c9d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/40667bdf421ed84a201599fb3b911f2ec0b9148a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/40de7e4b481216552d00c4df301a9e81bf29103c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/41cf8e64e2433e6da9eea34b31ceae6a4a2b0391.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/432630718d6997bcb9651986eb2cd9e4b6da089f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4596064a7f9da6fe9d42f82828dcf9095c87f68b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/45b316d30824fb3db766ceaafbf656eff3c157dc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/45b67341ba148cb45bc6b86008866c8752e26c34.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/46018d900f2e3819d2d3b47818cbe64bcd1db68a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/48586d5b20d76720a3d5fb705cf89c0e9889781d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/497f15b129ae4de638c03eb9f7449a9399c8826f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/49f12fcf1c27fbe605a4c2200bd661bc02d02a38.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4bd50f0a3a5d5090da8fb81b8e62f115a6381e15.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4da07543b16d4c2bd4b1e6c08ee4b8fd2e033a4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4ecb26bf48c56abfa87d70b85802eef13a3b0512.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4ecb8b45ce0e0c44466694e3a4eb1d2d8d4f5b30.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/4faca97315fe5aee65b88499001abe99a8a18d17.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5040366eb04fc7424872c5c998f9f1d4abfc7557.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/50f711ce5a756ee42e67922132b6e62d02597460.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/510027f2178c6d72f10268b3f2e7ced3de8a6a1d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5251a90753d8882dd95c06c9116172f902827378.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/544260e834901b092574972edbd59a28fce392d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/55202afa042c2f91ed23785487d6dc68edaa5472.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/57172f5961082bcdd45cb0199dacd2083b9411de.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5755746c1535fd7f768846b4af7cfae645a8bf83.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/577d1f296fc71cabb530ee9a2e106ceaa06d241b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5869832d58662b51b51e83248df0b1f36369e259.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5a3360b21d0a1fce097332bcbd2f5d93b29f5f6d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5abeb251544107068612f95b974ec5d712576a88.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5b87314fbdec329dcd4ec7f75bc0aca9be9952d1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5bf6e36a1d74d51f88cdbf2abe0e2f5dfac5f221.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5d2f96194b30f0cae5d67fbc3998b928d6384914.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5d614d2b292b0645d9c32e8f8d183a5b36ddf136.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5d96d095a9b5daf0a3cbd503763ff5d7e507b638.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5e4e24e8a95058631c8502a17cd590caed387d25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5fca80d6a5f4601ac0342d428d39c3384716499e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/5fe2f7baf124c8291e0ec6728d381a2f3780cda1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/61f9ee0c9c78aee029f4a1bddcb814767eb11914.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/6248dc16163411df8169411f5b3cc0667e678920.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/62c2fd5798999e34e0c18e9fcdf3682007569a20.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/6394b7b7c9c13737494ca1dc3ee7de21cea08613.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/63dded41345198838bbad65fd9f787b442a023d3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/649752909fe745f8feda516b78fead21e254c793.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/64fe16826e1baecf50be391505fe6deb5eb87ed5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/658227d5d536600ffb29c18e94dc84737ea5f99e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/65f3bd99866f74a226af82a5c16b4a0e758ddca4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/66029d1950b2b6fb9ea0c1e6cbd9e90acbd89286.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/665aadb0b353cacc21975222f40f5a9c658c27ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/673b783452c771e6bce60e856eda2ab51739cdfd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/67934b24ff682daf7965aa324b8e9412aa8be781.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/67b78200f8b1adade77d1455372af01579b9ab45.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/691af0f2191ab390e5d7d2dfa1f3cf3a24355d7b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/69e56a11c79c9d2a13d51aaff6cbd7a2dc576ec8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/6b19a3c3c79bb05ccbd21ba01ceee4e623fadeef.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/6c223e0b8bb913ad06af494fe99fb21e15059fa4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/71f6d1c1013205e5c7637746e901724cfd4d60e5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/72ee879f182e0fe180f67d0eb10e17e509f6a882.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/73e3e2022daa59a840d890936f5f960c0b5c98ca.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/741642673a4669279c38d6745af232916dad5dbd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/74473bf3a4a89c99ae45718eb0b84ed67dba1ede.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/753edcd87177c77c8c7775cf65702eefdf19a14e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/758896ef422054d7e6e830cb896fb7a481822325.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/777a31dbeae28b45f76c3052fcc6124705ac8002.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/78ba883f62e998b4d237690f5bba7481ccb8708e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7b593aa6270c7aea4ae6ac4252dcc2ee18796566.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7be0441304bb46d3797f2552fee427bc8abf01a3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7c3d868747da37f09a729d4d6dfb8d8aadfabe9d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7cc5f8c7dd37e992f919f0d44d80180c519a90ac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7d1bdedc6c913db18149b4e55fbacfce40792458.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7de0c97b3717a69bc72c0e125dcd82fe66f22340.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7f555ba27cb182999c62788374f0228ad8f9ea67.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/7f7a76684ad77431f92bffa1cc6caf1d776f6cfe.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/80077c27b4cb75f8518ece704a11d18f6f14352e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/80209ba95ceec3e0c7cb6dff26974f20c0c5aa74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/820f199e23c41a3d82559b8f4205ed019411ad42.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/83897cae4af1a412e359c2de463700864e5cacd7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/838dc5c8ab5dd9fd4480af6ab44ecd130ab2aacf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/842fbd3305d5805a7d44bd743e760761aab4aeda.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8601e7c3ee460f8eea8523c740a52ecf422a8b00.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8a8f8112b3cd37cbb77e498556fb4c6f401ecbea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8bcdb9795bfeabe700a338ec060e94e1764c55e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8ce34a1a9374fbfa9aaa7756685df182261ff27f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8f65e93a2fd4e115e8cee9f1f773a67173466005.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/8f7c0782161b4ce257e198e2701ece2ffe78f7e7.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/93ecdccd169fdbf51cd788f66a2616767ed5012f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/941a5bf119cdac1988e36c32c9730ce4a4b98ae6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/94b60853f2863d01ab4bd57af15801a5f150b081.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/96a8fb947af429f2d2c1c35a707e96b85436a47d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9709317807229c8d8756a2d813c5758c36464209.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9a4fda35d1269ab2d665e8b0b5aa2f7fe8569391.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9c31ca4341faa19080f9dd8f32952923c8c5faaf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9c3f839197c3c8f226ea0ed3636f11322e0d742a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9c58ed414821222fd01199a13ec7fd8ce0cb376b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9c993523313dcc4cc3f8279ff073ea340684cc29.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9d0f50bc0a331bf3f541ef63eb500fcfea06bbb8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9d5569bb9de480073265b80abb486f42ede628d6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9e99c8a88c61de6289a25b613241649cb6925afd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9eb050633239f5fe25dbe61c06b040838fe3bb63.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9f04576465eea0b2b739ba01bd4b89d3d1807f6b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9f27f780cdb775b8c0ecace14d16e132e0f21dfb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9f62e818feb7156a4d4f5440ad287758d8fc8040.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9f810a27316b4339c6e54215505626adf2dbe180.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/9fad7013ae2f716cb1664034a8d3859205af3d74.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a04c3ca96cff71dbac141c8266fba56d5bb3997c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a2ab0106e21cf20719e947736625d7f4ecdb1222.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a349a90ae1aff7f15862f8115188c6ce87b97b4b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a34ec315f6f9a73ed59feff894c7ed8354ea4e55.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a362a960d03c14cc368ce69c167d80001bd6d317.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a3e4ce9e9d2454486beae98fe50519d01c731931.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a6949a2d3b1e0cd49e14533505c8332be16191f8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a6b3662a2e259019a043e80845f602607ded3b58.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a7f383fed590199550d6e21d25addea4459b94c3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/a91c63d89baf71ae0b0397d3d2975d763182a024.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/abef7a794d1caa6d4fc3189458718e5e2b575108.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ac9552b835a6c808ffdf230a731a2b01865ddc23.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/acd21decd65e8e9c80b5184b3a68ade16b548032.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/add247329303e14c8e04a36657f108aef3989114.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/adf52311c96998616d586cc902f328d86a74c9e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/adfb4d2e16a21280fd4ae878d4deb8d46861b115.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ae2a35c8739087f5ebdddef502c42ea40a3c7c3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/af6abccedfa3eedee7f42848cb036d2feec19459.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b00c26cc0c8f6e9f0236f86c8494860150b932ad.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b0bfbc675b0cb2970c5ea9d88ea9d49a6c9ecd3f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b134d88996045bf8fa64715311135a4dd9fe1d5d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b2c47127f99afc81f7f6ac05ef878c659f5fae6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b2e404af6e70cab5b16943d73420030852421f65.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b4758fdea99dee487dd70a233139fcbd663b4bc3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b4fe5457a9e96e9b8b43e1da8f58766d2964581c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b5da03ab215a724a6e4f05096eefe05aab74259a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b679d5b3d5ef85194a641beabf85876cb65d6f04.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b7331a56816cb6b549ef6f6e11bd704abc79cefa.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b7b821e191262a6ce9f0bbaad4e7013dc233c698.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b86a35c1859e47c01c6dc3ac38caf547c7264eae.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b8aa745968eaecebb7af4e33412db06e220a684b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/b9e24a07707afc275b10903b391d50be33a8fba0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ba844ea9271eafad4f038699e1d97af7e0d884f1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bb08a24e101c7d98df7e46e7175763ef7b73da6b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bb661e009d4f3277697005d41179c41933a8b244.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bb77f9c71c3b5c614b99e7fa3c36e1d48e133e77.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bce848d704583b97f63f5181caf96cadd41a201f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bd2ed713355e09e1b56c640ec61d7f1f84985655.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bd5886dd0a2e13daf0a97e34fbe3ac4d97b1b5e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/bd99f6de53cc7a2812060c3035ee50e374dec0fd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/be1e8114aa44254e5420fb6715d450416cc1cd87.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/c2ebcc03e1d6545b0b0217d95e31321cebdfe51f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/c510a6f8cdd57eeb970a98ab011bc844bc232b6a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/c56dd0f3d0148fcac9fe3cb148a36e0ef2004038.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/c7820fcf444365387c092434fe7a362e06c0af92.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/cb2a258b9d004181e80406bf0dad3c75ab4ffe6b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ce265920cbd74d9cb7ceea6e58c69e12414acfcb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ce81a2339a3d8a9363698a9bfd52ab1af66dccac.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ce9071987e1d0607a231cfae8c5d193dbf8d39b5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/cecb46f7a7ed0744c4d49955700ae0422b879157.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d098aa7300c2043f76e158543212cbb7f526b49b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d12ea6e0ac68c3e42d556397216c8bf1229b20cb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d1fe4c149dc946ba20aecfd3d8cf2ceac59cd4bf.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d225d527076be2eee17df8664707c6d4b3083c87.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d2f4c41edf950abb8d55aa5cb0f2cb1941db94eb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d34f6b8ccb69a13ab2c344c01b88144f5e4fa200.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d5fa752eb9bc764e9e3d54f26b274eb3b6c88e9b.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d6173e81033fc5e295bab87159465eea9687c427.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d67cf28424cf376f84d53950100ae7e9850966df.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d7edecc97d6d11fc20ad63678b8a4be996c3751a.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d913fcdebe9f54ff174d39301226cc0776f62fd2.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d95ba90dc0da440acc2fea32e23f48cb685f0a3e.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/d978cf345e574caf854b0569f1a11a424316ba7d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/daea0320b0ddb6f55aadbd8566aeadd16efcaeab.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/daf3e9d8f714d070d741155ee6e2e2b0cf74e770.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dbc6b7be6e51c35ea534d23b82b395f27f989fe6.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dc6dc8cf431e689d5409a7ebb4740de845c003e1.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dcae15fd1cbc6627ba1082362780a755d1df95dd.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dcb73ac20d74c291f26882de8be32a3bb005fcdc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dd10034944fc7658f34bc16a9391c8217376fb25.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/deaab8e08773f2f0adf6cec0233ed8aa4445d8ee.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/deaf4e6404a8fc5a643a32afc88121b1cb109406.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/deb4336f0eabe43a96f941ac83fc0ccdbac9deea.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/def43bc0aabe80d1ef26288000c47e173f942182.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/dfe08b192b431cc9782d1208c79e78a61fc5a9cb.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e06aeaeede89a964d1939eb6334e5b91b9344f14.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e235a30a1803a594eb795cd71cb8ef097066540f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e342926ca1e2604a55f220e07b4d0fed56cc708d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e36383fcaa2d194777796cb9c837bd1a34fd8843.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e4d29cc9b1dca3aaf10c146782588bde4cabd2f3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e60a5922df1fe14d588c406d6dc869a792af9e67.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e60fc10fd20de970688525e28b96af5d59aa3392.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e8e80627ec7b81473ea9d63a13e87e69f4737d49.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/e99e96b5610932f8e83ea22a08bcc1ee016e181d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/eace85c466d6058c27120c0a90d428fbe1f2a1e0.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/eafdb05cdd14e8a2dd325cf86beadcf0d0a85970.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ec7710b39148958b6aeb0173070b128728bd919c.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ecfe31b5b1a42e2824cd20c8261e54cdb5ea86b9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ed7415c4337c892596597a0f77da32a06cac3b76.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ed940a199d7f42321a1bf7261385232dd8c237d4.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/ef77d45c18cd9b507211ff177b2f61f64b973891.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f17a82a854221d35c78d61fc0b2f2d0a8106959d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f1a8baaa010476bd80ca347d30ca221292f370a5.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f254e355444a0291bb657bf362e1139f061df85d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f261ed421f54cf610cacbe35b9cdb9e17131bfd8.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f438c84110a4ddb4eb46bd7680e79d1ffcafeb5f.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f558cd61fd7f0ab2cc5e444d4aabb53e2962a5de.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f75e5080ca9948fb23fef63a5c0efa2c90723a4d.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f76b1010148373a9caeae07388c54e2935636268.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f81245cfb82244cb7a62cc89286e348c2ccc1b10.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f86c5487890b9424c08035eb7971f80fd6c4d334.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f8ab7f52af42545d8196bbdf8edb6e52f1042039.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f978521a29f0fe26289690c34375da92129484e3.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/f9e79503a08dcd5168a19fff1a5c619fb0e15692.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fb24c38d2494187e59e944d0c2911e39d81bf7f9.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fbac333a7de3e879437b5c9924f692c4c1a9bb78.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fbb8cf20113e6ef368fe6a469eb9b2cac6464931.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fd20faa65f2ec189b20bdda330f651e755181305.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fd549531be64e93e863858655cda5f599b265abc.js` | — | new | |
| — | `crates/rtc-swc/tests/found/test262/fe76be49c4ec6592898d727b67afd9b7f0ccc600.js` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/01b05a8ad5fc5820cca8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/02ad17d4c28551de8d31.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0328fae52ce5bfb623dd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/03af70e9d622d89ac901.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/07561af68d6f40717a5b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/076ca449cb6c1acb9970.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0779bbf113f6d1e3228b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/09f35fff9e7ebf38a072.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0abc2265dd31ea35d2ad.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0afd0ae6d4d5205c2d76.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0bf69e2c4bbe9dd896f7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/0c099c2ea95b1a4945db.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/101c288172f0cf742613.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/1104a469d037eb4fc792.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/13a8abaa2b2755fe57e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/13cb1035eaea1e0e610e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/17053e032d4d06524e3a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/196c7bfec6f71e07fe11.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/1a6388f7f9ea2f0ed200.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/23a1bbf1ca49c14cd121.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/25016a4f69e7630d8658.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/254f867638c8cb44d5be.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/25f49586aae29c743328.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/264eb9e80cdf1c413b58.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/265acbc5825893035751.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/26bbff19e11f3325fd64.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/272e95168b496c02c9f3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/285581680588b96373d7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/29cbc20500d89ec0ee9b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/2c0904a06d3e8b0c79af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/2d8b323423395286f1bc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/2e8b2a6d011e0626b982.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/2f70c9f384287503fa13.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/2faab9de0bd98b91d803.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/3289a898c8d06029625c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/33b698bfb3e076a751c6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/340817559172810469c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/342d77b12ea5447e0182.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/3432d42bfe512fb8c72b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/35b02d490bb7849f3c67.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/3bf01fdb1d3f8b73bca5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/3c7b0e8d806a8165bd1d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/3fe412bad318dc4ce7b6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/41bdbeaa1e061299d325.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/434a0856c07d9c153df8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/438a153cf52a6b483638.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/43c4e60964dbde728ebb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/462d5d21ddf3957e94bf.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4658bf1ffbf16a59ab39.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/46692262b73c24b0df69.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4916e8095cb997961e49.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4a567603ccaf48c0719e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4a7cee893a533c0f9c43.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4cae7997aed8fb0cc9e4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4d20873e44626287e1af.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4d36dfda1bf10574644b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4d8610fc91c8f0973a3d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4e6ee55748a16a97c8a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/4fed9c58d42a1eb38a95.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/52d762b2c01fc10b8fc1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/5440577b941285ecd39a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/54c0d58a7ff210e11782.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/5b8fd3f66d4962106431.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/5bef65d11b20b5060e54.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/5d843f7899a584a9eaa9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/65d706aca41b75bda818.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/65e0a47bf43ef00f1683.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6682dd3da647b002d5d7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6706ae2e195322f59d52.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/675af469fdc0a6aba319.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/67a5b937f386e5584e91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/692187b7322f40ccdf6c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6b5018dd3c03ed708881.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6d10597497c14bcb40ee.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6da18cee174bcb74bda9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6e03b70de864fce1ee67.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6e69f6299dfaf469d9ce.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6f55a54834ca58eabc88.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/6f81784d6462aa5b18e1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/739175565931dda7707a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/73b3ce01dbf47dfa3344.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/74119e3051455f4404f2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/7538795763bfbdcdc04d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/77b31aa14c69e4696312.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/79d6203fd5cdf5d5de77.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/7db8544c2f7f72bfd306.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/7fe661a9f2b98faf98b8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8031358db139c86af771.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/81355cc21910882aba2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/83a794ed971d01fb6045.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/84141e83ffd458edb344.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/849484cc51f9418720d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8794e5acb67c8d74136c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/890f3718298e98eeae02.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/892bfb6c8be28f52a968.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/89ab0f923697e079f2a7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8a6c9f278d32ffe437dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8b9f49f0a7ae96f5c5d4.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8c0304240d63139d12fb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8c7981de27d4c0fb3003.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8cef29e267fe792ed512.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8d315da94e3e856a1c91.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8ea6e424e883fdf8c9a2.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/8ee2b9b3ad2bc0ede722.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/90a29cf217f1b8e3d386.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/92202cf218598832f830.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/93685073a9038e42ed60.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9385fe82b59479bdac5a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9721211092f164243f6e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/97c382dc577781309c09.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/988dbe7123f588cc5664.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/99babf9b3d6c7d4cd65b.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9b1d783618fb895b6f83.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9cea41c76d7927d219d3.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9fd122b6690cb968effc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/9feeaff3885667daae93.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a06345326a23296befbd.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a0bea5a3e7a3ddb2e606.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a1614e72bbf13d83cb27.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a45b794ff54166d7de90.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a6dd0ce1d5062f9c34e8.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/a7a98ea20d26ff5a4847.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ab68bf27b64a5a741931.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ab90297bb7be7a56233d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ab9d1691f2ca698c9ca6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/aba9642467d14d9ba2ef.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/acf23cd0ccd13475e7dc.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ad65cd306a4c29fc9f67.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/add23d808d91d0f52622.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/af9e1d8bc0193567e959.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/afbed24b5e71a8f6e5e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/b10e012e94820c640972.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/b64240f3af9f6ecd8aec.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/b703e4c1ff2ad525816c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/b77d5b2b7038aa87e1a9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/b8c6ab99afa6d1c67b7d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ba8d1aeca4a47ff077c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/bcb4e0c2a34e4785fbab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/bd68bd65ba94513c255a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/bf53ea49ca596c62fb6c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/c1bda0a42ec56c8c9049.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/c1f5314a7a8a27e25dd6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/c35f65d6495d6f7a0a9b.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/c7fda71fad86b92f1731.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/c9cccef76800a010dcea.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ca3decf5567e35d06e3f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/cbb4d6068b782d89db86.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/cd138504e5e5773e37b1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d0386a99403afc5d6e09.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d23fce1f3c41f6bd04e6.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d30077b3b4ed3d2bc24c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d385ad6829d12764024d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d4eae72ad6bb3cfbda1f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d6dac643184452b4e1f7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d72b8e0cc6330f96072c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/d9bb6b0e93179d8710bb.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/da0ba92a5174c6cbef2f.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/da2ee733f482c5a0266e.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/dc9f577310102da8f482.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/dcf67330dd50c0cede2c.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/df760ec5d4a112d256c9.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/e0a07707d20ef1b98c61.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/e3e0d0d8551b43b46fbe.tsx` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/ef94884f8016dbd5083d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f0fdab409d160cea3634.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f10099cc06183499f3d1.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f136058ac0394ef28aab.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f3933ce15fe8ecb29a30.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f46d65beb9f7afc6834a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/f9240f0d2ff878cd86a5.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/fa2c2614560415fe752a.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/fa2d040500e03e703d92.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/fabf062626cd7c73e36d.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/fb5604ba206b04d7f0c7.ts` | — | new | |
| — | `crates/rtc-swc/tests/found/typescript/fd5f7ca92b3dcdeff4ab.tsx` | — | new | |
| — | `crates/rtc-swc/tests/nesting_limit.rs` | — | new | |
| — | `crates/rtc-swc/tests/parse_without_comments.rs` | — | new | |
| — | `crates/rtc-swc/tests/parser_error_kinds.rs` | — | new | |
| — | `crates/rtc-swc/tests/swc_reference.rs` | — | new | |

<!-- origin:inventory:end -->

## Fix log

Each fix to copied code has a row in this table with the file and the commit, the defect with its cause, and whether the
defect also exists in the source (`yes`, `no` or `not checked`). The table starts empty and gains a row with every fix
made to a copied file.

| File | Commit | Defect and cause | In the source |
| --- | --- | --- | --- |
| `crates/rt-engine/src/engine/core/deleter.rs`, `crates/rt-engine/build.rs` | `0270cc8` | Dropping a chain of deleters recursed once per link: a full TCP receive buffer chains enough packets that, built without optimization, the recursion overflowed the 128 KiB stack of an engine thread. Thread stacks had no guard page unless `engine_thread_stack_guards` was set, so the overflow wrote into the heap below and the process later faulted in the SMP queues (`cov3_net_tcp_test` with `opt-level = 0`). The drop is now a loop, and builds with debug assertions put a guard page under every thread stack; test `defect_deleter_chain_recursion`. | yes: the same test of Upstream `a89358192` faults with `CARGO_PROFILE_DEV_OPT_LEVEL=0`; its `opt-level = 1` hides it |
| `crates/rt-engine/src/engine/core/exception_hacks.rs`, `crates/rt-engine/src/engine/util/backtrace.rs`, `crates/rt-engine/src/engine/core/posix.rs` | `613bb15` | A static musl build did not link: `exception_hacks` replaced `_Unwind_RaiseException` and `dl_iterate_phdr` and found the originals with `dlsym(RTLD_NEXT)`, which needs a dynamic loader (with musl the unwinder is linked into the executable, a duplicate symbol, and `dlsym` returns null); `backtrace(3)` and `pthread_attr_setaffinity_np` exist only in glibc. The overrides are glibc-only and a panic hook counts the unwinds with musl; the stack is walked with `_Unwind_Backtrace`; a pinned thread pins itself with `pthread_setaffinity_np`. Tests `static_musl` and `unwind_count_test`. | no, because Upstream builds its engine for glibc only |
| `crates/rt-engine/src/lib.rs`, `crates/rt-engine/src/engine/core/memory.rs` | `ac8aedf` | With musl the engine exported `malloc` and the rest of the C family, which is also the `System` allocator that Rust's list of thread-local destructors uses, so the first destructor registered on a core aborted the process. The C family is exported only with glibc, by `use_engine_allocator!` in the program, and with musl the engine's slots point at musl's own functions; tests `c_allocator_glibc_test` and `static_musl`. | no, because Upstream builds its engine for glibc only |
| `crates/rt-engine/src/engine/core/reactor_backend.rs` | `ac8aedf` | With the epoll backend a message for a busy core waited for the rest of the task quota: the timer thread did not poll the eventfd of the other shards' requests, blocked on the first quota tick before polling anything, and once it polled it raised a preemption that the reactor had already taken back; it now polls the eventfd from the start. | not checked |
| `crates/rt-engine/src/engine/core/linux_aio.rs` | `ac8aedf` | The message of `io_setup` failing with `EAGAIN` compared the events asked for with `/proc/sys/fs/aio-max-nr` and left out the events other processes hold, so it read "1024 exceeds 65536"; test `defect_aio_eagain_message`. | yes |
| `crates/rt-engine/src/engine/core/reactor.rs`, `crates/rt-engine/src/engine/net/posix_stack.rs` | `7055597` | `SO_REUSEPORT` was never set on a listening socket although the option existed, so several cores could not listen on one port; it is set per listener when asked. | yes |
| `crates/rt-engine/src/engine/core/reactor_backend.rs`, `crates/rt-engine/src/engine/core/internal/pollable_fd.rs` | `7055597` | io_uring accepted with `IORING_OP_ACCEPT`, which stays in the kernel: a listener stopped on one core kept a pending accept that took a connection nobody served. io_uring accepts with a poll and `accept4` like the other backends, and a stopped listener wakes its waiter with `abort_reader` in each backend; test `listen` of `rt-runtime`. | yes |
| `crates/rt-engine/src/engine/net/posix_stack.rs` | `7055597` | Only the main shard's stack could take an inherited listening socket; on the others the error closed it, and when the old process had ended the connections waiting in it were reset (one in four handovers); test `listen_from_fd_test`. | yes |
| `crates/rt-engine/src/engine/core/reactor.rs` | `87f3cb8` | On Linux 6.6 and later the epoll backend hot-polled disk I/O with the reactor pinned and starved the kernel task that completes a direct write, so `file_io_test`'s `test1` hung in 8 of 40 runs. The guard copied from Seastar reads `sched_wakeup_granularity_ns`, which those kernels no longer have, and took its absence for 0; a missing knob now stops the hot polling of disk I/O; test `defect_aio_hot_polling_starves_dio`. | yes |
| `crates/rt-engine/src/engine/core/prometheus.rs`, `crates/rt-engine/tests/data/prometheus_test.py` | `c20ff76` | With two shards, a `/metrics` request served by a shard where no metric had the queried label kept every series: the filter used only the labels the serving shard knew, while the answer gathers every shard. Every parameter not starting with `__` now filters by label, an absent label matching as the empty value, as in Prometheus. The driver listened on a fixed port without waiting for the previous exporter, and skipped its case that needed an external Prometheus, which is removed; test `cov_prometheus_test`, driver 40 of 40. | yes |
| `crates/rt-engine/src/engine/net/stack.rs` | `761cdcf` | A connected socket's output stream always batched its flushes, so a flush resolved before its bytes reached the socket and the reactor sent them later; a `sendfile` right after raced that send, and the two waits for a writable socket broke each other (`BrokenPromise` with epoll and linux-aio). `ConnectedSocket::output_with` takes the stream options, and the runtime's streams send each flush at once; test `sendfile` of `rt-runtime`. | yes |
| `crates/rt-engine/src/engine/core/memory.rs` | `761cdcf` | The counters of threads that are not shards sat in the bucket `pthread_self() % 256`, which is the same for every thread because that id is the address of the thread's descriptor at a fixed offset in its stack mapping, so a thread counted the others' allocations and `alloc_test` failed on musl. Each thread takes the next bucket on its first count; test `defect_alien_stats_shared_bucket`. | yes |
| `crates/rt-engine/tests/smp_cross_wakeups_test.rs` | `37e4a81` | The test bounded the time of its 20,000 rounds at 30 s, which measured the load of the machine: with 12 busy processes on the 12 CPUs every backend took 26 to 52 s without losing a wakeup. It now bounds each round at 1 s, which a lost wakeup exceeds. | yes |
| `crates/rt-engine/tests/defect_engine_test_abort_scope.rs` | `c6e7b2b` | The test waited without a limit for the first test to enter its scope; when the reactor does not start (a backend the kernel lacks) that never happens and the test hung. It now fails with the first test's own panic. Found by the linux-x64 runs of the 002 matrix. | yes |
| `crates/rt-jsnum/src/number.rs` | `9ba5089` | `Number::toString` took Rust's shortest digits, which of two candidates at the same distance from the number take the upper one; ECMAScript takes the even one, so `1394865425023536.25` printed `…536.3` where the reference engine writes `…536.2`. Found by the 10^7 random doubles of `rt-abi`; test `defect_tie_to_even`. | yes |
| `crates/rtc-swc/src/parser/grammar/class_and_fn.rs` | `5a4017e` | In a class body at the end of the file the parser peeked at the token after the end while looking for `accessor (`, which trips SWC's own debug assertion that the current token is known; it now peeks only when the current token is `accessor`. Found by the 5,967 fixtures in a debug build; `tests/swc_reference.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/pat.rs` | `1ced74f` | A debug assertion stated that a declaration file never reparses an expression as a pattern; a `.d.ts` file with an arrow function reaches that point, so a debug build of the compiler stopped on it while release builds reparse. The assertion goes; release output is unchanged. Found by the second syntax configuration of the SWC fixtures; `tests/swc_reference.rs`. | yes |
| `crates/rtc-swc/src/common/input.rs` | `eda81a5` | The lexer moves through regular expressions and templates one byte at a time, inside multi-byte characters too; SWC cuts `str` there with unchecked slices, which Rust does not allow. The copy's checked slices panicked on `/` before such a character. The input keeps a byte position and cuts text only at character boundaries. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/ast/bigint.rs` | `eda81a5` | `BigIntValue::parse_bytes` refused the `_` that `num-bigint` skips, so the lexer's `unwrap` panicked on `5_n`. It reads digits as `num-bigint` does. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | no |
| `crates/rtc-swc/src/parser/grammar/jsx.rs` | `4929bb1` | A JSX member expression on a namespaced name (`<a:b.c>`) reached `unreachable!`, so any such input stopped the parser. It is now the syntax error `JSXNamespacedNameInMemberExpr`, as TypeScript reports TS2633. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `b18694e` | After a merge conflict marker the lexer reads a regular expression from the marker's start, and a debug assertion that the start is `/` stopped debug builds on `=======` followed by a line break and `/`. The assertion goes; release builds read an unterminated regular expression, as SWC's do. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/expr.rs` | `ac47e37` | A debug assertion stated that a parenthesized list before `=>` has one item; two reach that point, so a debug build stopped on `-ele<(e,%~=>`. The assertion goes; release builds look at the first item, as SWC's do. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `b97532e` | The lexer skips a merge conflict marker inside the token it was reading, so the next token's span starts at the marker and a rescan of a template started there and tripped a debug assertion on `r`, `=======` and two backticks. The assertion goes; release builds read an unterminated template, as SWC's do. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/input.rs` | `f9af54b` | After a template's invalid escape failed the first read, the parser read the same template again and its token value was already taken, so `!`, a line break and `` `\u` `` reached `unreachable!` in release builds too. The value now stays with the token. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `30ad62c` | A bad escape in a string returned its error out of the string token, so the token ended at the escape and the closing quote opened a second string that never closed: `"\u12"` gave an extra unterminated-string error. The escape is now an error of its own and the string goes on to its quote. Found writing the syntax corpus of 006 T002; `tests/defect_escape.rs`; the fixtures it changes are the divergence `bad-escape-ends-string`. | yes |
| `crates/rtc-swc/src/parser/grammar/jsx.rs` | `88a0153` | When the children of a JSX element or fragment reached the end of the file, the parser reported an unexpected end of file at the end, without naming the element. It now reports `UnterminatedJSXContents` at the opening tag. Found writing the syntax corpus of 006 T002; `tests/defect_jsx_unclosed.rs`; the fixtures it changes are the divergence `jsx-unclosed-at-opening-tag`. | yes |
| `crates/rt-json-core/src/parse.rs` | `0fc1610` | The integer text `-0` was read as `Int(0)`, so its sign was lost, against the crate's promise of lossless numbers and against `JSON.parse`; a JSON module of 006 holding `-0` exported 0. It is now `Float(-0.0)`. Found writing the JSON modules of 006 T006; `tests/defect_minus_zero.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/jsx.rs` | `844d2b1` | The type arguments of a JSX element were read in a speculation whose failure was not remembered, so in TSX nested elements read them again at every level and the time doubled with each: 828 bytes took 94 s. The failure is remembered under its own speculation kind. Found by the `ts_parser` fuzz target; `tests/defect_jsx_type_args.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/expr.rs` | `c7a2458` | A tagged template without substitutions is rescanned as tagged and then parsed as one, but the rescan can turn the token into another: after `<!--` and `${`, `_<!--${` and two backticks made it a template head, a debug assertion stopped the parser and release builds read the wrong token. The token is checked again after the rescan. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `0d9eb69` | After a high surrogate escape, the lexer took the next `\u` for the low half of a pair and reported a bad escape when four hex digits did not follow, so `"\uD83D\u{1F438}"`, valid JavaScript, was an error. A `\u` without four hex digits now starts an escape of its own. Found by a test262 file; `tests/defect_escape.rs`; the fixture it changes is the divergence `surrogate-before-braced-escape`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `7c9e5c6` | A regular expression with a repeated flag named the first repeated flag in the iteration order of a hash map, so the flag depended on the hasher, and `/foo/visualstudiocode` named `i` in SWC and `u` in the copy instead of `s`, the first flag the source repeats. The flags are read in source order. Found by a TypeScript test case; `tests/defect_escape.rs`; the fixture it changes is the divergence `regexp-flag-in-source-order`. | yes |
| `crates/rtc-swc/src/parser/grammar/mod.rs` | `cb8b597` | Past rt's nesting limit, every later guarded call failed with `TooDeep` at the span of the first place past the limit; after a speculation or the retry of the whole program had gone back, error recovery built nodes from that later span and a binary expression ended before it started, so a debug assertion stopped the parser on a TSX input. The error carries the current token's span. A retry of the whole program restores the first place past the limit with the rest of its state. Found by the `ts_parser` fuzz target; `tests/nesting_limit.rs`. The defect is in rt's addition (research R4). | no |
| `crates/rtc-swc/src/common/comments.rs` | `49160af` | A speculative parse that goes back reads the comments of its tokens again, and the comment store added them again, so one comment could be listed many times at its position (SWC's fixture `issue-2264` listed each comment of a JSX element twice). A comment is added to a position only when the position does not hold it yet. Found by a fuzz input of the reference test; the unit tests of the comment store; the fixtures it changes are the divergence `comment-once`. | yes |
| `crates/rtc-swc/src/parser/grammar/module_item.rs` | `6165d2a` | After `with` or `assert`, the import attributes were parsed as an object whatever the next token, so `with ~` tripped a debug assertion and release builds took the `~` for the opening brace. The parser expects `{` first. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/typescript.rs` | `8ad26d8` | A computed enum member name asserted its closing bracket instead of expecting it, so `enum E {[A }` tripped a debug assertion and release builds took the next token for the bracket. The bracket is expected. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/typescript.rs` | `c1e3288` | When an enum member was followed by an unexpected token, the recovery skipped it and put a comma in place of the next token; when the skipped token was the last of the file, the comma replaced the end of the file, a debug assertion stopped the parser and release builds read past the end. The comma stands in only for a token that is not the end of the file. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/typescript.rs` | `fd67666` | A JavaScript class field with a type annotation reached the TypeScript annotation parser, so a debug assertion stopped the parser and release builds took the annotation for valid JavaScript. The annotation parser answers none outside TypeScript. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/codegen/mod.rs` | `171e68f` | A negative number or bigint literal of a built tree printed bare as the object of a member, a callee or the base of `**`: `(-1.5).x` came out as `-1.5.x`, which reads as `-(1.5.x)`, and `(-3) ** 2` as a syntax error. Such a literal takes the parentheses of a unary expression; `tests/defect_negative_literal.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/object.rs` | `bc9a5bf` | `parse_object` asserted the opening brace, which the options of an import type reach after `with:` whatever the next token: `typeof import("vite", { with: ~ })` tripped a debug assertion and release builds took the token for the brace. The brace is expected. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/class_and_fn.rs` | `1435509` | The check for an empty type parameter list on a constructor looked for a second `<` instead of `>`: `constructor<>()` passed without TS1098 and TS1092. With `constructor< <T>()` a debug assertion stopped the parser. It looks for `>`. Found by reading the calls of `assert_and_bump` after the fuzz target found two of them; `tests/defect_mid_char.rs`, and the divergence `empty-constructor-type-params`. | yes |
| `crates/rtc-swc/src/parser/grammar/class_and_fn.rs`, `ident.rs` | `a52f008` | In TypeScript, `this` passed as the name of a function or class: `class this {}` gave no error, and in `(class this {})` a branch made a name of `this` without reading the token, so its span ended before it began and a debug assertion stopped the parser. A `this` there is `ExpectedIdent`, as in JavaScript. Found by the `ts_parser` fuzz target; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/codegen/module_decls.rs` | `b8a0ca1` | With `export_default_from`, `export v from "m"` gives an export default specifier. On it the generator stopped at an `unimplemented!`. The default name is printed first, without braces. Found by a hand-made input of the reference test; `tests/defect_export_default_from.rs`. | yes |
| `crates/rtc-swc/src/codegen/mod.rs` | `5f7cb9a` | With `ascii_only` and a target below ES2015, a name holding a character outside the Basic Multilingual Plane was written as quoted surrogate escapes, `let "\uD835\uDC4E" = 1`, which does not parse. A name keeps the character; a property key takes the escapes as a string. Found while measuring coverage; `tests/defect_ascii_only_astral.rs`, and the divergence `astral-name-below-es2015`. | yes |
| `crates/rtc-swc/src/parser/lexer/mod.rs` | `3a11fb6` | The first escape of a word was checked as a continuing character, so `var \u0031 = 1` declared a variable named 1. An escape at the start of a word is checked as a start character. Found while measuring coverage; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/typescript.rs` | `a53b8bd` | After a type name read as `void` and a space, the TS1005 error for the missing dot spanned from the next token back to the end of `void`, so its start came after its end and the span's check panicked. The error is an empty span at the next token. Found by the `ts_parser` fuzz target in its 24-hour run; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/lexer/state.rs` | `d963fc4` | The refactor `57180ad` made the rescan of a JSX opening element's terminal assume a `>` at the token's start, but after a merge conflict marker the token's span starts at the marker, so `<\r=======\r>>` in TSX met a debug assertion. The rescan reads the token there, as SWC does. Found by the `module_resolution` fuzz target; `tests/defect_mid_char.rs`. | no |
| `crates/rtc-swc/src/parser/grammar/stmt.rs` | `c257a6e` | After `for (using` at the end of the file the parser peeked past the last token, which a debug assertion refuses. The check stops at the end of the file. Found by the `ts_parser` fuzz target in its 24-hour run; `tests/defect_mid_char.rs`. | yes |
| `crates/rtc-swc/src/parser/grammar/input.rs`, `macros.rs` | `e7b0e16` | After `import defer` at the end of the file the parser peeked past the last token, which a debug assertion refuses; the same kind of input as `for (using`. Peeking at the end of the file now gives the end again, as in release builds, for every caller. Found by the `ts_parser` fuzz target in its 24-hour run; `tests/defect_mid_char.rs`. | yes |
| `crates/rt-engine/tests/alien_test.rs` | `5531743` | When the engine could not start, `app.run` returned without writing to the eventfd the foreign thread waits on, and `main` then joined that thread, so the test waited forever instead of failing; seen in the T008 matrix with the `io_uring` backend under x86-64 emulation. `main` now writes a value meaning the engine is gone and checks the exit code of `run` | yes |
| `crates/rtc-swc/src/parser/grammar/typescript.rs` | `efe8548` | After `import(` in a type with only a comment left, the argument's place is the end of the file, and `parse_ts_import_type` stepped over it to report TS1141, which a debug assertion of the parser refuses. It no longer steps over the end. Found by the 24-hour run of the `ts_parser` fuzz target | yes |
| `crates/rt-jsnum/src/number.rs` | `3b9acf2` | `is_space` took U+0085 as white space, as Unicode does; ECMAScript does not, so `Number("\u00851")` was 1 where the reference engine gives `NaN`. Found by the table of string methods of `rt-abi`; test `defect_next_line`. | yes |
