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

### `crates/rt-engine` from `upstream` at `a89358192`

| Source file | Destination file | SHA-256 at copy | State | Changes |
| --- | --- | --- | --- | --- |
| `.gitignore` | `crates/rt-engine/.gitignore` | `44c92e3a70ad3307b7056871c2bdb096d8bfa9373f5bf06a79bb6324a20ff2fb` | kept | |
| `Cargo.toml` | `crates/rt-engine/Cargo.toml` | `93e5778b374c4ff8bb1d6b82a15602960cce69c6a1afa66c7515808150dfd2af` | adapted | renamed to `rt-engine`; code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); portable to static musl: no glibc-only function (002 FR-004) |
| `LICENSE-APACHE` | `crates/rt-engine/LICENSE-APACHE` | `0d542e0c8804e39aa7f37eb00da5a762149dc682d7829451287e11b938e94594` | kept | |
| `NOTICE` | `crates/rt-engine/NOTICE` | `4ea1ffd5b3070da8569d379dce933e800761e5134bcf535a32d123f1e17eac55` | kept | |
| `benches/allocator_perf.rs` | `crates/rt-engine/benches/allocator_perf.rs` | `7e0f60b47582d512f6f790defe251fdaace40d065d520ae3dc91fc9322add6b3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/common/perf_tests.rs` | `crates/rt-engine/benches/common/perf_tests.rs` | `cd6164cd0a5b54717c0149cbf34819d500c27bf48518d80948d559557b390efa` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `benches/container_perf.rs` | `crates/rt-engine/benches/container_perf.rs` | `824edb3df33c2fa376b23005ecf99136c687c820b35e2635eebeb618af9b3ce3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/coroutine_perf.rs` | `crates/rt-engine/benches/coroutine_perf.rs` | `ade017ac37435dda9c41b30e6ee8c2e04bf8fdec5bf855b350b7b440b4978854` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `benches/entry/allocator_perf.rs` | `crates/rt-engine/benches/entry/allocator_perf.rs` | `1174ef40d013518946b55e27589f9d520c725a5c7b7b38798ab6cd0d6e35122b` | kept | |
| `benches/entry/container_perf.rs` | `crates/rt-engine/benches/entry/container_perf.rs` | `67101137720f1909349070be09987a5b22a59414f5d0279a9d4367e8d63e7501` | kept | |
| `benches/entry/coroutine_perf.rs` | `crates/rt-engine/benches/entry/coroutine_perf.rs` | `e5870584cd283158a869fc2950db5d83d1442c9ca2ee852efb8813309d7c5842` | kept | |
| `benches/entry/fair_queue_perf.rs` | `crates/rt-engine/benches/entry/fair_queue_perf.rs` | `b47e80ddd17a58afb1e1b40aed4291d8b12a33486d1384de647fabbd0255d6a3` | kept | |
| `benches/entry/fstream_perf.rs` | `crates/rt-engine/benches/entry/fstream_perf.rs` | `441680b8fb2dc1f84758b3098eca1f92e3da518bddb994847d87db506ec3a0bc` | kept | |
| `benches/entry/future_util_perf.rs` | `crates/rt-engine/benches/entry/future_util_perf.rs` | `b5255b2b367fef030f4e651acd912a9ef997b8ef0b5ada1147fb967076ac2ca3` | kept | |
| `benches/entry/http_client_perf.rs` | `crates/rt-engine/benches/entry/http_client_perf.rs` | `286360265f4d034502cf8247194eb3b387aea2b3ec641a3ce58c0e0a81f7e85a` | kept | |
| `benches/entry/perf_tests_perf.rs` | `crates/rt-engine/benches/entry/perf_tests_perf.rs` | `f6319c18d303a2eb97ea962c88410c469f108280669147692a38c4775467f10a` | kept | |
| `benches/entry/rpc_perf.rs` | `crates/rt-engine/benches/entry/rpc_perf.rs` | `d0b46c408e16a50f28d59699c698e41ec7e78f0b3406de052e21a4b4617f014f` | removed | |
| `benches/entry/shared_token_bucket.rs` | `crates/rt-engine/benches/entry/shared_token_bucket.rs` | `ff2f6576cacf946525893449f653f1963be669f6242aa4e470ab3acb85589e73` | kept | |
| `benches/entry/smp_submit_to_perf.rs` | `crates/rt-engine/benches/entry/smp_submit_to_perf.rs` | `86124c690ba126c52e99334140daff39f9705a94339e3fe7f3c89793146bfa99` | kept | |
| `benches/entry/syscall_handoff_perf.rs` | `crates/rt-engine/benches/entry/syscall_handoff_perf.rs` | `2e224a303e8a5fb2e3aba2359b7d4f029902bcf56fcfd05cfdebda7ac39b3d7f` | kept | |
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
| `examples/entry/hello_world.rs` | `crates/rt-engine/examples/entry/hello_world.rs` | `013874bdc8423f382716594f9317424ea574d52f399c2fca4a4896a1d47ea28c` | kept | |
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
| `src/engine/core/alien.rs` | `crates/rt-engine/src/engine/core/alien.rs` | `1c30b70f750561f6ac22b59039535f7ca41259cff15da68fbad78fd798582272` | kept | |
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
| `src/engine/core/exception_hacks.rs` | `crates/rt-engine/src/engine/core/exception_hacks.rs` | `40d20ee79913a6b84236467586d6aa19173e44e57d1a1d156f3d4e1de0a60f5b` | adapted | portable to static musl: no glibc-only function (002 FR-004) |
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
| `src/engine/core/internal/io_request.rs` | `crates/rt-engine/src/engine/core/internal/io_request.rs` | `177b92313eb9e96d8cb3afe54a861072bf79344e7722ec907331169bf27c7dd1` | kept | |
| `src/engine/core/internal/io_sink.rs` | `crates/rt-engine/src/engine/core/internal/io_sink.rs` | `ecc9458c44d45ee72f2f85dfa58beb44444638d786d6525ae1dbf350195032cb` | kept | |
| `src/engine/core/internal/linux_abi.rs` | `crates/rt-engine/src/engine/core/internal/linux_abi.rs` | `be714c12f0918a642e0d82a0a64e1f24a04a7b0b227a67204070fe90984b1471` | kept | |
| `src/engine/core/internal/mod.rs` | `crates/rt-engine/src/engine/core/internal/mod.rs` | `8f9a2b56ff565caeb1d6b90aef9ce44a66a213639c39c1be4d6c401ebb64c74c` | kept | |
| `src/engine/core/internal/poll.rs` | `crates/rt-engine/src/engine/core/internal/poll.rs` | `4ec283c639fc016e429c22ee50c718c4edb440bf8088b10686673bda177abdf4` | kept | |
| `src/engine/core/internal/pollable_fd.rs` | `crates/rt-engine/src/engine/core/internal/pollable_fd.rs` | `c30c26aa6e991f5245eb0dd11ab946472fcce491a20063442e82c32aecf51493` | kept | |
| `src/engine/core/internal/read_state.rs` | `crates/rt-engine/src/engine/core/internal/read_state.rs` | `a4c708354e8da0c829d0bbd97f5d6fc210ea6de026a250f0762e35fe38c5b98c` | kept | |
| `src/engine/core/internal/run_in_background.rs` | `crates/rt-engine/src/engine/core/internal/run_in_background.rs` | `0f20e16d0bc3ca1f20de322d2a7353f296e3f5dd5f3285a282e841230ec191d7` | kept | |
| `src/engine/core/internal/stall_detector.rs` | `crates/rt-engine/src/engine/core/internal/stall_detector.rs` | `0662e882463cd7e6c21701f7bc7e82ee896d5acd94ddc1d04cf961b75371884f` | kept | |
| `src/engine/core/internal/uname.rs` | `crates/rt-engine/src/engine/core/internal/uname.rs` | `164588b05180ba64b34aff57c031bacd641ad1bcbd4cbae32b1f1a63b8fc1054` | kept | |
| `src/engine/core/io_intent.rs` | `crates/rt-engine/src/engine/core/io_intent.rs` | `59f4707fea2831ad0d22ec00266368533b1c38d3097fde5cb1166eafd7095df1` | kept | |
| `src/engine/core/io_priority_class.rs` | `crates/rt-engine/src/engine/core/io_priority_class.rs` | `7136643f7868a702f5733f6779fb073702d2ccbee9bacaec9bcb00313dc9a589` | kept | |
| `src/engine/core/io_queue.rs` | `crates/rt-engine/src/engine/core/io_queue.rs` | `3053a7cfcb29110cf8626363b88db19dd5be3b9584e6315c48292408800d2419` | kept | |
| `src/engine/core/iostream.rs` | `crates/rt-engine/src/engine/core/iostream.rs` | `ea2f96e4510308b7a670065e5b899910ff89579dbb9a083d6c5690ff219a4c6f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `src/engine/core/iostream_impl.rs` | `crates/rt-engine/src/engine/core/iostream_impl.rs` | `17f62fe803af90f094ae3ccf2807c29e73c68dc0168692108932fb68e6aa130b` | kept | |
| `src/engine/core/layered_file.rs` | `crates/rt-engine/src/engine/core/layered_file.rs` | `c8a3c9c84d8e4576c27b6c1bd8a55c04bc4e6528388c5ae8a03ee13fb26ac0c9` | kept | |
| `src/engine/core/linux_aio.rs` | `crates/rt-engine/src/engine/core/linux_aio.rs` | `7fcac6f4b9c914e6f9d05ff4deb4f3f1e2278617a02482ce68bfd199c20a552f` | kept | |
| `src/engine/core/loop_.rs` | `crates/rt-engine/src/engine/core/loop_.rs` | `c52b790980d0c5b01d9ca973204614fac4d38ad18d4eb632a6266a73d61b7a18` | kept | |
| `src/engine/core/lowres_clock.rs` | `crates/rt-engine/src/engine/core/lowres_clock.rs` | `dfa1b87c2680d9fab8e1831305593f98e7239b48c77c62b9926601596afdfd5c` | kept | |
| `src/engine/core/make_task.rs` | `crates/rt-engine/src/engine/core/make_task.rs` | `c50babaa3dfb554c2656728c8244261cb51be3364006b5059373f2dbdbf1e15f` | kept | |
| `src/engine/core/manual_clock.rs` | `crates/rt-engine/src/engine/core/manual_clock.rs` | `b3370741682d45814f346a6a1170486636aa81bb2e015bf6bd9febcb8a24f6ac` | kept | |
| `src/engine/core/map_reduce.rs` | `crates/rt-engine/src/engine/core/map_reduce.rs` | `05f0e7f2e93faf953cefac4bb16e2ef0f2e8479ac08b8a6731e8bbe93657457d` | kept | |
| `src/engine/core/memory.rs` | `crates/rt-engine/src/engine/core/memory.rs` | `ed88743522cd0c2e59b8a931dad69a7f464619de7d4932a6f34f6ddebea2bcb4` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/metrics.rs` | `crates/rt-engine/src/engine/core/metrics.rs` | `84aa41a9d5ddda255b41e8453f6c34ad234cd8cac3ac213a47192157b4b57124` | kept | |
| `src/engine/core/metrics_api.rs` | `crates/rt-engine/src/engine/core/metrics_api.rs` | `273a28695362078f5daa8c399182bfa038fb8c3ae828d595d3876d344439496b` | kept | |
| `src/engine/core/metrics_registration.rs` | `crates/rt-engine/src/engine/core/metrics_registration.rs` | `9c1b2156045b39ea7c69cef0421cbf3365d81d78a82905f62659e08ba82ed405` | kept | |
| `src/engine/core/metrics_types.rs` | `crates/rt-engine/src/engine/core/metrics_types.rs` | `a87a2a09ec05b1ddec05653cf2016f39746ea6d3dbe4a44efeb4c83df38a4340` | kept | |
| `src/engine/core/mod.rs` | `crates/rt-engine/src/engine/core/mod.rs` | `e2a99af36416e1df4af09c9127474cb7f6589c832880224aa528f4862ce51516` | adapted | native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/core/on_internal_error.rs` | `crates/rt-engine/src/engine/core/on_internal_error.rs` | `b20dc36cead6dd7ebd07c019fbbf2960390ca24ad77941ad548df731fee481c8` | kept | |
| `src/engine/core/parser_support.rs` | `crates/rt-engine/src/engine/core/parser_support.rs` | `fa84686dfe7c0dc85202d08e7192e7ae4dc77855e9a7240cc2bfe3f52d331fbb` | kept | |
| `src/engine/core/pipe.rs` | `crates/rt-engine/src/engine/core/pipe.rs` | `966cad968c6976863819399e7fc65f09f8383032f341251bf1f39913ea5def7d` | kept | |
| `src/engine/core/polymorphic_temporary_buffer.rs` | `crates/rt-engine/src/engine/core/polymorphic_temporary_buffer.rs` | `d6400791243cec06da4dfe0f813bb8acdfb3772b3077941f3fb2d1c06e51a192` | kept | |
| `src/engine/core/posix.rs` | `crates/rt-engine/src/engine/core/posix.rs` | `ff60d9fff526d55ba596615f52edf0ed001704cadcab4d195be464c7b95ea1fa` | adapted | portable to static musl: no glibc-only function (002 FR-004) |
| `src/engine/core/preempt.rs` | `crates/rt-engine/src/engine/core/preempt.rs` | `54bbc679a6b943615a6033807afad82e2ce962ebb3455c62413136deda74be18` | kept | |
| `src/engine/core/prefault.rs` | `crates/rt-engine/src/engine/core/prefault.rs` | `b03e10a011b89799177f9a823616ac2881487ca87754a4a455c8fcc9c29f1245` | kept | |
| `src/engine/core/prefetch.rs` | `crates/rt-engine/src/engine/core/prefetch.rs` | `956e57694be90aebc41efc2d7203b71da4d550de8743302bcdbc62c4fc309ed7` | kept | |
| `src/engine/core/print.rs` | `crates/rt-engine/src/engine/core/print.rs` | `e8988d95caaef9c7a9a5eb4af1ab49b29f488558303c5777f087b326987f0c01` | kept | |
| `src/engine/core/program_options.rs` | `crates/rt-engine/src/engine/core/program_options.rs` | `8309c4266fe7b0d7e329cef0779c62fc9be64336af0478ec643a631061212eec` | kept | |
| `src/engine/core/prometheus.rs` | `crates/rt-engine/src/engine/core/prometheus.rs` | `62163fd4616890d59dd296db8d6501e8f8d69fc91309266c4a952a2e0ac5bc35` | kept | |
| `src/engine/core/queue.rs` | `crates/rt-engine/src/engine/core/queue.rs` | `d1fdef69a4f856d19d5d4728b0603f195c4c3c64690db8fe69d38cdcb9991722` | kept | |
| `src/engine/core/reactor.rs` | `crates/rt-engine/src/engine/core/reactor.rs` | `434871f3e0a22846dc6d5d76120a005ec0072ccfde5302ad8b70a9b1949ca0fe` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003); portable to static musl: no glibc-only function (002 FR-004) |
| `src/engine/core/reactor_backend.rs` | `crates/rt-engine/src/engine/core/reactor_backend.rs` | `aa7525b13a44247f44a7f1c60c553a0ae09137f22176c469573cc312dadafaef` | kept | |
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
| `src/engine/net/api.rs` | `crates/rt-engine/src/engine/net/api.rs` | `8f97afb6395c26f52a23ef2f27cd51689a894a9932f0ec0185075bae3dc13dd9` | kept | |
| `src/engine/net/arp.rs` | `crates/rt-engine/src/engine/net/arp.rs` | `b795c1ef687d9dc9a47d72ae96e16b1c34f554978434dceaedd87ccfe95854a8` | removed | |
| `src/engine/net/byteorder.rs` | `crates/rt-engine/src/engine/net/byteorder.rs` | `5323c57fddaf3d1c28199eed7f4b27f99f699382644cc6ff3d9042e13d4c1186` | kept | |
| `src/engine/net/config.rs` | `crates/rt-engine/src/engine/net/config.rs` | `39679cbfbf3ab4cc79e8dabeccdabc121eba303d2f85fbc1a03726ebd1eeaf10` | kept | |
| `src/engine/net/const_.rs` | `crates/rt-engine/src/engine/net/const_.rs` | `6e421af442760559e711d4e363fa311a7809afec121ae25dece7095f2b7c20dc` | kept | |
| `src/engine/net/dhcp.rs` | `crates/rt-engine/src/engine/net/dhcp.rs` | `59fd7470b003ec8c0aa07c5f8a20500790ca7121226a1125048449ca1c341774` | removed | |
| `src/engine/net/dns.rs` | `crates/rt-engine/src/engine/net/dns.rs` | `d12c2be5f924bff3e4f386722323dbf8dfd0e173e372d905dc5dc6290c8a67f5` | removed | |
| `src/engine/net/dpdk.rs` | `crates/rt-engine/src/engine/net/dpdk.rs` | `2beb0868e70b54966a87e7f9072f2be2c2cd7c68a9c302f87b0e13d74bb77d9f` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/dpdk_rte.rs` | `crates/rt-engine/src/engine/net/dpdk_rte.rs` | `e7872d3bbb7a25431dfe5f4d6d61fdd2d00aa7586c6d5496bf0fa014eef79186` | removed | |
| `src/engine/net/ethernet.rs` | `crates/rt-engine/src/engine/net/ethernet.rs` | `b87ba02f741e5d66ccd333959345480a5ec9d463f31330c32fe42750fbe8156f` | removed | |
| `src/engine/net/hash.rs` | `crates/rt-engine/src/engine/net/hash.rs` | `3b3b019e6e70b1a94c94d0d50b197166acbca576f707c52cd0688160d97f492e` | kept | |
| `src/engine/net/inet_address.rs` | `crates/rt-engine/src/engine/net/inet_address.rs` | `78692e1ee1aa1b9298d5a8f63fa5fea22f849d3d5fd916be4f3cfa342a9b7638` | kept | |
| `src/engine/net/ip.rs` | `crates/rt-engine/src/engine/net/ip.rs` | `8b3adfa076af350fec877f3d19fd286df31e3d40728e710fca0495d1ba46d8f5` | removed | |
| `src/engine/net/ip_checksum.rs` | `crates/rt-engine/src/engine/net/ip_checksum.rs` | `3b61cd2dba3eb8d87b1a1f98a588717ac9361ef8845466d021cfd6b7303eb852` | removed | |
| `src/engine/net/ipv4_address.rs` | `crates/rt-engine/src/engine/net/ipv4_address.rs` | `50183d011573370c13457aaf690743c84ee5cf9201788ca3970ac5274a724293` | kept | |
| `src/engine/net/ipv6_address.rs` | `crates/rt-engine/src/engine/net/ipv6_address.rs` | `b85f89d858164febaa46960d11020f4f34e5da884c0bfbb8d35bc94cfb198c69` | kept | |
| `src/engine/net/md5.rs` | `crates/rt-engine/src/engine/net/md5.rs` | `63f329b02a5ba8a64b8a6af7905780fe6ac7ad015bf65c7629efe83bb84f5983` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/mod.rs` | `crates/rt-engine/src/engine/net/mod.rs` | `0120847eb65abc5f069ebef9a05792a65b522e79af36449047e29d9e9246c57d` | adapted | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/net/native_stack.rs` | `crates/rt-engine/src/engine/net/native_stack.rs` | `87c98ded8425373f4038c3aaa7ea2f85df04adb396c2b30a9508d798cf610057` | removed | code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `src/engine/net/native_stack_impl.rs` | `crates/rt-engine/src/engine/net/native_stack_impl.rs` | `56177f92dc301e5076eaadc368e8a3e2dbb738670b076a52293c001ec9b384e8` | removed | |
| `src/engine/net/net.rs` | `crates/rt-engine/src/engine/net/net.rs` | `1113aa8aae432497f207f3cfbca635c0e9a0b296aed461cc0b6973f99a7f975b` | removed | |
| `src/engine/net/node_ptr.rs` | `crates/rt-engine/src/engine/net/node_ptr.rs` | `20240a19800098351c8680195d00fc59eff64631b6550685ff233da4e0ff60dd` | adapted | native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `src/engine/net/packet.rs` | `crates/rt-engine/src/engine/net/packet.rs` | `7d574053f5a6d3e55768c3d3f9772a5db4cabe651fe72345f557f947db33e6a8` | kept | |
| `src/engine/net/packet_data_source.rs` | `crates/rt-engine/src/engine/net/packet_data_source.rs` | `e116462616317f150cdc210fb1252c2e485fa1ff1bee083d0917e650a19f0170` | kept | |
| `src/engine/net/packet_util.rs` | `crates/rt-engine/src/engine/net/packet_util.rs` | `ec1551d24a789db7cce4634e800e5232b8d21eeb5d2ce8dba2c9d78bae4de1a4` | removed | |
| `src/engine/net/posix_stack.rs` | `crates/rt-engine/src/engine/net/posix_stack.rs` | `f00df53a68ae52e0f24af993f751f08c30bd7173ba1769e5ec5fc943f890fbca` | kept | |
| `src/engine/net/proxy.rs` | `crates/rt-engine/src/engine/net/proxy.rs` | `ce38694896b40186d68ce95495229d4b0016a5a6208a5d4acc5ddbc9e30532be` | removed | |
| `src/engine/net/socket_address.rs` | `crates/rt-engine/src/engine/net/socket_address.rs` | `7a322cba162bc307c0147303c4002fec7b2a45a217517e8a7c2b78a363e92784` | kept | |
| `src/engine/net/socket_defs.rs` | `crates/rt-engine/src/engine/net/socket_defs.rs` | `a31ecdcc037685dbca71896372f8d10be7d3cc824abac8ce7cfbf5f3dbe8a533` | adapted | the constructors of `Ipv4Addr` and `make_address_v4` moved here from `net/net.rs`, the native stack's device layer, which was removed; the POSIX stack uses them (002 FR-003) |
| `src/engine/net/stack.rs` | `crates/rt-engine/src/engine/net/stack.rs` | `27af64054bbaa659f323718044ee1f6cd05e411c60f014ccfd054687a42a6517` | kept | |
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
| `src/engine/util/backtrace.rs` | `crates/rt-engine/src/engine/util/backtrace.rs` | `aa40bb8f683eed9366026e5dea927b59c17994629033f337fbd09b6c3f5bc93c` | adapted | portable to static musl: no glibc-only function (002 FR-004) |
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
| `src/lib.rs` | `crates/rt-engine/src/lib.rs` | `b7be05e959050f42af19f86bc7df5980f225f632521830e757289790a8fd5b9c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/abort_source_test.rs` | `crates/rt-engine/tests/abort_source_test.rs` | `7a988e73587f93444c487d8f134fa1f98c7a89ce46da96411681ca45b7d2eda0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/abortable_fifo_test.rs` | `crates/rt-engine/tests/abortable_fifo_test.rs` | `656ae198c4f9e248fb41895a98bc1c378e74f8d93603005ae2634406b1aa9881` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/alien_test.rs` | `crates/rt-engine/tests/alien_test.rs` | `16dc3afdcd10ddf14f90f55150289c0946ad2d81a9bac8c45f9bbb195818f177` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/alloc_test.rs` | `crates/rt-engine/tests/alloc_test.rs` | `68c3225d58a7c126f56a4c2d163591f5416ba5256a95cb573fc732b79ec2603c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/allocator_test.rs` | `crates/rt-engine/tests/allocator_test.rs` | `4a338df032cbc57d9258ae719d63f756927354047965ff73b5dbc06628c93abb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/app_template_test.rs` | `crates/rt-engine/tests/app_template_test.rs` | `f85aa48be43e2926436765affc386024cdf282a81481d19faec77b2f153454bb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/checked_ptr_test.rs` | `crates/rt-engine/tests/checked_ptr_test.rs` | `91a028281f275087a6dca250234f2a09fcd476dcde1db6ece73b896f90e075c9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/chunk_parsers_test.rs` | `crates/rt-engine/tests/chunk_parsers_test.rs` | `061bb02ab01fba1c8414faadaf79fcc27b2b0ac2345bb04a1b56e169b867570e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/chunked_fifo_test.rs` | `crates/rt-engine/tests/chunked_fifo_test.rs` | `9840eabd56f0467c4da323e5c67affbeef604cf76ce5b91a0eca12291e766f0a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/circular_buffer_fixed_capacity_test.rs` | `crates/rt-engine/tests/circular_buffer_fixed_capacity_test.rs` | `99eb7cdb0ef19116bb193d7a25447a234fc55df3e654f3b573ea9b57389cb6e0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/circular_buffer_test.rs` | `crates/rt-engine/tests/circular_buffer_test.rs` | `95c40535729d0a7263d52f456701e462ceb24fd90eca8156b06d18bfb49200d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/closeable_test.rs` | `crates/rt-engine/tests/closeable_test.rs` | `a0f95d330f9894a2d9a665a1edb36b657cf5cceefbbe98e188e6f9f1049c0deb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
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
| `tests/condition_variable_test.rs` | `crates/rt-engine/tests/condition_variable_test.rs` | `34045491eb3eadabf10a014c652de89c3012e6da6b7db9b626dd6624a0e6a754` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/connect_test.rs` | `crates/rt-engine/tests/connect_test.rs` | `c939516cb072a0f09c0bd694c3dc178cac6b7949aa3d7b2a68cdd18368fe119d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/content_source_test.rs` | `crates/rt-engine/tests/content_source_test.rs` | `489c575d0b878a936e267a0f8fc7be6e865c0f483cdcf620cad0f11fb79eb570` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/coroutines_test.rs` | `crates/rt-engine/tests/coroutines_test.rs` | `3f33ebe28cc084a359d9eab681a37a2ac292edc3d5d268499c64e0f50cc5e6d1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_blockdev_xfs_test.rs` | `crates/rt-engine/tests/cov2_blockdev_xfs_test.rs` | `71fa11fa9a438ca40de3ef39931fd29803b7ec087e15896fd4a938c93efeb497` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_dns_test.rs` | `crates/rt-engine/tests/cov2_dns_test.rs` | `15cef5352179ded0f67ea6ff7627db1b699e16f1f0eab171147973b3101512f9` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_eventfd_test.rs` | `crates/rt-engine/tests/cov2_eventfd_test.rs` | `c614d04adabf35ba396df2a2e822c5bc3c88b2da8723e67955262e7124f8e665` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_execution_stage_test.rs` | `crates/rt-engine/tests/cov2_execution_stage_test.rs` | `15da1c0a86c9e38bc29fd608e448200079449979f5916dd34c61046c061a982f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_http_parsers_test.rs` | `crates/rt-engine/tests/cov2_http_parsers_test.rs` | `30c367a59492eb23da7862aee4b3ed600a8c5385920209092864c7f9f27eec08` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_metrics_api_test.rs` | `crates/rt-engine/tests/cov2_metrics_api_test.rs` | `9be645525047e3cdcb178d1fc07e05d6a4240a1e5f5d5fc55c4d572ced09349a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_parser_support_test.rs` | `crates/rt-engine/tests/cov2_parser_support_test.rs` | `7f603c45f92cb5863b23922f1b63a2812f49c34c2075e8bd6a440b642a7bafe1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_pipe_ticket_buffer_test.rs` | `crates/rt-engine/tests/cov2_pipe_ticket_buffer_test.rs` | `53cb83114dadea027311e8bee6c67928cc72c4abd6e59eeeb7c1a5d32dcfc39e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_pollable_fd_test.rs` | `crates/rt-engine/tests/cov2_pollable_fd_test.rs` | `ebc2825d8dbb6015717a52b78a9acdeecc35b411dde2b1f2f06afdd7f78f8196` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_posix_sockets_test.rs` | `crates/rt-engine/tests/cov2_posix_sockets_test.rs` | `7f236180661486e79c78576ffbf246e758d448aa94a44734bd5a52d2fa800c1d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_semaphore_test.rs` | `crates/rt-engine/tests/cov2_semaphore_test.rs` | `d1d2a0e20c4b9fbb5af487330dbd9511e9e51b6a146749595e073d7a6f57bf8a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_shared_ptr_test.rs` | `crates/rt-engine/tests/cov2_shared_ptr_test.rs` | `02e231b19834a0d4d66a9194ab97f8fc31367e046ad01a75b99f9b2905601501` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_sstring_test.rs` | `crates/rt-engine/tests/cov2_sstring_test.rs` | `fcef10ac41e021d6a76b2cd33a38d1dcaec944f9453ada7d1e07165c2d9ddf29` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_tls_test.rs` | `crates/rt-engine/tests/cov2_tls_test.rs` | `5ffd72abf2560f0a7600e67269fe97af6aeec8a7172b98d8ea898555501ed49d` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov2_uname_config_test.rs` | `crates/rt-engine/tests/cov2_uname_config_test.rs` | `7013a2688484fa42722485d1cfd6a9a711d8ba4352d85586e279cebacf551155` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_containers_test.rs` | `crates/rt-engine/tests/cov3_core_containers_test.rs` | `62a5642f428eb60b2cd70d7c7e6542d7fbb2c71d12f78e308a56b264e43a04ae` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_disk_config_test.rs` | `crates/rt-engine/tests/cov3_core_disk_config_test.rs` | `8be1b92aeef43d246b9d591833170ca8ac266cb2e1a5a310cd98b18469bb6f4e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_fair_queue_test.rs` | `crates/rt-engine/tests/cov3_core_fair_queue_test.rs` | `ca2f1068800d155a89a5b171c1b312d528dea1830b8d7f6030789568d55c2557` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_future_test.rs` | `crates/rt-engine/tests/cov3_core_future_test.rs` | `cb72f999ef6b6f7307560ccf4f216d09d72462919661561ca68eb994c5d792d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_io_metrics_test.rs` | `crates/rt-engine/tests/cov3_core_io_metrics_test.rs` | `46361830924ccc5b5b771bc46921fbfa9d983538950449e29493d5ef38b94cff` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_iostream_test.rs` | `crates/rt-engine/tests/cov3_core_iostream_test.rs` | `3475fa8c02261363e2e93123f5991d5607d8982fd116348fdac2e8aeffccc542` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_metrics_test.rs` | `crates/rt-engine/tests/cov3_core_metrics_test.rs` | `768e137d6531f303cc7ab0d7557a12ea385ded141581511a51672e86dcf1189a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_pollable_test.rs` | `crates/rt-engine/tests/cov3_core_pollable_test.rs` | `9de3805b2539115bfd20fda6614b79927c108bfdba52504e99f0a85fef2a8c63` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_reactor_test.rs` | `crates/rt-engine/tests/cov3_core_reactor_test.rs` | `24efd26d34e96cfa953d4fcb3484ec9e0baa4546a79e2d9a7e6ac015f895916b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_sg_specific_test.rs` | `crates/rt-engine/tests/cov3_core_sg_specific_test.rs` | `b52f2cfb89abf5e39d3ffe1a396d72f7e4f3482c236a0d932bb6a17139b8431f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_stall_detector_test.rs` | `crates/rt-engine/tests/cov3_core_stall_detector_test.rs` | `40f4240786054c63ecd3b33edd3adbcb8d786c93399a72178f585dec7335791a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_core_startup_options_test.rs` | `crates/rt-engine/tests/cov3_core_startup_options_test.rs` | `7a5ebd3ce4a1fc2ff432a8f106118625b77ddd696be478b63e8da412eb538a61` | adapted | no longer expects the `scollectd` logger, removed with collectd (002 FR-003) |
| `tests/cov3_core_yaml_test.rs` | `crates/rt-engine/tests/cov3_core_yaml_test.rs` | `56048c672dea1ad4e8fd63fa8d30943f5f8604a5fec50fc41de2696a1d8f5406` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_http_content_source_test.rs` | `crates/rt-engine/tests/cov3_http_content_source_test.rs` | `d9951b7f24413d06b2a8cd5d7995edecfbcb24c5d612d1c590cd53c20c64b4bf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_http_parsers_test.rs` | `crates/rt-engine/tests/cov3_http_parsers_test.rs` | `d7629a31091cc451d4d71a29b635d4ec7cb643254bcfd5ab1feb18e92835094b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_dns_test.rs` | `crates/rt-engine/tests/cov3_net_dns_test.rs` | `9cda4188f458f8b27e21c18e6704c7356790949f8b94d48fb56212ce7273d108` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_native_virtio_test.rs` | `crates/rt-engine/tests/cov3_net_native_virtio_test.rs` | `6352d1e80cfab8c12fbe1215d973bbae105f262c0213a9a78bc51c1421021b38` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_posix_test.rs` | `crates/rt-engine/tests/cov3_net_posix_test.rs` | `06c4b4251269578ae7054af8ef84c2693d51c5cc2e2b2ad21ce0bfbbd8ed262a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tcp_giveup_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_giveup_test.rs` | `a52ba3daecb21b5501f4b5d838423a9f7ca85a0ec450fbcb81b6db6e07f49d82` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tcp_one_shard_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_one_shard_test.rs` | `9f20c3eaafa731443d24da173cc9d8f596b60872de4a3f8a46b77abe87d36f8d` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tcp_test.rs` | `crates/rt-engine/tests/cov3_net_tcp_test.rs` | `10e0dfb71f2ab990f86a22ac7e3a1607e046cdd22c04b6ae2e6d6e923179b57e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_tls_test.rs` | `crates/rt-engine/tests/cov3_net_tls_test.rs` | `c9a89ee6d5d408497cf9ef6c1ac550d9fd02a0627bcd56d602e3c804d0ebbd29` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_types_test.rs` | `crates/rt-engine/tests/cov3_net_types_test.rs` | `00e76842985c270b9adb3cac5b2209dcccc4053cf45650422033b1ef5b8ea721` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_net_virtio_test.rs` | `crates/rt-engine/tests/cov3_net_virtio_test.rs` | `9b0823de012936bf2fb9a7efbd6552ddc4e8ba1805b33e347b0446dbf93a5246` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_rpc_lz4_test.rs` | `crates/rt-engine/tests/cov3_rpc_lz4_test.rs` | `77e63be8d8b9f58233e09c4e571c85f319481e45e0a87889e2a9ecda3c293ed2` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov3_websocket_test.rs` | `crates/rt-engine/tests/cov3_websocket_test.rs` | `3efb7481db132640062f5bff9783e27a5f966394b1780cde912feecc869d6afd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov4_err_disk_test.rs` | `crates/rt-engine/tests/cov4_err_disk_test.rs` | `58fe05f51769783f02f283c714dee47e8294411cb72a458e5460ba07c23c3330` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_dns_test.rs` | `crates/rt-engine/tests/cov4_err_dns_test.rs` | `9c9fd3ca4b232f3f2815cb9a20cc65cc2be853f07c99d571617be003c844c0e5` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_net_test.rs` | `crates/rt-engine/tests/cov4_err_net_test.rs` | `87e29a7db65ff094f9eb2f278a1e1a4b00d29dccc8e89722c755071c7847628d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_err_tls_test.rs` | `crates/rt-engine/tests/cov4_err_tls_test.rs` | `5321f1d566f5880c63cfd91ccb94db763a3fde23ebc4e194b26cfb7003fda3a3` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_alien_test.rs` | `crates/rt-engine/tests/cov4_rest_alien_test.rs` | `812f858677798c8db8f6e952f9db331f187839549111c324c59c6758c36e5d19` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_app_test.rs` | `crates/rt-engine/tests/cov4_rest_app_test.rs` | `1fed77b682f3edef82ad265bb2b7134bbaa1263f3c19e4b813c7aeb61ed16c14` | adapted | the case of an invalid collectd address left with collectd (002 FR-003) |
| `tests/cov4_rest_containers_test.rs` | `crates/rt-engine/tests/cov4_rest_containers_test.rs` | `e7bc2f5f2dfd78178827aec043f089324b9fb875cdda07564c472a5411cce1dd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_content_source_test.rs` | `crates/rt-engine/tests/cov4_rest_content_source_test.rs` | `cbee277a249ef967ecb77bf295b373584af6e0167a62471d34b4c377fdfd6082` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_coroutine_test.rs` | `crates/rt-engine/tests/cov4_rest_coroutine_test.rs` | `a69626827a793ebf7d68b6c86a1b273701811d6833f5a426c8a28c608a0be14e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_expiring_fifo_test.rs` | `crates/rt-engine/tests/cov4_rest_expiring_fifo_test.rs` | `6cfc19f1044119f42b02df89ecf5641b2a8d5bf2cc8cb6b6d816598ad22b7429` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_file_test.rs` | `crates/rt-engine/tests/cov4_rest_file_test.rs` | `ec7a8493995c252d4916304117a2b9a887dca6e39bd4b7a4fcc7a33f80ce8acc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_fsnotify_test.rs` | `crates/rt-engine/tests/cov4_rest_fsnotify_test.rs` | `1af4061d8104b92066ee07c08ed68455fd867a5b9ec4f5f76ce1b411d0ed877f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_fstream_test.rs` | `crates/rt-engine/tests/cov4_rest_fstream_test.rs` | `921541be0e315dfdfe067361775ada2cf3cdc86c491882a650e06e74b2079f18` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_gate_weak_test.rs` | `crates/rt-engine/tests/cov4_rest_gate_weak_test.rs` | `d541bfce262cbb906b7bcff84ee369954b56242084d6a790e60671d9321bd615` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_io_group_test.rs` | `crates/rt-engine/tests/cov4_rest_io_group_test.rs` | `136d01f3e9283b53c2281eac53a42003bcfae2ee5bcd5cad994d13e51011e3d9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_io_intent_test.rs` | `crates/rt-engine/tests/cov4_rest_io_intent_test.rs` | `f1bb5aed1607c131ffb916464cceddf8352b895e1d659247a54c5c0038e9d079` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_regex_test.rs` | `crates/rt-engine/tests/cov4_rest_regex_test.rs` | `ce71e3d4095a12bcaaea36e090d7cf2a6345b2ae985573bfef0e0133b04e647f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_sched_test.rs` | `crates/rt-engine/tests/cov4_rest_sched_test.rs` | `9c8db89516f552e9f2b0f60da4a50760896c7f66ff5142b9b659512a2e1216b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_short_streams_test.rs` | `crates/rt-engine/tests/cov4_rest_short_streams_test.rs` | `2e9af04434f1bd3d5b397c0ad731666555d157526b8ac0bc88e7adc33e0c47f6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_small_utils_test.rs` | `crates/rt-engine/tests/cov4_rest_small_utils_test.rs` | `09c347ef078217ec5e6370436550c6003ed4fe8da448cdd911860a0515a51698` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_thread_test.rs` | `crates/rt-engine/tests/cov4_rest_thread_test.rs` | `fac16bd4aaacd596227b5ab6374c932ccec81d5bc204fbd626faa080bc89ddde` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov4_rest_websocket_test.rs` | `crates/rt-engine/tests/cov4_rest_websocket_test.rs` | `fb6eefd4acc42f94b3c33f49589f74f79e22c3b6dd440844bf8c3d6c7c0b0fbe` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov_core_bits_test.rs` | `crates/rt-engine/tests/cov_core_bits_test.rs` | `c2d706f1c7a03b6177389a068ab181108b9587a7ab704e78cfa9bda12a8467a8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_core_small_test.rs` | `crates/rt-engine/tests/cov_core_small_test.rs` | `b9f139243e5972302bad1c04b591c7dff45eccd3e575582e75d088e315686ce3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_file_test.rs` | `crates/rt-engine/tests/cov_file_test.rs` | `2f807bd3c9fcb82e7f162105b57e897b0f568c49f9d02488bb8972d8a79c39e1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_future_test.rs` | `crates/rt-engine/tests/cov_future_test.rs` | `2f303421c5211ce136816f54934f029d6ad124c57b3cf8ba1ec7afde30221936` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_httpc_client_test.rs` | `crates/rt-engine/tests/cov_httpc_client_test.rs` | `179e8566308608c68ad425cb81fe890117785fa36457a7a390a87ed2f39f06a6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_httpc_server_test.rs` | `crates/rt-engine/tests/cov_httpc_server_test.rs` | `273043963a630e48a52053d628373e7544e4bf48e8e30d2c5470fc405ea4d08f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `tests/cov_io_queue_test.rs` | `crates/rt-engine/tests/cov_io_queue_test.rs` | `2c3126e12443bcbe3ccc4d7f918e36643c743e47a7ea8b8b1269b8b76abb73f0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_log_test.rs` | `crates/rt-engine/tests/cov_log_test.rs` | `4f28fc23ef382e621ccbf1342eae106b2077cccd6a52817ce98769b1974d0b9a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); the registry test holds the output lock that the settings test holds (fix log) |
| `tests/cov_memory_controls_test.rs` | `crates/rt-engine/tests/cov_memory_controls_test.rs` | `6943b6a67ab096af96777a55427e88a22c4d5758c3c2ece2aea8648ddb2011ad` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_memory_entry_points_test.rs` | `crates/rt-engine/tests/cov_memory_entry_points_test.rs` | `b92c5e8eab564d823d3d5caa0846e3f47248511422cc7f9dc3ee52adbc05eefc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_memory_test.rs` | `crates/rt-engine/tests/cov_memory_test.rs` | `14798b9f357f34c69f28a1f56a0a1e8db0461d8e4447e07ec526efda86d2592a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_callables_test.rs` | `crates/rt-engine/tests/cov_misc_callables_test.rs` | `09d6d534408f8ca3a2b0935e9ffefb1b8135922fbdbc975dfc9595b66b6613c4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_coroutine_test.rs` | `crates/rt-engine/tests/cov_misc_coroutine_test.rs` | `87207a0c9d37c0caca84f0ac9dca8392977a8fb488fd1475f97c3ebe86647ab0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_http_routes_test.rs` | `crates/rt-engine/tests/cov_misc_http_routes_test.rs` | `73869f93b8747c41142f1272393a25ee66e27a0c16e048618f827de00fb12870` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_http_server_test.rs` | `crates/rt-engine/tests/cov_misc_http_server_test.rs` | `554e6eb209156df627245fa99655f815bbb0fbff34650067ac2e0dd843b415a8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_json_test.rs` | `crates/rt-engine/tests/cov_misc_json_test.rs` | `258da7f7ae43ed6a5f2bf9e09d4a3035709ea6eb5de084cd0375218c784fe3c1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_rpc_types_test.rs` | `crates/rt-engine/tests/cov_misc_rpc_types_test.rs` | `c0aa30ea47f209c153352eafe8d01187be9b1cabfe784bdfc805f954b8807ce0` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_testing_test.rs` | `crates/rt-engine/tests/cov_misc_testing_test.rs` | `ac21d987906ac19d941facaf4ac10d24ed28b39575c222360411d1e812062b3e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_util_io_test.rs` | `crates/rt-engine/tests/cov_misc_util_io_test.rs` | `9c350a25117aa8aaf0b0a50b06d145ad521366db84687e20c78c8f7c61446ac1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_util_test.rs` | `crates/rt-engine/tests/cov_misc_util_test.rs` | `3847e04a5ce0d6f24d198cea587b2c9e38518314650714f1a77f126f30ed369d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_misc_websocket_test.rs` | `crates/rt-engine/tests/cov_misc_websocket_test.rs` | `250680b8de9f2f114c66039b851f998cc5bad6110754d13612242a563a11123f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov_net_dns_test.rs` | `crates/rt-engine/tests/cov_net_dns_test.rs` | `cac62368681bca912b6291b3b08c58b8844ddcf6ff1d701ad05ee2648ad589bc` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_inet_test.rs` | `crates/rt-engine/tests/cov_net_inet_test.rs` | `219680a71f7e3e208a5d50ebee59ddfd000ecac9b68fce8bac901dea2f6fe3ef` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_ip_test.rs` | `crates/rt-engine/tests/cov_net_ip_test.rs` | `4945ad248a9556a99ed7049fa9947ae9547530ee6f10b6ffcf836de375343bb3` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_native_stack_test.rs` | `crates/rt-engine/tests/cov_net_native_stack_test.rs` | `f2a460b4ed03fc0e9a7f6cd0db24d4db2d30d4dc530b04cb5b5e29970c6eb01c` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov_net_tcp_test.rs` | `crates/rt-engine/tests/cov_net_tcp_test.rs` | `4e4b48bd18753beba6d59a73838928d7f903bff4aa24f2526caec0ea76441979` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_tls_test.rs` | `crates/rt-engine/tests/cov_net_tls_test.rs` | `621c23fd6532102fcfb3dcb46d42acf6a5cb0f9b5fde0e35dc2ada2341fed27c` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_types_test.rs` | `crates/rt-engine/tests/cov_net_types_test.rs` | `03af6f662ad22faffbb11664a8bb6ac6d1092febf288119141b162230e1230a3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `tests/cov_net_udp_dhcp_test.rs` | `crates/rt-engine/tests/cov_net_udp_dhcp_test.rs` | `81063af068c60aae67b0f2e172f8ff33a5b74fdeb0f958bbc4fc13b4af227467` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_net_virtio_test.rs` | `crates/rt-engine/tests/cov_net_virtio_test.rs` | `ab45bbfc97186f34a132e2dc2b90764642ec4c5224b12303d949055e4f2a34e5` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_posix_test.rs` | `crates/rt-engine/tests/cov_posix_test.rs` | `f0b655b40e488c53009817a4cd26489301ee8cb08a2f49287bc227d488b3b1c3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_program_options_test.rs` | `crates/rt-engine/tests/cov_program_options_test.rs` | `d7902bf3cb8370279d4d9fe0c995232fdf3292266f81f442ae4266ad3584445d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_prometheus_test.rs` | `crates/rt-engine/tests/cov_prometheus_test.rs` | `1efbec594da827736253e0277e39d7557a67c406a8660dc3e2092cb8c161e7ea` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_reactor_api_test.rs` | `crates/rt-engine/tests/cov_reactor_api_test.rs` | `f2348e9fc04efa61abe3e11527e3650eba5cebb7140ed87b6f38a28d5fd08fa3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_reactor_files_test.rs` | `crates/rt-engine/tests/cov_reactor_files_test.rs` | `755367a1d5eaba82106e6ee1f74968b36f67d192de068952f0c26d8682b247a0` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_reactor_options_test.rs` | `crates/rt-engine/tests/cov_reactor_options_test.rs` | `6522553c25f794eac440e211dceab756f32dbd9df03cf5f80ea8f28787b2a351` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `tests/cov_regex_test.rs` | `crates/rt-engine/tests/cov_regex_test.rs` | `3192180a1a711ec6080873845bd54ade555ed64d328d996f3d80ab09f0f5846e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_resource_test.rs` | `crates/rt-engine/tests/cov_resource_test.rs` | `1d7fc1bb0176c45d34dd30f9adaeca1cee8316bb747167ed7a405fb537283799` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/cov_rpc_streams_test.rs` | `crates/rt-engine/tests/cov_rpc_streams_test.rs` | `c8d8e7f6f8517a0dab278ee876a4409283436cd1967002cf30b7800453969344` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_tcp_test.rs` | `crates/rt-engine/tests/cov_rpc_tcp_test.rs` | `8f37aef35ba51eba872f89ec6ac57ad47fb6c202dd36c0e4e2c7194c8dcc4a97` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_units_test.rs` | `crates/rt-engine/tests/cov_rpc_units_test.rs` | `916e71596d6f526e7a1e88256ba88fbe1ed8f89e1b85e125609e64b622769830` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_rpc_wire_test.rs` | `crates/rt-engine/tests/cov_rpc_wire_test.rs` | `ca16bb6b5a829441e4d1ba748766abe5c3f590a626332eea058666314376c287` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_sched_io_test.rs` | `crates/rt-engine/tests/cov_sched_io_test.rs` | `249e3acf6ce105b866ee3168f7ea36277d016708e913ef4393941861df51932e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_scollectd_test.rs` | `crates/rt-engine/tests/cov_scollectd_test.rs` | `b34c8da2bf9b7b4e63fb8ab7d8f6df4c14900f0e75e29c6a55ec1a5774c71673` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_sharded_test.rs` | `crates/rt-engine/tests/cov_sharded_test.rs` | `57390f1369608da8a754195d56eca360164bf74ad224ebc58051e32f0e60310b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_simple_stream_test.rs` | `crates/rt-engine/tests/cov_simple_stream_test.rs` | `b3f5616c79ff513ea145964d826155fbdfe12f0758df076d8cddb7296d7d5efd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_slab_test.rs` | `crates/rt-engine/tests/cov_slab_test.rs` | `6c9d4eea50e708d65004e60ac7bdf43eec96e18a3b41404ee69f2956d929c984` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_small_utils_test.rs` | `crates/rt-engine/tests/cov_small_utils_test.rs` | `b1189583bd6940e03a2fa0e3a00cdfad9783976d59ee3f26052b36602b394a88` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_smp_resource_test.rs` | `crates/rt-engine/tests/cov_smp_resource_test.rs` | `aba47f5613fb4dc4a172bc6f48c392d5559364fcfa44f3db74021b7fed0434db` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_smp_test.rs` | `crates/rt-engine/tests/cov_smp_test.rs` | `ca031a76066490a882fc65f96b25763ef9176a5796c66494abc110c2d5bd2ff8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cov_yaml_test.rs` | `crates/rt-engine/tests/cov_yaml_test.rs` | `7575a44af03468ab1a4208b93ceb99c733fb21fae16f0a85e5f4b2209321ecda` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/cross_shard_churn_test.rs` | `crates/rt-engine/tests/cross_shard_churn_test.rs` | `e2119ab86ba64d8a131864dd031458204d9fab58462ec3a7a4670c7f69878550` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/data/api.json` | `crates/rt-engine/tests/data/api.json` | `18f024dfc9059a2455a6fa1871e7a4e721ab67b907d432c815146c8ab20ae12d` | kept | |
| `tests/data/cert.cfg.in` | `crates/rt-engine/tests/data/cert.cfg.in` | `c694a1ffea7f4f49ec3a1a229a998d3ce36077677199cf3101f24b40a75bfd44` | kept | |
| `tests/data/conf-example.yaml` | `crates/rt-engine/tests/data/conf-example.yaml` | `5bac04512ae6f640b20004837d13b0b4b226b635cbf245d55b76f46a77f18229` | kept | |
| `tests/data/dh-params.der` | `crates/rt-engine/tests/data/dh-params.der` | `39b142763b76e0111a89ba5bcfe8c3dbde794a4bc943886399f09995261783ff` | kept | |
| `tests/data/https-server.py` | `crates/rt-engine/tests/data/https-server.py` | `333592e7d554e5a1ee49b6cc653fc5f5a1f0a44043a0b9867e7e2c44b5690e61` | kept | |
| `tests/data/json2code_test.py` | `crates/rt-engine/tests/data/json2code_test.py` | `7566b524a4067800eade3d8fc027f22faab7765aacf705b932f45f1f2ba363a2` | kept | |
| `tests/data/prometheus_test.py` | `crates/rt-engine/tests/data/prometheus_test.py` | `63e89d18b9ea8cb71b1b55b96e80662acb7b03c44f20c2d60e5592398762fccb` | kept | |
| `tests/data/tls-ca-bundle.pem` | `crates/rt-engine/tests/data/tls-ca-bundle.pem` | `1ec41b0ddbe8c6a7e1d9b4f6abbadcac6a6ec7c7e3373016762f3af8aa14ef22` | kept | |
| `tests/defect_alloc_failure_nested.rs` | `crates/rt-engine/tests/defect_alloc_failure_nested.rs` | `5afce56f1693469d9e39f4358dcf488d65dbf39ca713798510feb7d97351032c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_content_replace_sink.rs` | `crates/rt-engine/tests/defect_content_replace_sink.rs` | `50a49040273feaa55373049767a7ad5d4efb92d0567420bf51f680bc616a2bda` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_convert_decimal_bufsz.rs` | `crates/rt-engine/tests/defect_convert_decimal_bufsz.rs` | `4b4ce6e9975b86956bbb656bd67c378d8a1d138e09e1bb7020209422c861aea2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_datagram_source_length.rs` | `crates/rt-engine/tests/defect_datagram_source_length.rs` | `62fef05905f5077d167a30002e38a9694e4d4f22acf56706a77148b18836a10c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| — | `crates/rt-engine/tests/defect_deleter_chain_recursion.rs` | — | new | |
| `tests/defect_dh_params_der_file.rs` | `crates/rt-engine/tests/defect_dh_params_der_file.rs` | `8809a16ab8bb9c3a6793357d223f41ebd1e03c9c7de733023db08bbf96f019fb` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_dhcp_reply_checks.rs` | `crates/rt-engine/tests/defect_dhcp_reply_checks.rs` | `6fb3072a64ebac1d2d41fc5e6203863b32c66911d8bfc4757fcf7f25a9b8e26e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_directory_handler_traversal.rs` | `crates/rt-engine/tests/defect_directory_handler_traversal.rs` | `188abf239c0e51f40c92129ce504bf7596a0d475dc0a6b350784e260306e2d8e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_engine_test_abort_scope.rs` | `crates/rt-engine/tests/defect_engine_test_abort_scope.rs` | `e34eac44f653e6b7c939a62b6d3cf37950ddd8906fe03c42137c55fc1a3515a4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_epoll_error_spin.rs` | `crates/rt-engine/tests/defect_epoll_error_spin.rs` | `a1455c1ba90e4233689ced0a246e59dcb235cfc2f126d5bd5875c2e56a565971` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_execution_stage_group_rename.rs` | `crates/rt-engine/tests/defect_execution_stage_group_rename.rs` | `3dec7fd4f8951871d34e6a0000009cf9b908f33aa6db758529114e3c78fa61b4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_file_handler_redirect_query.rs` | `crates/rt-engine/tests/defect_file_handler_redirect_query.rs` | `e6463f1c3ab6b418143426dda3e0ee09709d1bd5b3e68b336b4e01b40ee82ed4` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_file_iov_read_at_size.rs` | `crates/rt-engine/tests/defect_file_iov_read_at_size.rs` | `6c1ae1df6575c9086ae505e24b786c039d292c64ce28a2aa90356cacc8f23c8f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_file_zero_range_per_fs.rs` | `crates/rt-engine/tests/defect_file_zero_range_per_fs.rs` | `7e0e3de81467d9636e774965655db2b834c0ea05f6762f5076d8caed2db5d6a7` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_filesystem_error2.rs` | `crates/rt-engine/tests/defect_filesystem_error2.rs` | `49e6231b1505bd1086740e49fb0020a131db93a3e4be12b599a871ccb01837b9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_forwarded_connection_no_listener.rs` | `crates/rt-engine/tests/defect_forwarded_connection_no_listener.rs` | `092f9598ace89434c21c9cf0a5a1b495b1217e19334ddd192c80d5e48693ed76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_fstream_short_write.rs` | `crates/rt-engine/tests/defect_fstream_short_write.rs` | `e810a302645dee53e7816683f608bfebaf3d21dc6575d1a710cf60b0ec1fb5dc` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_highres_timer_cancel_in_callback.rs` | `crates/rt-engine/tests/defect_highres_timer_cancel_in_callback.rs` | `ddfc462b46caecf6f26ac6f61d98cfd4b63d22f0e346e94ba1418e74247f1b44` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_http_content_length_overflow.rs` | `crates/rt-engine/tests/defect_http_content_length_overflow.rs` | `e5e9d6f3e6ca3bac370d83bd5fafc3b853dfbc231838b21520395ec0386995d1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_http_request_size_limit.rs` | `crates/rt-engine/tests/defect_http_request_size_limit.rs` | `edbff59c27e4a6bd0bccb646279c3300765bb3e93609a2ac86d3c49085cbcf66` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_http_unknown_status.rs` | `crates/rt-engine/tests/defect_http_unknown_status.rs` | `549a223bdb493e3ba2cdd26e557c8a2545f89a811253772bcc560f63d60869b5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_httpd_reply_errors_once.rs` | `crates/rt-engine/tests/defect_httpd_reply_errors_once.rs` | `ab58118b847327c7ea423486eb962b0b5b37cd8677879d96062b6674bf60ee3e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_input_stream_skip_eof.rs` | `crates/rt-engine/tests/defect_input_stream_skip_eof.rs` | `807fa713ac5dd30eff3e2c92265bf3beed5217cac1a13f12fbb132844307336f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_io_class_destroyed_with_group.rs` | `crates/rt-engine/tests/defect_io_class_destroyed_with_group.rs` | `e38b895bd700c7421e8b11d3b5310b05d9f35c3ed081bd479cd85a23196ec627` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_io_group_huge_write_rates.rs` | `crates/rt-engine/tests/defect_io_group_huge_write_rates.rs` | `0d9270e7c3f9fc2769bf4f741d4845ad2d30b365df0a0bf7bef93ec5b7c0a5ed` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_io_queue_unconfigured_cost.rs` | `crates/rt-engine/tests/defect_io_queue_unconfigured_cost.rs` | `469978f4305d33c1ec53dc04b480b65f46c445c516297ef0ef0f01e0b9900316` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_io_wake_for_first_request.rs` | `crates/rt-engine/tests/defect_io_wake_for_first_request.rs` | `cf01ff2e7d52395c94422db427114f9100791789ca019377f9e2fe9747f56dd1` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_ip_header_length.rs` | `crates/rt-engine/tests/defect_ip_header_length.rs` | `74f7676c6b38f9620ab6c8dcb97ae9df68b81e28acdbfbea488949300a3d1e40` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_ipv6_datagram_dst.rs` | `crates/rt-engine/tests/defect_ipv6_datagram_dst.rs` | `55fa5793b49b2d10d147955aeffedcdd26299d6fb50696f9b2b5507ca87fae49` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_log2_signed.rs` | `crates/rt-engine/tests/defect_log2_signed.rs` | `5d8ebcc0d7fd2283a112f552c7f3364d938e4110273f010e122d73a031481146` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_memory_aligned_page_overflow.rs` | `crates/rt-engine/tests/defect_memory_aligned_page_overflow.rs` | `93c07d0625c456861b6d808dfc74aff059f296b007f1883caf5a0d8e3f1c51b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_memory_calloc_overflow.rs` | `crates/rt-engine/tests/defect_memory_calloc_overflow.rs` | `88b8de2a4d8bf5a0c60c24db8ad05d19f4ee7ac75dcb317ba17e772e7576eaaf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_native_device_config_errors.rs` | `crates/rt-engine/tests/defect_native_device_config_errors.rs` | `0fdaa5e2157d7d5166cf659d0bd75fa5e336e346eba6463397e556baa48dca40` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/defect_native_stack_failed_new.rs` | `crates/rt-engine/tests/defect_native_stack_failed_new.rs` | `7172e28c2475bf29e9320ece3ff36de971c411e714791ba229251ce297112ab2` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_numa_table.rs` | `crates/rt-engine/tests/defect_numa_table.rs` | `71e553f8d1082917dabfb56de01e307fb5326137449f2304ce65048bdae1d77c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_packet_display_escape.rs` | `crates/rt-engine/tests/defect_packet_display_escape.rs` | `dfa012b2dff195ba34ca51f274703b35267256ea113b48764f8655c629c2c5fb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_reactor_busy_time.rs` | `crates/rt-engine/tests/defect_reactor_busy_time.rs` | `8e6fc68d66f2e0f831769382f2bf07f1d1e504e4d354a03385dcd4dc31538856` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_refused_sleep_no_syscalls.rs` | `crates/rt-engine/tests/defect_refused_sleep_no_syscalls.rs` | `a56d45d7e6f7c4550f5c48d7da7212787b32db936cad9a71e963d4b8efa74e8f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_remote_address_unconnected.rs` | `crates/rt-engine/tests/defect_remote_address_unconnected.rs` | `777cc27fcdabe41b2925043f310d86b99e5e08b33d301972646ae8b925a7fdf6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_rpc_missing_auxiliary.rs` | `crates/rt-engine/tests/defect_rpc_missing_auxiliary.rs` | `1b45e7bf1d5038e4547084461cdc5c0a1275a5018f31dc1e65367b1a42540147` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_rpc_sink_backpressure.rs` | `crates/rt-engine/tests/defect_rpc_sink_backpressure.rs` | `1c2997d355b569580d554b79f7b2f7cd9581ec7a1bd00097a43f8249b726486f` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_rpc_stream_end_on_close.rs` | `crates/rt-engine/tests/defect_rpc_stream_end_on_close.rs` | `0574a215e42ba938f66a7eaba87e412c8ac1ffd3dfe0d22f6b6cd52029d52ead` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_scollectd_wire.rs` | `crates/rt-engine/tests/defect_scollectd_wire.rs` | `2f463cbbbe8c052fef8c6bd65cefc1009beb2de6d9a9b69ce868096637ca3453` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_semaphore_abort_serves_next.rs` | `crates/rt-engine/tests/defect_semaphore_abort_serves_next.rs` | `18bc9c8af69eb21ce3f79a9b4eb9e22c71e27a13141c08a5ee9a64a25ccf5d99` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_server_socket_empty.rs` | `crates/rt-engine/tests/defect_server_socket_empty.rs` | `3755f1e2ff5215db009ee2239deb17153c20ffb130f341b4d98f67c72aa7d290` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_sharded_shared_from_this.rs` | `crates/rt-engine/tests/defect_sharded_shared_from_this.rs` | `ba9412c27d772aefd6c048c579c804862591078fc51b37ca1ef6938adc5a50de` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_slab_limit_new_class.rs` | `crates/rt-engine/tests/defect_slab_limit_new_class.rs` | `186a1e2d276ad72f5a350c83762474b16e312df67ed6d6f1af793dc05d893a17` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_slab_one_object_per_page.rs` | `crates/rt-engine/tests/defect_slab_one_object_per_page.rs` | `faae295e3ed15247c3bede2a9ba5aa6c8c7be630e4f751587dd6706af5eae5b2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_sleep_abortable_already_aborted.rs` | `crates/rt-engine/tests/defect_sleep_abortable_already_aborted.rs` | `45a5d3200d9bcd4c322d0f2b1951fbf57140f43627be4addcd6a2e71a3756e59` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_sleep_interrupts_every_shard.rs` | `crates/rt-engine/tests/defect_sleep_interrupts_every_shard.rs` | `f08f8ba65f56bb7188b483037f10095cddf753807a6ef2e32a7921fed2ab5c7f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_smp_batch_latency.rs` | `crates/rt-engine/tests/defect_smp_batch_latency.rs` | `7ceefc048bf031589979106d78c2c6951b01323644d800255359a8d230e4b04e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_smp_message_waits_for_quota.rs` | `crates/rt-engine/tests/defect_smp_message_waits_for_quota.rs` | `1999cb5e83d6d53c6d9c6845cef01b163965dafc6fe5b77ab9d298d82f0641bf` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/defect_smp_remote_panic.rs` | `crates/rt-engine/tests/defect_smp_remote_panic.rs` | `87945aa4b04cbf95a89212723479500b51f98e317e75b1b5cf837cba61f46cdd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_tcp_half_open_reset.rs` | `crates/rt-engine/tests/defect_tcp_half_open_reset.rs` | `942477015fca308e6a1caf32e5c20b366d8a33d47ff6e5e451e5219c136de979` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_tcp_mss_and_simultaneous_open.rs` | `crates/rt-engine/tests/defect_tcp_mss_and_simultaneous_open.rs` | `488f6f72e34557f54d47f9296b999334a428ab5607049d73863446d474677de4` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_thread_panic.rs` | `crates/rt-engine/tests/defect_thread_panic.rs` | `55f1bf26c0604a4da89db869ad043a09924d67c5fac8e1c7e824021a92039d22` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_timer_set_adjacent_deadline.rs` | `crates/rt-engine/tests/defect_timer_set_adjacent_deadline.rs` | `7787cbab13fab98524dc6b4c0629c92afb4abdad84b8793586bb8b84ad20920f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_tls_handshake_output_pending.rs` | `crates/rt-engine/tests/defect_tls_handshake_output_pending.rs` | `5ed096b0568dc78cfdfc723d5b71860465fa191526045187e4b85ddcc2c16f32` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_url_decode_hex.rs` | `crates/rt-engine/tests/defect_url_decode_hex.rs` | `cda7c9f268b1205f055cc40a963bc3c2677d709203ac847e443b97ef7491479a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_vring_completion_count.rs` | `crates/rt-engine/tests/defect_vring_completion_count.rs` | `1ca61a08933ce2064f0c41b0bde4885ea7322a52f7473a1f9671176955d7e6d6` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/defect_websocket_failed_upgrade.rs` | `crates/rt-engine/tests/defect_websocket_failed_upgrade.rs` | `891d38cad0ad013db3b0c3cdfd13a6ea6f1857c7ac365f2238a9c3d2f71eaa7f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above its `#![cfg(...)]` so the empty crate on other hosts keeps its documentation (D-056); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/defect_websocket_ping_payload.rs` | `crates/rt-engine/tests/defect_websocket_ping_payload.rs` | `a35d0c5efb3ae6ca16d2459d918b7f60b1598abf2d805b9a39879f1c29398472` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |
| `tests/defer_test.rs` | `crates/rt-engine/tests/defer_test.rs` | `2bfc636fd663e6982d1309b9617a8c649128aa8e31a1642a49e78b60bccde363` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/deleter_test.rs` | `crates/rt-engine/tests/deleter_test.rs` | `25f09d07bda1fcfd85a7f25cfbaef82f5513b098a41345f8a307e9f63ad25f18` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/directory_test.rs` | `crates/rt-engine/tests/directory_test.rs` | `4a64791a85bbd9b8a849a0308a7660a54f91aa8b466e8953296053939b205d2b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/distributed_test.rs` | `crates/rt-engine/tests/distributed_test.rs` | `323e68f2610de9303cce193275b78383d91bad8fe10769157e3ea0c38c348d97` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/dns_test.rs` | `crates/rt-engine/tests/dns_test.rs` | `5aba4c51e1c3b01f0b30a6b965872f0570e75cb5c50df117ac9b1dca5140870a` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/entry/alien_test.rs` | `crates/rt-engine/tests/entry/alien_test.rs` | `187b3bdb63d3e95a3c45516e08c4c9a618cdf9e44e9e0b9dc1b4576076b85a7e` | kept | |
| `tests/entry/allocator_test.rs` | `crates/rt-engine/tests/entry/allocator_test.rs` | `e44f3043cabd7b3462c6174f6bea0a660099c822caeae19c41b3d4abeb27d1dd` | kept | |
| `tests/entry/app_template_test.rs` | `crates/rt-engine/tests/entry/app_template_test.rs` | `af6b874000134cae90b3adc0d92a7b3cb83750a95a5ff6aeac86057f9cfa1c30` | kept | |
| `tests/entry/cov3_core_startup_options_test.rs` | `crates/rt-engine/tests/entry/cov3_core_startup_options_test.rs` | `64ea950ce4961ed44996c76ada4e3a141dcbf2708b58b42e291f4e6b930be4f1` | kept | |
| `tests/entry/cov4_err_disk_test.rs` | `crates/rt-engine/tests/entry/cov4_err_disk_test.rs` | `a6d5a5f6d01f80605fdd0cef62c779d76f3d5e8cfb73109d45722fc74ddaf0c0` | kept | |
| `tests/entry/cov4_err_dns_test.rs` | `crates/rt-engine/tests/entry/cov4_err_dns_test.rs` | `512563877b042dc0c9b50d307a932dc4e8958163173058a86c8afd8b335fe8aa` | removed | |
| `tests/entry/cov4_err_net_test.rs` | `crates/rt-engine/tests/entry/cov4_err_net_test.rs` | `d45121fcabdff652889351436d70e98644a200d22a7ae59ef841ae9d88a78701` | kept | |
| `tests/entry/cov4_rest_app_test.rs` | `crates/rt-engine/tests/entry/cov4_rest_app_test.rs` | `be5955fcc02ca320ec4334e98c874ce97c1412453a22a26752beb881d09a6553` | kept | |
| `tests/entry/cov_reactor_options_test.rs` | `crates/rt-engine/tests/entry/cov_reactor_options_test.rs` | `db8561a45611f180bc790397560ecae24d34d7d9922b3c64f92a2065dcd3ad3a` | kept | |
| `tests/entry/defect_epoll_error_spin.rs` | `crates/rt-engine/tests/entry/defect_epoll_error_spin.rs` | `f9f18d71fec47e50d67c8554f65bb172989d539e378377ead8019b7d80427e39` | kept | |
| `tests/entry/defect_forwarded_connection_no_listener.rs` | `crates/rt-engine/tests/entry/defect_forwarded_connection_no_listener.rs` | `3cc4b5213e85f4ede7d0f9d8a88f48a18b3328a9a219fc198a7890b0936fd751` | kept | |
| `tests/entry/defect_refused_sleep_no_syscalls.rs` | `crates/rt-engine/tests/entry/defect_refused_sleep_no_syscalls.rs` | `e4d8e048a2599bbe1cb6054a41db94a369f1942542d5bbb2c641cfa49fa4d701` | kept | |
| `tests/entry/defect_sleep_interrupts_every_shard.rs` | `crates/rt-engine/tests/entry/defect_sleep_interrupts_every_shard.rs` | `c76df2f1b9430f84fb3084e37d7c5f6dcdc17684fcdeb50d6b2ad4f5baa310c2` | kept | |
| `tests/entry/defect_smp_message_waits_for_quota.rs` | `crates/rt-engine/tests/entry/defect_smp_message_waits_for_quota.rs` | `3fba5f265fe25e5cf8962eb373b9b11c3018b78a248398d22ec0890577c8313b` | kept | |
| `tests/entry/directory_test.rs` | `crates/rt-engine/tests/entry/directory_test.rs` | `ead46032428d7e22f003fe17b020b4463d12ab862251d8a5f0aa391320be0583` | kept | |
| `tests/entry/hrtimer_busy_reactor_test.rs` | `crates/rt-engine/tests/entry/hrtimer_busy_reactor_test.rs` | `08a4ebaf747856c8498a70e0e9ba70882c7529a8e91b2790aaef89265f7a5cc5` | kept | |
| `tests/entry/metrics_tester.rs` | `crates/rt-engine/tests/entry/metrics_tester.rs` | `9a3e6a10b8ec7eafc9f0d9003ef44bb38bc3ee77f771b1a5fae9bafcc15b3146` | kept | |
| `tests/entry/perf_aio_allocating_write.rs` | `crates/rt-engine/tests/entry/perf_aio_allocating_write.rs` | `c1e79d8918abdc4c9dcbb2972e7e3657d6091bd2ab19018ff421facd4bee6be7` | kept | |
| `tests/entry/rest_api_httpd.rs` | `crates/rt-engine/tests/entry/rest_api_httpd.rs` | `cff024ed76f7d475d7001475ab3fec7d84759810d892d888e3ac2dc9fc0317d9` | kept | |
| `tests/entry/scheduling_group_test.rs` | `crates/rt-engine/tests/entry/scheduling_group_test.rs` | `a61c8581ac822486a5d0da9b697cb83fe232aed5a4b53001d4cff3b2b13e1913` | kept | |
| `tests/entry/slab_test.rs` | `crates/rt-engine/tests/entry/slab_test.rs` | `be47f785f0055987e99ddd2a6c336f12a0e3a02f2ecc9649bbec877fc434c31e` | kept | |
| `tests/entry/smp_cross_wakeups_test.rs` | `crates/rt-engine/tests/entry/smp_cross_wakeups_test.rs` | `ee7675e9a1cb37861c75b78fc45417f85e13c3ff99d0f8e96d09aabad4b6e5c0` | kept | |
| `tests/entry/smp_test.rs` | `crates/rt-engine/tests/entry/smp_test.rs` | `4e8560d38dbdec8fcdf95969f0d0d8663b3866e56c8adcfd63685ce2794acd54` | kept | |
| `tests/entry/thread_context_switch_test.rs` | `crates/rt-engine/tests/entry/thread_context_switch_test.rs` | `6f65321015026846263dc8e104e63ceeb6566f30bc5d7ec60a6b38d502ea94ab` | kept | |
| `tests/entry/timer_test.rs` | `crates/rt-engine/tests/entry/timer_test.rs` | `8789d490a6dcd1d0449b025776c8d82a6c5f77dadeeacad7e5503e30cf347d6a` | kept | |
| — | `crates/rt-engine/tests/entry/unwind_count_test.rs` | — | new | |
| `tests/exception_logging_test.rs` | `crates/rt-engine/tests/exception_logging_test.rs` | `b171c340ddd86a4baafbdc339672f0d3ed5b3d961c3405de7d7246e907879cd2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/execution_stage_test.rs` | `crates/rt-engine/tests/execution_stage_test.rs` | `009110286d391c7f5935a18c270cf64447a440a80289a647c7542c11d22682e5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/expiring_fifo_test.rs` | `crates/rt-engine/tests/expiring_fifo_test.rs` | `7005fa3b8c66d1fe92e9350bc54e5bbc644cf0c0fa88e19013d57a18813218fb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/fair_queue_test.rs` | `crates/rt-engine/tests/fair_queue_test.rs` | `8aa50f088a9eddc55d2307f2e20bbc98d7ac700b0dab8632e6250f35e717c977` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/file_io_test.rs` | `crates/rt-engine/tests/file_io_test.rs` | `9482933a3056d0ed7c57d31e3a3c8265e6f03832585fd8869c47c67ff75acaa6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/file_utils_test.rs` | `crates/rt-engine/tests/file_utils_test.rs` | `56b6a465643511265e133d6013cd1166d409a46d0b43273ffac838607d475d4b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/foreign_ptr_test.rs` | `crates/rt-engine/tests/foreign_ptr_test.rs` | `431a718c6c057292513ebd715eb5e5eb2440ad5405c4c2e0a05878f02d48767d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/fsnotifier_test.rs` | `crates/rt-engine/tests/fsnotifier_test.rs` | `4d6089bb1049617d319dd33fd0dd657ab90e06b03c44e69407da5e828de98116` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/fstream_test.rs` | `crates/rt-engine/tests/fstream_test.rs` | `bcc71eac7681d74974cfb30f849c7ab5d32397a6a46035473943580c2cbc5b12` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/future_node_pool_test.rs` | `crates/rt-engine/tests/future_node_pool_test.rs` | `3ca1e0120d70a897926f3f4bf034caf34da3a3991aae94d618344bf3ce322d12` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/futures_test.rs` | `crates/rt-engine/tests/futures_test.rs` | `991b03c6e2af713de3bf60aadc91811924059ba6ce6656cbba31762d1cf22243` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/gate_test.rs` | `crates/rt-engine/tests/gate_test.rs` | `b363cf82f263a21cd71c5b800104499ba63f99f4ba5adcf5df4e676c8e117268` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/hrtimer_busy_reactor_test.rs` | `crates/rt-engine/tests/hrtimer_busy_reactor_test.rs` | `20aecd43026f79e5a229d2ff926a319597fa470e11192bed1860d9b32526b061` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/httpd_test.rs` | `crates/rt-engine/tests/httpd_test.rs` | `0e36359d3456ff6c3c17b56f77063a4bb7ac55f3f0326fdcea682b9f9350b0cb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| `tests/io_queue_test.rs` | `crates/rt-engine/tests/io_queue_test.rs` | `ed25e36299e3fa8530f006de0ad0410f6083c0f6a3e052fee383268b37a37b4f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/ipv6_test.rs` | `crates/rt-engine/tests/ipv6_test.rs` | `d839952ce4e07a7e49ddd901cd782dee5f8a7238c64b605bc83f8434aab1bd5c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/json_formatter_test.rs` | `crates/rt-engine/tests/json_formatter_test.rs` | `db9139bcab4b50d23b836cc025133e51f173a4bfcde8b15c51e4693f33dd5a2c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/libc_wrapper_test.rs` | `crates/rt-engine/tests/libc_wrapper_test.rs` | `5e8f8aa6c43cc641775df5eb93fb10f59bd901e4d9cc9ca8f6e406533bd43e04` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/locking_test.rs` | `crates/rt-engine/tests/locking_test.rs` | `11e503738d837607e0c5a9c2e2407575998902103f36f42726cd6975b36a974e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/log_buf_test.rs` | `crates/rt-engine/tests/log_buf_test.rs` | `44b9c6f992af6ac919859c7d33044ac64bd4569e3678d5892dcbdfd5ed02948d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/lowres_clock_test.rs` | `crates/rt-engine/tests/lowres_clock_test.rs` | `04c470817cf16b7f4892cd3c976f1f3365193348906bf1e8f78c92ee39b2c811` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/metrics_test.rs` | `crates/rt-engine/tests/metrics_test.rs` | `3fd5658ac239cfb4527e18ea683de8e77c23da884a76c768a6d2e13393f89d8c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/metrics_tester.rs` | `crates/rt-engine/tests/metrics_tester.rs` | `20e8ef5f14e0a68b586e915efdb4cec7492c04f9f2bfdd193955dbbc6ec8daeb` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/net_config_test.rs` | `crates/rt-engine/tests/net_config_test.rs` | `76ae9b64776cc346f4cdffb14e35e8d5011d0602406390f78429ee260ce2490f` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/network_interface_test.rs` | `crates/rt-engine/tests/network_interface_test.rs` | `5c9d08fab2fa6c4a4fde0c053e14419844be3ab2d9a9b6d24423b5274610a68b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); native stack, DPDK, virtio, RPC, LZ4 and scollectd removed; the POSIX stack is the only network stack (002 FR-003) |
| — | `crates/rt-engine/tests/no_c_libraries.rs` | — | new | |
| `tests/noncopyable_function_test.rs` | `crates/rt-engine/tests/noncopyable_function_test.rs` | `ebeeadf0a7e0dcc9278926f3617db77d76e5e61f424fdc567c1f9aa1da67ad76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/output_stream_test.rs` | `crates/rt-engine/tests/output_stream_test.rs` | `552d3f4c6fa4570b17fcd94c4bd9d624861e9deef16e2f198b63199bcbbf6c3d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/packet_test.rs` | `crates/rt-engine/tests/packet_test.rs` | `8f96aed780df08fc11d7a7b079e6e89587b5cecd41169a80b0301a1f4ad7cecd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/perf_aio_allocating_write.rs` | `crates/rt-engine/tests/perf_aio_allocating_write.rs` | `0d021fffe6d7d7fc840fc8062182df8754a7c4e661def5682d6b717d6f3bf219` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/pipe_test.rs` | `crates/rt-engine/tests/pipe_test.rs` | `4fe73acdddb806d40193a57aad155cc3e456756448b07a7796fee72172165d6b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/program_options_test.rs` | `crates/rt-engine/tests/program_options_test.rs` | `e036bd109fe394a3c31d3772f991df366c5700cd3b6e3b479f5c90e69b592a49` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/prometheus_http_test.rs` | `crates/rt-engine/tests/prometheus_http_test.rs` | `bbca98a0986a7f8e9fdcec94a6b5dab19308984eceb3a4a013ffabaf14e11dc2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/queue_test.rs` | `crates/rt-engine/tests/queue_test.rs` | `c7459d77085011b0259ab4b783e23813d7b1cf5f37c6c99577cc6f2c85e65bf3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/release_free_memory_test.rs` | `crates/rt-engine/tests/release_free_memory_test.rs` | `8da14020953492286e3ea20a72563b1dd53293bf867b1d49859f5a7f67e7f644` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/request_parser_test.rs` | `crates/rt-engine/tests/request_parser_test.rs` | `0bfe5900d1452f09f2ccdc1f5b36595f45c116148a60c955b58e39e497b4e12c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/rest_api_httpd.rs` | `crates/rt-engine/tests/rest_api_httpd.rs` | `362683197dbb86eb751212095037c5688b67fe61b45378deb8eb517e4b329f39` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/rpc_test.rs` | `crates/rt-engine/tests/rpc_test.rs` | `396ec311a5c165f7e3a678a1ecab000017c0b0c59914efdb2f81884339be3374` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/scheduling_group_test.rs` | `crates/rt-engine/tests/scheduling_group_test.rs` | `93484548ada9bdebdfcb93ca9e4ae9bb475bd5f005c728dc6f39af2a757cd909` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/semaphore_test.rs` | `crates/rt-engine/tests/semaphore_test.rs` | `be2ee4400a50da484842ab38d07c3e17aa4e382f1ff109d6eb92be9f7d5dec5a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/sharded_test.rs` | `crates/rt-engine/tests/sharded_test.rs` | `4054ec08913af36a180868bcda664859e00bc59e0e327c77814e39adfd3f4e8d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/shared_ptr_test.rs` | `crates/rt-engine/tests/shared_ptr_test.rs` | `8f9bb14dc769d589c122db7c619009746c786f19ffba80791cc336493d470e76` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/shared_token_bucket_test.rs` | `crates/rt-engine/tests/shared_token_bucket_test.rs` | `bd1244cea122ff4c4987730092d1be8ce8e3e788483b68d2d22df290a79f86c5` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/signal_test.rs` | `crates/rt-engine/tests/signal_test.rs` | `0c7af687dddb4566179bd04f315db944b9214337ad5a9575fbb478d3dd6cc2b6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/simple_stream_test.rs` | `crates/rt-engine/tests/simple_stream_test.rs` | `61d568c3794b4d9e6be2959ba0f81fca97046107ae2809a6ed93934a1e783b9e` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/slab_test.rs` | `crates/rt-engine/tests/slab_test.rs` | `81a8373467b6ab87e89c71ca8c1ad48f8f34ecb5ad8681a5b5334aeb99c47e7d` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/smp_cross_wakeups_test.rs` | `crates/rt-engine/tests/smp_cross_wakeups_test.rs` | `6344a16ce7a2a7ed050a656aea1c1a2219170fcc11f316a50b58b9e310585086` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/smp_test.rs` | `crates/rt-engine/tests/smp_test.rs` | `bf6ecda4e3739d651bd6b1fc212f7238f13056037baa79cda775039d0ece7204` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/socket_test.rs` | `crates/rt-engine/tests/socket_test.rs` | `ed20d997a84b6820e93b6c6f6d5646227d64baa7c1d7c73c8f9dc52dd39d9d0a` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/source_location_test.rs` | `crates/rt-engine/tests/source_location_test.rs` | `db55008de20487d22c40a56238045a0dddd241dab033ce8e2474f56b7a9da196` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/spawn_test.rs` | `crates/rt-engine/tests/spawn_test.rs` | `d144413d9ccb0e178c0e2f1463a7ce57b2111a2c811c6cc1a78b1022732a0d05` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/sstring_test.rs` | `crates/rt-engine/tests/sstring_test.rs` | `e566be2cd5fb480689e8476bb634cb17952f130ad514a8e239cd84ca73e007d3` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/stall_detector_test.rs` | `crates/rt-engine/tests/stall_detector_test.rs` | `ca17b0538eee07985c6a4f7aa34318904b44fba2e65a139e5728ff62484325c6` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| — | `crates/rt-engine/tests/static_musl.rs` | — | new | |
| `tests/stream_reader_test.rs` | `crates/rt-engine/tests/stream_reader_test.rs` | `c2982acbc9b3dbb9b8b0c5979c779cc4826ed0e6026de92ab605b25839144318` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/task_block_cache_test.rs` | `crates/rt-engine/tests/task_block_cache_test.rs` | `724fdd458485cbf768b316a7b6c9198aba0856b5d91fd8265bb965ca0c865e47` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); crate documentation moved above `#![cfg(target_os = "linux")]` so the empty crate on other hosts keeps its documentation (D-056) |
| `tests/tcp_option_test.rs` | `crates/rt-engine/tests/tcp_option_test.rs` | `c489a76d82921c909923343cd7fa55e896ba95896a122ebfd6808dec5fbdeb8e` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/thread_context_switch_test.rs` | `crates/rt-engine/tests/thread_context_switch_test.rs` | `d457e9e50c5465eec7de5f721827c261de5c92fba5b0aa2da2ebd3f07c12bccd` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/thread_test.rs` | `crates/rt-engine/tests/thread_test.rs` | `604e214d801fe1be713e36f9b73087ef87644296c4cba85bd7e4588a8c8687c9` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); the guard test no longer calls `util::valgrind`, a module the engine does not have; it compiled only with stack guards on, which were never on before (fix log); the same test's function-to-integer cast goes through a pointer and its attributes are built in one expression, the two Clippy findings that code had once it compiled |
| `tests/thread_test_case_test.rs` | `crates/rt-engine/tests/thread_test_case_test.rs` | `72bbfdd51687b1c652700409814425e17b9303c9aac9f5eb9693bb448a379d81` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/timer_test.rs` | `crates/rt-engine/tests/timer_test.rs` | `11412b83a72a69a743e4583124dc3ada61ed368d5fe640edcd570391f177a552` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); `#![cfg(target_os = "linux")]` added because the engine exists only on Linux (D-056) |
| `tests/tls_test.rs` | `crates/rt-engine/tests/tls_test.rs` | `547b350b8f3d0d9c5b23a394ccbfde2ee79b018dcfc9458f1b4a6dabfde2cfc1` | removed | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/tuple_utils_test.rs` | `crates/rt-engine/tests/tuple_utils_test.rs` | `efbe0c5f01a133c018876eeb859a834567e8ac8303342b8cc497ef58e56815e8` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/uname_test.rs` | `crates/rt-engine/tests/uname_test.rs` | `5d1f309ce14d5c6c81bc3b302cc2715e62c2660c1f794892f892aaf35c47261b` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/unix_domain_test.rs` | `crates/rt-engine/tests/unix_domain_test.rs` | `5caabf5e6b013ea6bf3f744f65b316cd7f0806b52a1d7cd3be3a518582c87a57` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/unwind_test.rs` | `crates/rt-engine/tests/unwind_test.rs` | `74eced1f7341296610a66c009068b350493a7f99756ab58f7072a4de6de3426c` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| `tests/weak_ptr_test.rs` | `crates/rt-engine/tests/weak_ptr_test.rs` | `997e044e3058c2a126a819276644ff79986874b9634ca73baa215a18f88b7e60` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001) |
| — | `crates/rt-engine/tests/websocket_accept_key_test.rs` | — | new | |
| `tests/websocket_test.rs` | `crates/rt-engine/tests/websocket_test.rs` | `1577dea661fe7d0543874dd177cf60d4ea7029770893251eade2477de117ebe2` | adapted | renamed the crate `upstream` and its paths to `rt_engine` (002 FR-001); code of the features tls, dns, dpdk, hwloc, tcp_debug and gnutls_legacy removed (002 FR-003) |

<!-- origin:inventory:end -->

## Fix log

Each fix to copied code has a row in this table with the file and the commit, the defect with its cause, and whether the
defect also exists in the source (`yes`, `no` or `not checked`). The table starts empty and gains a row with every fix
made to a copied file.

| File | Commit | Defect and cause | In the source |
| --- | --- | --- | --- |
| `crates/rt-engine/src/engine/core/deleter.rs`, `crates/rt-engine/build.rs` | `0270cc8` | Dropping a chain of deleters recursed once per link: a full TCP receive buffer chains enough packets that, built without optimization, the recursion overflowed the 128 KiB stack of an engine thread. Thread stacks had no guard page unless `engine_thread_stack_guards` was set, so the overflow wrote into the heap below and the process later faulted in the SMP queues (`cov3_net_tcp_test` with `opt-level = 0`). The drop is now a loop, and builds with debug assertions put a guard page under every thread stack; test `defect_deleter_chain_recursion`. | yes: the same test of Upstream `a89358192` faults with `CARGO_PROFILE_DEV_OPT_LEVEL=0`; its `opt-level = 1` hides it |
