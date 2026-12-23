# Architecture decisions

Each decision has a number, a date, who took it, the problem, what was decided and the specifications it changes. A
decision is replaced by a later one that names it; it is never deleted.

The decision that makes an experimental module stable (040 FR-014) has this form:

```text
## D-NNN. Stabilization of `rtx:<m>`

- Date and author: <day>, <who>
- Module and version: `rtx:<m>` is `rt:<m>` in <release>, and the old name works until <release>
- Evidence: the release since which its API has not changed; the specification with the contract of every symbol; its
  coverage of lines, functions and branches; the examples that use it
- Affects: <specifications>
```

## D-001. Product and CLI name

- Date and author: 11-12-2026, session, on the open question of section 15.2 of the design document
- Decision: the product is rt and its CLI is `rt`. Modules are `rt:*` and `rtx:*`, crates `rt-*` and `rtc-*`, the
  manifest `rt.toml` and the lock file `rt.lock`. Every visible name comes from a constant of the `rt-names` crate, so a
  rename is a change of that crate and its tests.
- Affects: 001, 040, 058, 061

## D-002. Linux is the only platform

- Date and author: 11-12-2026, owner ("ok, linux solo por ahora")
- Decision: the toolchain, the runtime and the executables it produces run on Linux, x86_64 and aarch64. The targets are
  `linux-x64` and `linux-arm64`; each supports static musl (the default) and dynamic glibc (`--libc gnu`). On macOS,
  the owner's machine, crates without I/O build and test natively; the runtime, the CLI and the system tests run in
  Docker through `scripts/test-linux.sh`, as in TeselaDB. arm64 is tested on an arm64 machine or under `qemu-aarch64`
  in Docker.
- Affects: every specification; mainly 001, 002, 013, 052, 058

## D-003. One repository

- Date and author: 11-12-2026, owner ("el repo en github en yadisnel/runtime-typescript", "pon un folder specs en el
  mismo repo, solo un repo").
- Decision: everything lives in one repository whose `origin` is `github.com/yadisnel/runtime-typescript`: the
  specifications (`specs/`, `.specify/`, `docs/`), the compiler with the runtime and the native library (`crates/`), the TypeScript
  standard library (`std/`), the registry (`registry/`), the system tests (`e2e/`), the benchmarks (`bench/`), the
  editor extension (`editors/`) and the examples (`examples/`). Each of those folders has its `CLAUDE.md`.
- Affects: every specification

## D-004. Minimum Linux versions

- Date and author: 11-12-2026, session
- Decision: kernel 5.15 or later, the first LTS with complete io_uring networking (`IORING_OP_SEND_ZC`, from 6.0, is used
  when present). With glibc, version 2.31 or later. With musl the executable does not depend on the system libc. When
  io_uring is not available (a kernel without it, or a Docker seccomp profile that blocks it), the runtime uses epoll,
  as the TeselaDB engine does. It logs the choice once at startup.
- Affects: 002, 013, 054

## D-005. The runtime is the TeselaDB engine

- Date and author: 11-12-2026, owner ("el runtime se saca de teseladb engine", "copiandolo y adaptandolo para que
  soporte thread per core etc").
- Context: the design document names "seastar-rs". The TeselaDB engine (`crates/teseladb-engine` of the `teseladb`
  repository) is the Rust translation of Seastar 25.05, already integrated in TeselaDB, where it was measured and corrected: about 150,000 lines of
  Rust without third-party crates, Linux only.
- Decision: the crate is copied from commit `a89358192` of `teseladb` (last engine change `14d55667c`) to
  `crates/rt-engine`, with its `NOTICE` and `LICENSE-APACHE`, and registered file by file in `docs/origin.md`. From the
  copy on it is rt code. The adaptation (002) keeps the reactor, the tasks, the futures, the coroutines, `smp`,
  `sharded`, the per-core memory allocator, the timers, `file`, `fstream`, the POSIX network stack, the thread pool, the
  semaphores, the queues, the log and the metrics. It also keeps the HTTP/1.1 server and client and the WebSocket
  server. It removes what rt does not use: the native
  TCP stack, DPDK, virtio, ARP and DHCP, `rpc`, `scollectd`, TLS over gnutls and DNS over c-ares. It adds what rt needs:
  the one-thread-per-core application API (startup, CPU pinning that respects cgroups, one listener per core with
  `SO_REUSEPORT`, socket handover, graceful shutdown), the integration of the collector and the per-request arenas with
  the reactor, per-core TLS with rustls and the own DNS resolver.
- Affects: 002, 011, 032, 033, 035, 054

## D-006. TLS with rustls

- Replaced by: D-049
- Date and author: 11-12-2026, session, following section 5.6 of the design document
- Decision: TLS 1.2 and 1.3 with rustls and the aws-lc-rs crypto provider, one configuration and one resumption cache
  per core. Trust roots are Mozilla's, embedded in the executable (`webpki-roots`), plus the system store when present
  (`/etc/ssl/certs`, `SSL_CERT_FILE`, `SSL_CERT_DIR`), so an executable in a `FROM scratch` image can call HTTPS
  services.
- Affects: 032, 033, 034, 046

## D-007. Own DNS resolver

- Date and author: 11-12-2026, session
- Decision: an asynchronous resolver of its own in `rt-std-net`, without c-ares: UDP with a TCP retry on truncation,
  `A`, `AAAA`, `CNAME`, `SRV`, `TXT` and `MX`, a per-core cache that honours TTLs, and `/etc/resolv.conf` (servers,
  `search`, `ndots`, `timeout`, `attempts`, `rotate`) and `/etc/hosts`.
- Affects: 032

## D-008. Allow-list of third-party crates

- Replaced by: D-046
- Date and author: 11-12-2026, session, following sections 4.1 and 5.6 of the design document
- Decision: `rt-engine` has no third-party crates. The rest of the workspace may use only these families, vendored:
  SWC (`swc_ecma_parser`, `swc_ecma_ast`, `swc_ecma_visit`, `swc_ecma_codegen`, `swc_ecma_minifier`, `swc_common`) to
  parse TypeScript and print island JavaScript; Cranelift (`cranelift-codegen`, `cranelift-frontend`,
  `cranelift-module`, `cranelift-object`); LLVM 21 through its C API with `llvm-sys`, and `lld` as the linker; rustls,
  `aws-lc-rs` and `webpki-roots`; `blake3` and `argon2`; `regress` (ECMAScript regular expressions); ICU4X (formatting,
  plural rules, collation); `libsqlite3-sys` with bundled SQLite; `image`, `ravif`, `rav1e` and `libwebp-sys` for
  images; `subsetter` for fonts; `brotli`, and `flate2` with `miniz_oxide`, for compression; `gimli` and `object` to read
  and write DWARF and ELF; `syn`, `quote` and `proc-macro2` only for the `rt-export` attribute crate (060); `resvg`, `usvg`, `tiny-skia` and
  `rustybuzz` for social images (D-043); `zstd` with `libzstd` for compression (D-044). Every crate and its transitive dependencies have a row in `docs/origin.md` with their
  version, their license and the reason for them. Accepted licenses: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause,
  ISC, Zlib, Unicode-3.0, CDLA-Permissive-2.0 (only `webpki-roots`) and SQLite's public domain dedication. The exact
  versions are pinned by the 001 task that creates `vendor/`, checked with Context7 and with the crate registry.
- Affects: 001 and every specification that uses one of these families

## D-009. Static executables and linking

- Partly replaced by: D-048 for the linker and D-052 for LLVM; the musl and static-PIE rules stay in force
- Date and author: 11-12-2026, session
- Decision: `rt build` produces by default a static, position-independent ELF executable with musl, linked with the
  `ld.lld` the toolchain ships. The toolchain carries the musl sysroot and the prebuilt runtime and standard library for
  `linux-x64` and `linux-arm64`, so building for the other architecture needs no extra install. With `--libc gnu` the
  executable links glibc dynamically against the system sysroot. Memory comes from the engine's per-core allocator in
  both cases.
- Affects: 013, 052, 058

## D-010. The checker covers the whole subset, milestone by milestone

- Date and author: 11-12-2026, session, on the first open question of section 15.2
- Decision: the own checker grows by milestone (M0: functions, structs, arrays, strings; M1: classes, generics,
  closures, async, exceptions, unions; M2 on: whatever the library and the UI need), and when 007 closes it covers the
  whole subset of 003. Every program of the checker corpus also goes through the official TypeScript compiler, at a
  pinned version, to prove it is valid TypeScript.
- Affects: 003, 007, 020

## D-011. Exceptions in the standard library, `Result` as an alternative

- Date and author: 11-12-2026, session, on the second open question of section 15.2
- Decision: `rt:*` functions throw subclasses of `Error` with a stable `code` field. Functions that often fail on a
  normal path (parse, validate, convert, look up) also have a `try…` variant that returns `Result<T, E>` from
  `rt:result`, with no unwinding cost.
- Affects: 005, 022 to 039, 046 to 051

## D-012. Which assets go inside the executable

- Date and author: 11-12-2026, session, on the third open question of section 15.2
- Decision: an asset goes inside the executable when its uncompressed size is at most `build.assets.inline_max`
  (100 KiB by default). The rest go to `dist/<app>.assets/`. `build.assets.embed = "all"` embeds everything, for a
  one-file deployment. `"none"` embeds no asset. Prerendered pages and critical CSS are always embedded.
- Affects: 043, 045

## D-013. Versioning the server-function hash

- Date and author: 11-12-2026, session, on the fourth open question of section 15.2
- Decision: the URL name is BLAKE3 of the file path, the exported name and the normalized signature of the input and
  output types, truncated to 64 bits and written in unpadded base32. A function that does not change keeps its hash
  across builds, so during a rolling deployment old clients keep working against new executables. When the executable
  does not know a hash it answers 409 with `x-rt-reload: 1` and the client reloads the page. Each executable lists its
  hashes at `/_rt/fn` so a deployment can check compatibility.
- Affects: 044

## D-014. Own registry

- Date and author: 11-12-2026, session, on the fifth open question of section 15.2
- Decision: rt has its own registry, in `registry/`, written in rt, with mandatory scopes (`@scope/name`), published
  source code, reference builds on `linux-x64` and `linux-arm64` and a shared IR cache. The default address is
  `https://registry.rt.atbion.com`, a constant of `rt-names`, and a project changes it with `[registries]` in `rt.toml`.
- Affects: 059, 061

## D-015. License

- Date and author: 11-12-2026, owner ("la licencia aquí es MIT")
- Decision: the repository is licensed MIT: the compiler, the standard library, the CLI, the runtime crates written for
  rt, the registry, the tests and the documentation. The files of `crates/rt-engine` derive from Seastar (Apache-2.0)
  and from BSD-2-Clause sources through the TeselaDB engine; Apache-2.0 requires those files to keep their license and
  notices, so `crates/rt-engine` keeps its `LICENSE-APACHE` and `NOTICE`, its `Cargo.toml` declares
  `MIT AND Apache-2.0 AND BSD-2-Clause`, and rt's changes to those files are MIT. Every executable that `rt build`
  produces includes the engine's `NOTICE` text in its `.rt_manifest` section and `<app> --rt-licenses` prints it, which
  satisfies the attribution terms. MIT and Apache-2.0 both allow linking the runtime into closed-source applications.
- Affects: 001, 002, 013, 058

## D-016. Numbers: aliases for TypeScript, native types for rt

- Date and author: 11-12-2026, session, on section 3.2 of the design document
- Decision: in `rt-env.d.ts`, the declaration file the official TypeScript compiler reads, `i32`, `i64`, `u8`, `u32`,
  `u64` and `f32` are aliases of `number`; `decimal` is a class and `bigint` stays `bigint`. For rt they are distinct
  native types. That makes the design document's `let total: i64 = 0` valid TypeScript. `i64` and `u64` values beyond
  ±2^53 are exact in rt and lose precision in a JavaScript engine; the difference has its row in
  `docs/js-divergences.md` (JD-001). The differential tests do not use such values.
- Affects: 003, 004, 020, 022

## D-017. Global types

- Date and author: 11-12-2026, session
- Decision: the numeric types of `rt:num`, `Ctx`, and the types of the web standards (`Request`, `Response`, `Headers`,
  `URL` and the rest) are global, declared in `rt-env.d.ts`, which `rt new` creates. Values (functions and classes of
  `rt:*`) are always imported.
- Affects: 003, 021, 033, 040

## D-018. Strings in WTF-8

- Date and author: 11-12-2026, session, on section 3.3 of the design document
- Decision: strings are stored as WTF-8 (UTF-8 that admits lone surrogates), with the byte length and the UTF-16 length
  stored. A lone surrogate made with `String.fromCharCode` is kept as in JavaScript. When a string leaves the process
  (network, disk) it is written as UTF-8 and a lone surrogate becomes U+FFFD.
- Affects: 004, 010, 019

## D-019. A per-core, non-moving collector

- Date and author: 11-12-2026, session, on section 5.2 and the "GC complexity" risk of section 15.1
- Decision: mark and sweep without moving objects, with size classes, conservative roots on the stack and precise
  roots in the heap. The second phase adds generations with sticky mark bits and dirty cards set by a write barrier.
  Both collectors are specified in 011: the first closes in M1 and the generational one in M4, each with its benchmarks.
- Affects: 010, 011, 012, 052

## D-020. `comptime` in a child process with capabilities

- Date and author: 11-12-2026, session, on section 3.5 of the design document
- Decision: `comptime` code is compiled with Cranelift for the host and run in a child process under seccomp and
  Landlock, which allow reading only the paths the package declares and no network. The result comes back serialized
  and is stored as a constant.
- Affects: 015, 043, 059

## D-021. Spreading connections with `SO_REUSEPORT`

- Date and author: 11-12-2026, session
- Decision: every core opens its listening socket with `SO_REUSEPORT`. With `server.steer = "cpu"` (the default) a
  classic BPF program (`SO_ATTACH_REUSEPORT_CBPF`) hands each connection to the socket of the core that received the
  packet; with `"hash"` the kernel spreads them.
- Affects: 002, 033

## D-022. Socket handover

- Date and author: 11-12-2026, session, on sections 6.6 and 7.5
- Decision: the old process passes its listening descriptors to the new one over a Unix socket with `SCM_RIGHTS`. The
  new process also accepts systemd socket activation (`LISTEN_FDS`, `LISTEN_PID`). `rt dev` uses it on every reload and
  `<app> --handover` uses it for zero-downtime updates on one machine.
- Affects: 002, 041, 054

## D-023. Reference engine of the differential tests

- Date and author: 11-12-2026, session, on section 13.2
- Decision: Node.js 24 LTS, which runs the JavaScript that the official TypeScript compiler emits from each program
  (type stripping alone rejects `enum`, parameter properties and decorators), with its version and SHA-256 pinned in
  `scripts/fetch-pinned.sh`. It is a development tool of rt and never part of the product. The `rt:*` modules written in
  TypeScript run in it as they are; the ones written in Rust have a TypeScript stand-in in `tests/differential/shims/`.
- Affects: 020

## D-024. TypeScript lines without debug information

- Date and author: 11-12-2026, session
- Decision: besides DWARF 5, every executable carries a compact table of its own that maps each address to its TypeScript
  function and its file and line (section `.rt_lines`), so an executable without DWARF (`--strip`) still prints stack traces
  with `.ts` lines.
- Affects: 017

## D-025. Own HTTP/1.1 and HTTP/2

- Date and author: 11-12-2026, session
- Decision: the HTTP/1.1 server and client start from the engine's HTTP code. HTTP/2 (frames, HPACK, flow control,
  RFC 9218 priorities) is written in Rust without I/O inside `rt-std-http`, because the existing implementations depend
  on another asynchronous runtime. HTTP/2 is negotiated through ALPN over TLS and as `h2c` with prior knowledge.
- Affects: 033, 034

## D-026. Own database drivers

- Date and author: 11-12-2026, session
- Decision: the PostgreSQL and MySQL protocols are written in Rust without I/O over the engine's sockets, with one pool
  per core. SQLite is linked from its bundled C code, one connection per core in WAL mode, and its calls run on the
  thread pool.
- Affects: 036

## D-027. Own Redis, NATS, SMTP and S3 clients

- Date and author: 11-12-2026, session, on sections 9.4, 10.3 and 12.1
- Decision: own clients in Rust without I/O: Redis with RESP3; NATS with its text protocol and JetStream; SMTP with
  STARTTLS and PLAIN and XOAUTH2 authentication; S3 with SigV4 signing. `rt:nats` joins the standard library because
  section 9.4 asks for it to broadcast events between machines.
- Affects: 037, 050, 051

## D-028. Client JavaScript

- Date and author: 11-12-2026, session, on sections 4.1 and 8.4
- Decision: island JavaScript comes from rt's typed AST, transformed by the compiler, printed with `swc_ecma_codegen`
  and minified with `swc_ecma_minifier`, as ES2022, without a bundler. The client runtime (signals, `claim`, `effect`,
  island loading, Suspense, server functions) is written in strict TypeScript in `std/ui/client/` and weighs under
  6 KiB with brotli.
- Affects: 042, 043, 044

## D-029. Own CSS and fonts

- Date and author: 11-12-2026, session
- Decision: the CSS parser and minifier (CSS Syntax Level 3) are written in Rust, because the existing
  libraries are MPL-2.0, which D-008 does not accept. Fonts are subset with `subsetter` and packed as WOFF2 with the null
  transform and brotli.
- Affects: 045

## D-030. Toolchain distribution

- Date and author: 11-12-2026, session
- Decision: one `.tar.zst` archive per host (`linux-x64`, `linux-arm64`) with `rt`, `ld.lld`, the musl sysroots and the
  prebuilt runtime for both targets. `install.sh` installs it after checking the SHA-256 and the Ed25519 signature of the
  manifest. `rt upgrade` switches an installation to another version. Versions are published as releases of `yadisnel/runtime-typescript`, each one
  with the owner's authorization.
- Affects: 058

## D-031. Continuous integration

- Date and author: 11-12-2026, session
- Decision: GitHub Actions in `yadisnel/runtime-typescript`, with `ubuntu-24.04` (x86_64) and `ubuntu-24.04-arm`
  (arm64) runners. Workflows run on pull requests and `v*` tags; each trigger needs the owner's yes under the common
  rules. The same gates run locally with `cargo xtask ci`.
- Affects: 001, 058

## D-032. Formatting without configuration

- Date and author: 11-12-2026, session, on section 6.1
- Decision: `rt fmt` has one style: 2-space indentation, double quotes, semicolons, 100 columns, trailing commas in
  multi-line lists, imports sorted in four groups (`rt:*`, `crate:*`, packages, relative).
- Affects: 063

## D-033. Editor extension without npm

- Date and author: 11-12-2026, session
- Decision: `rt lsp` speaks LSP 3.17 over standard input and output. The VS Code extension is dependency-free
  JavaScript that uses only the editor API, packed as a `.vsix` by `cargo xtask vsix`. Neovim, Helix and Zed are
  configured to start the server directly.
- Affects: 064

## D-034. ICU locales embedded per project

- Partly replaced by: D-050 for the data source; the per-project locale rule stays in force
- Date and author: 11-12-2026, session
- Decision: the ICU4X data that enters an executable covers only the locales listed in `[i18n] locales` of `rt.toml`
  (`en` by default), so the executable stays under the 20 MB of chapter 14.
- Affects: 019, 049

## D-035. Default request limits

- Date and author: 11-12-2026, session, on sections 7.6 and 13.3
- Decision: 1 MiB body, 64 KiB of headers in total and at most 100 headers, 30 s per request, 5 s to receive the
  headers, 75 s of idle connection, 100 HTTP/2 streams per connection. Each limit changes in `rt.toml`, per route and per
  server function.
- Affects: 033, 044, 056

## D-036. Number of cores

- Date and author: 11-12-2026, session, on section 5.1
- Decision: by default, the number of CPUs in the process affinity mask, capped by the cgroup v2 quota (`cpu.max`,
  rounded up). `RT_CORES` or `server.cores` set it. Every thread is pinned to its CPU with `sched_setaffinity`;
  `server.pin = false` turns pinning off.
- Affects: 002, 054

## D-037. Health endpoints

- Date and author: 11-12-2026, session, on sections 7.3 and 13.1
- Decision: `/_rt/health` answers 200 when the process is ready for traffic and 503 from the start of shutdown;
  `/_rt/live` answers 200 while the process is alive; `/_rt/metrics` serves the Prometheus text format. Each path can be
  moved or disabled in `rt.toml` and answers only to the addresses of `observability.allow` (all of them by default).
- Affects: 053, 054

## D-038. English in the repository

- Date and author: 11-12-2026, owner ("toda la doc en inglés en el repo"; "las specs escríbelas en inglés, es una
  excepción en este repo, ya que estará público, todo se escribe en inglés").
- Decision: the repository will be public, so it is the exception to the atbion rule of Spanish documentation: every
  text in it is in English. That covers the specifications, the plans, the tasks, the decisions, the documentation, the
  `CLAUDE.md` files, the code, its comments and the commit messages. The conversation with the owner stays in Spanish. The prose
  rules of the atbion common block apply in their English form (`scripts/check-prose.sh` runs the English signs).
- Affects: every specification

## D-039. Review against modern frameworks

- Date and author: 11-12-2026, owner ("revisa las especificaciones contra funcionalidades modernas de nextjs etc que
  estén en falta con respecto a los desarrollos modernos para crear software listo para producción")
- Context: the review compared the 66 specifications written first with Next.js 16 (App Router with Cache Components, checked in
  its documentation through Context7), React Router 7, SvelteKit 2, Astro 5 and Nuxt 4, and with what a production web
  service needs. The findings and where each one is fixed are in `docs/audits/2026-12-11-modern-frameworks.md`.
- Decision: rt adopts the features that fit the strict mode and one core per thread. Four areas are specifications of
  their own (066 data cache, 067 client router, 068 metadata, 069 content); the rest are requirements and tasks of the
  specifications they extend (032, 033, 036, 040, 044, 047, 053, 055, 059, 063), as the owner asked on 11-12-2026 ("si no
  es necesaria una especificacion ponla como tareas de las existentes").
- Affects: 032, 033, 036, 040, 044, 045, 047, 053, 055, 059, 063, 066, 067, 068, 069

## D-040. Data cache as functions, not directives

- Date and author: 11-12-2026, session
- Decision: Next.js marks cached code with the string directive `"use cache"`. rt uses typed wrappers instead
  (`cached(fn, options)` and `cachedComponent(Component, options)`), because a wrapper is checked by the type system and
  its options are typed. Entries live in the core's heap; invalidation by tag reaches every core through `rt:core`
  channels. With a Redis or NATS backend it also reaches every process.
- Affects: 066

## D-041. HTTP/3 at the edge

- Date and author: 11-12-2026, session
- Decision: rt serves HTTP/1.1 and HTTP/2. HTTP/3 is terminated by the CDN or the load balancer in front of the
  executable, where QUIC connection migration and UDP tuning belong; responses carry no `Alt-Svc` header. The decision is
  reviewed when a measured deployment shows HTTP/3 between the edge and the executable would lower latency.
- Affects: 032, 033

## D-042. Automatic TLS certificates

- Date and author: 11-12-2026, session
- Decision: because rt terminates TLS itself (section 5.6), it obtains and renews certificates with ACME (RFC 8555)
  when `[tls] mode = "auto"`: the `tls-alpn-01` and `http-01` validation methods, the account and the certificates stored encrypted in a
  directory or in `rt:storage`, renewal on core 0 thirty days before expiry, reload on every core (032 FR on reload).
- Affects: 032

## D-043. Social images from JSX

- Partly replaced by: D-051 for its crates; the renderer stays in force
- Date and author: 11-12-2026, session
- Decision: `opengraph-image.tsx` routes render JSX to PNG at build time (or per request when the image depends on the
  request) with an own layout of a flexbox subset, text shaping with `rustybuzz`, and rasterization with `resvg`,
  `usvg` and `tiny-skia`. These crates join the allow-list of D-008 (MIT or Apache-2.0).
- Affects: 068

## D-044. zstd compression

- Replaced by: D-051 (zstd is `teseladb-compress`)
- Date and author: 11-12-2026, session
- Decision: `compress` (033) has a zstd encoding, so the `zstd` crate (MIT) with the bundled `libzstd` (BSD-3-Clause) joins the
  allow-list of D-008.
- Affects: 033

## D-045. SQL checked against the schema

- Date and author: 11-12-2026, session
- Decision: `rt sql prepare` runs every `sql` template of the project against a development database (the project's
  Docker database or `DATABASE_URL`), records the parameter and column types of each statement in `.rt/sql/*.json`,
  which the repository commits, and the build checks every query against those records offline: a wrong column, a
  wrong parameter type or a row type that does not match the result is a compile error.
- Affects: 036

## D-046. No third-party dependencies

- Date and author: 11-12-2026, owner ("todo debe ser sin dependecias, lo que se necesite de los crates se copian a este
  repo con crates de este, tanto de los comunes como los de teseladb")
- Decision: rt has no third-party dependency. `Cargo.lock` lists only workspace packages, there is no `vendor/`, and the
  repository builds without network. What rt needs comes, in this order of preference:
  1. from TeselaDB at commit `a89358192`: the engine (D-005) and the generic crates `teseladb-types`, `-hash`,
     `-crypto`, `-tls`, `-x509`, `-json`, `-http`, `-compress`, `-deflate`, `-lz4`, `-tz` with `teseladb-tzgen`, and
     `-collation`, copied as `rt-*` crates;
  2. from the company's common crates (`viuzi-crates` at commit `80a8d6f`), for what TeselaDB does not have:
     `viuzi-encoding`, `viuzi-random`, `viuzi-cron`, `viuzi-otp`, and the protocol logic of `viuzi-jwt`, `viuzi-oidc`,
     `viuzi-password`, `viuzi-images`, `viuzi-safeurl` and `viuzi-mail` without their third-party dependencies;
  3. for what neither has, the code of a reference implementation with an MIT, Apache-2.0, BSD, ISC, Zlib, CC0 or
     public-domain license is brought into the workspace as rt crates from a pinned commit, as TeselaDB does (its
     D-193 and D-231): the original's tests are brought first, every file has its row in the inventory of
     `docs/origin.md`, the crate keeps the original's `NOTICE` and `LICENSE-*`, and each third-party dependency of the
     imported code is replaced by a workspace crate or brought the same way.
  From the copy on, every copied or imported file is rt code, changed here with its tests; a fix is recorded in the fix
  log of `docs/origin.md`. `cargo xtask check-deps` fails on any package of `Cargo.lock` that is not a workspace member
  and on any imported file without its inventory row.
- Replaces: D-008. Changes D-006, D-009, D-034, D-043 and D-044 (see D-048 to D-052)
- Affects: every specification; mainly 001, 005, 006, 012, 013, 017, 019, 021, 025, 032, 033, 036, 045, 046, 049,
  052, 058, 060, 068

## D-047. Release builds without LLVM

- Replaced by: D-052
- Date and author: 11-12-2026, session, as a consequence of D-046
- Context: the design document (section 4.1) uses LLVM for release builds. LLVM is a C++ code base of millions of lines
  that cannot become a workspace crate.
- Decision: release builds use Cranelift (imported, D-046) with its optimizing settings, preceded by rt's own
  optimization passes on rt's IR: aggressive inlining across modules and the standard library, scalar replacement of
  aggregates, global value numbering, loop-invariant code motion, bounds-check elimination, loop unrolling for small
  constant trip counts, devirtualization, and the removal of dead code, on the whole program. Instrumented profiles guide inlining and block layout. Specification 052 becomes "Optimized release builds".
- Replaces: the LLVM parts of D-008, D-009 and section 4.1 of the design document
- Affects: 012, 052, 057, 058

## D-048. Own ELF linker

- Date and author: 11-12-2026, session, as a consequence of D-046
- Decision: `ld.lld` is replaced by `rt-link`, imported from the `wild` linker (MIT OR Apache-2.0), reduced to static and
  PIE ELF executables for x86_64 and aarch64 with the relocations Cranelift, Rust and the musl objects emit, plus
  incremental relinking. The C runtime objects, `libc.a` and `libunwind.a` of musl come from the self-contained
  directory of the pinned Rust toolchain's musl targets, so no C library is copied.
- Replaces: the linker part of D-009
- Partly replaced by: D-064 for what is imported and for incremental linking
- Affects: 005, 013, 058

## D-049. TLS, cryptography and certificates from TeselaDB

- Date and author: 11-12-2026, session, as a consequence of D-046
- Decision: TLS 1.2 and 1.3 use `rt-tls` (from `teseladb-tls`), the primitives `rt-crypto` (from `teseladb-crypto`) and
  certificates `rt-x509` (from `teseladb-x509`), with BLAKE3 imported and Argon2id written from RFC 9106 with its test
  vectors. Trust roots come from Mozilla's root store as published by the CCADB, turned into the `rt-roots` crate by
  `cargo xtask roots` from a CSV pinned by SHA-256. Before the first release to third parties the TLS and cryptography
  crates pass the external audit TeselaDB's constitution requires for the same code.
- Replaces: D-006 (rustls, aws-lc-rs and `webpki-roots`)
- Affects: 021, 032, 033, 034, 046, 047

## D-050. Unicode and CLDR data generated in the repository

- Date and author: 11-12-2026, session, as a consequence of D-046
- Decision: `Intl`, `rt:i18n`, the Unicode functions of `rt:text` and `localeCompare` use rt's own code over data
  generated by `rt-cldrgen` from the Unicode Character Database and CLDR (Unicode-3.0 data license), pinned by SHA-256;
  collation is `rt-collation` from `teseladb-collation`. Only the locales of `[i18n] locales` are embedded (D-034 stays
  for that rule).
- 019 T002 changed the source on 22-12-2026. CLDR is read from the source data of ICU 78.2 (CLDR 48, Unicode 17). Until then the
  decision named the CLDR JSON releases. The JSON has no collation rules, and it repeats in each locale what the locale
  inherits. The files of ICU keep the rules and the inheritance, and the reference engine (Node 24) uses them, so every
  result of `Intl` can be compared with it. The conformance files of the collation come from the CLDR release. The tests
  of the tailoring rules come from ICU.
- Ideographs without a rule of their own sort by radical and strokes, as in ICU 78.
- Replaces: the ICU4X parts of D-008 and D-034
- Affects: 019, 025, 049

## D-051. SQLite and the other imported code

- Date and author: 11-12-2026, session, as a consequence of D-046
- Decision: SQLite's amalgamation (public domain) is copied into `crates/rt-sqlite` and compiled when the toolchain is
  built, with the C compiler of the pinned build image; users of rt never need a C compiler. The rest of the imported
  code, all of it Rust, is: SWC (parser, codegen, minifier), Cranelift with `regalloc2`, `gimli` and `object`, `wild`,
  `regress`, `brotli`, `blake3`, `image-webp`, `zune-jpeg`, `rav1e` and `ravif` (without assembly), `subsetter`,
  `ttf-parser`, `rustybuzz`, `resvg`, `usvg`, `tiny-skia`, and `syn`, `quote` and `proc-macro2` for `rt-export`.
  zstd is `teseladb-compress`; DEFLATE, gzip and PNG's zlib streams are `teseladb-deflate`.
- Replaces: the crate lists of D-008, D-043 and D-044
- Affects: 006, 012, 017, 019, 025, 033, 036, 045, 060, 068

## D-052. LLVM stays, without being a crate

- Date and author: 11-12-2026, owner ("LLVM se queda sin ser un crate")
- Decision: release builds use LLVM, as section 4.1 of the design document says. LLVM is the one external component of
  rt: it is not turned into a crate. LLVM (21 when this was decided; `rustc` 1.98.0 reports LLVM 22.1.8, and 052 FR-008
  follows the major of the pinned `rustc`) is built from its release sources, pinned by SHA-256, inside the toolchain
  image with the X86 and AArch64 targets only; `rt` links it statically. rt calls it through `rtc-llvm-sys`,
  its own declarations of the LLVM-C functions it uses, with no `llvm-sys` crate. The runtime and the native standard
  library ship as LLVM bitcode for link-time optimization. Linking stays with `rt-link` (D-048).
- Replaces: D-047
- Affects: 001, 005, 012, 052, 057, 058

## D-053. Workspaces and boundaries checked by the compiler

- Date and author: 11-12-2026, owner ("si, hazlo", on the proposal of a specification for workspaces and module
  boundaries to scale applications following SOLID and clean architecture)
- Decision: rt supports workspaces of several packages with one lock file and one cache, `exports` maps and
  `@internal` exports, layer rules inside a package and rules between packages declared in `rt.toml`, and refuses cycles
  between workspace packages. The compiler checks all of them on its module graph; they add nothing to the executable.
  Dependency injection stays explicit in a composition root, since the strict mode has no reflection.
- Affects: 006, 040, 059, 061, 062, 064

## D-054. Security hardening

- Date and author: 11-12-2026, owner ("si, añádelo todo", on the security review of the same day)
- Context: the review found ten gaps: no arena check in release builds, no required fuzzing, no plan for the external
  audit of the own TLS, cryptography and HTTP/2, no defences against the known HTTP/2 abuse patterns, no SSRF policy,
  no package signing or provenance, no SBOM, ReDoS bounded only by the request time, native code invisible to audits.
  The repository also lacked a threat model and a disclosure policy.
- Decision: release builds keep the arena check in the write barrier (011); every parser of untrusted input has a fuzz
  target (constitution VII, 001); HTTP/2 enforces abuse limits and compressed or multipart bodies have their own limits
  (033); outbound requests refuse private and metadata destinations unless allowed (034); registry packages carry
  signed in-toto provenance and publishing needs two-factor authentication (061); executables and toolchain releases
  carry CycloneDX SBOMs (013, 058); backtracking regular expressions have a step limit and a lint rule; native code is
  listed and can be denied; the external audit gates the first release; storage responses get safe headers; the
  repository gets a threat model and `SECURITY.md` (056).
- Affects: 001, 008, 011, 013, 021, 033, 034, 056, 058, 061, 063

## D-055. Ready for coding agents

- Date and author: 11-12-2026, owner ("si", on the proposal to prepare rt for application development with AI agents)
- Decision: rt ships an MCP server (`rt mcp`, 064), documentation for models (`llms.txt`, `llms-full.txt` and a Context7
  submission, 062), agent instructions and skills in every new project (`AGENTS.md`, `CLAUDE.md`, `.mcp.json`, 040 and
  070), diagnostics for habits of other frameworks with an equivalence table (016), a migration command from Next.js,
  Express and Remix, and an evaluation corpus that measures agents on real tasks before each release (070).
- Affects: 016, 040, 062, 064, 070

## D-056. Lints of the engine copy

- Date and author: 11-12-2026, session, on 002 T002
- Context: under the workspace lints of rt (`clippy::pedantic`, `unused_qualifications`) the engine copied from
  TeselaDB at `a89358192` gives 12,742 findings, mostly pedantic style (`used_underscore_binding`, casts, backticks in
  documentation). Under its own configuration (`clippy::all` with `undocumented_unsafe_blocks`, `dbg_macro`, `todo`
  and `unimplemented` denied, the thresholds of its `clippy.toml`) it has none, checked for `x86_64-unknown-linux-gnu`
  with `-D warnings`. Rewriting 12,742 places of the copied runtime would change hot code with no defect behind it and
  break the file-by-file correspondence that lets fixes travel between rt and TeselaDB.
- Decision: `crates/rt-engine` keeps the lint configuration and the `rustfmt.toml` of its source, enforced with
  warnings as errors on every host; the crates written for rt keep `clippy::pedantic`. The workspace sets
  `unsafe_code = "deny"`, every crate outside `rt-engine`, `rt-gc` and `rt-abi` forbids it at its root (constitution,
  engineering standards), and `cargo xtask check-deps` checks that. Copied files that do not compile on a non-Linux
  host because their crate documentation sat below a `cfg` are adapted and recorded in `docs/origin.md`.
- Affects: 001, 002

## D-057. Where the preemption symbol is defined

- Context: compiled code checks `rt_need_preempt()` at loop back-edges (002 FR-019, 010). The contract of 002 had
  `rt-runtime` export it with `#[no_mangle]`, and the contract of `rt-abi` (010) declared it too. In edition 2024 the
  attribute is written `#[unsafe(no_mangle)]`, which `#![forbid(unsafe_code)]` of `rt-runtime` refuses, and a symbol
  can be defined only once in an executable.
- Decision: `rt-engine`, which may hold `unsafe` (D-056) and is linked into every rt program, defines the C symbol
  `rt_need_preempt` next to the flag it reads. `rt-runtime` re-exports the safe function `need_preempt()` for Rust
  callers. The ABI of `rt-abi` names the symbol as the engine's; `rt-abi` has no definition of it.
- Affects: 002, 010

## D-058. The number code of teseladb-js keeps its source's lints

- Context: 004 needs `Number::toString`, `toString(radix)`, `toFixed`, StringToNumber, `parseFloat`, `parseInt`,
  `ToInt32`, `ToUint32` and arbitrary-precision integers. `teseladb-js` at `a89358192` has them in `number.rs` and
  `bigint.rs` (D-046: generic code comes from TeselaDB first). Under rt's `clippy::pedantic` the two files give about
  a hundred findings, and `rt-abi`, where 004 places the conversions, is a crate written for rt.
- Decision: the two files are copied into their own crate, `rt-jsnum`, which keeps the lint and format configuration
  of its source, as the engine does (D-056); the only changes are documentation for the methods its source kept
  private and an `Ord` implementation in place of the inherent `cmp`. `rt-abi` uses `rt-jsnum` and adds, under
  `clippy::pedantic`, what the copy lacks (`toExponential`, `toPrecision`).
- Affects: 004, 010

## D-059. SWC is imported part by part, with the specification that calls each part

- Date and author: 11-12-2026, session, on 006 T001
- Context: 006 T001 listed every SWC crate rt will use: the parser, the AST, `swc_common`, the code generator, the
  visitors and the minifier. 006 research R4 keeps in `rtc-swc` only the code rt calls, and the coverage of 95 % per
  crate applies to it. The minifier and the visitors it needs (`swc_ecma_minifier`, `swc_ecma_transforms_base`,
  `swc_ecma_transforms_optimization`, `swc_ecma_utils`, `swc_ecma_visit`: some 230,000 lines, most of them generated
  visitors) are called only by 043, which minifies the code of islands; imported with 006, nothing would call them
  and the trim of R4 would take them out again.
- Decision: 006 imports the parser, the AST, the parts of `swc_common` they use and the code generator, each checked
  against the original's output on SWC's fixtures. The minifier and the visitors are imported into `rtc-swc` by 043
  T005, the task that calls them. The method is the same: their tests first, every third-party crate replaced, the
  output compared with the original's on SWC's minifier fixtures.
- Affects: 006, 043

## D-060. BLAKE3 starts as the reference implementation

- Date and author: 12-12-2026, session, on 006 T015
- Context: 006 hashes modules with BLAKE3 (FR-014), before 046 imports the `blake3` crate (046 T001). That crate
  needs `arrayvec`, `constant_time_eq`, `cfg-if` and `cpufeatures` replaced, and its SIMD paths are `unsafe`, which
  the constitution allows only where a decision does. The same commit of the BLAKE3 team's repository holds their
  reference implementation, `reference_impl/reference_impl.rs`: 374 lines without dependencies or `unsafe`, with the
  regular hash, the keyed hash, key derivation and output of any length.
- Decision: `rt-blake3` imports the reference implementation and the official `test_vectors/test_vectors.json` of
  `BLAKE3-team/BLAKE3` at 1.8.9 (`3d2992d4`). 046 T001 adds the portable and SIMD Rust paths of the `blake3` crate of
  the same commit, checked against the reference implementation and the vectors, with a decision for their `unsafe`
  (D-070). The reference implementation stays in the tests of the crate.
- Affects: 006, 013, 044, 046

## D-061. `rt-gc` stands below `rt-abi`

- Date and author: 22-12-2026, session, on 010 T002 and 011 T003
- Context: 010 placed the object header and `RT_CORE` in `rt-abi`, whose allocation functions call `rt-gc` (010 T014).
  The collector reads and writes headers, and `RT_CORE` holds the heap and the current arena it manages, so `rt-gc`
  needed `rt-abi` and `rt-abi` needed `rt-gc`.
- Decision: `rt-gc` depends on no other crate and defines both, with the built-in type ids and the preamble of element
  buffers (`header.rs`, `core_ctx.rs`, `object.rs`). `rt-abi` depends on `rt-gc` and re-exports them. There is one
  thread-local, `RT_CORE`, which generated code reads at the offsets of `core_ctx::offset`.
- Affects: 010, 011

## D-062. What the collector knows about arenas

- Date and author: 22-12-2026, session, on 011 T002, T008 and T020
- Context: three statements of 008 and 011 did not hold together. Arena objects were "never traced", but a request can
  hold the only pointer to a heap object, for example a value it took from a cache that then dropped it: a collection would
  have freed an object in use. The arena was released by the `on_task_end` hook, which has no argument and also runs for a
  task that is dropped while another one is current, so it cannot tell which arena ended. The abort of an arena pointer
  stored in the heap named "both allocation sites", which neither the header nor the parameters of `rt_write_barrier`
  carry.
- Decision: the arenas in use are roots, read conservatively like the stacks. The arena belongs to the future of its task
  (`Arena::run`), which makes it current while the task runs and releases it when the task ends or is dropped;
  `on_task_end` runs the finalizers instead. `rt_arena_violation` takes the types of the heap object and of the
  arena object for the message of the abort.
- Affects: 002, 008, 009, 010, 011

## D-063. Cranelift is two crates, and its code generators run in the build

- Date and author: 22-12-2026, session, on 012 T001
- Context: Cranelift at Wasmtime v52.0.0 (`78604e5c`) is ten crates that rt needs at run time and four that generate Rust
  in `build.rs`: ISLE (the language of the instruction selection rules), its source writer and the two descriptions of
  instructions and settings (`cranelift-codegen-meta`, `cranelift-assembler-x64-meta`). The generated code is tens of
  thousands of lines per build and depends only on the `.isle` files and those descriptions. The crates use `smallvec`,
  `bumpalo`, `hashbrown`, `log`, `anyhow`, `libm`, `wasmtime-core`, `gimli` and `object`. `gimli` and `object` were
  planned for 013, whose linker calls their readers; Cranelift calls their writers.
- Decision: `rtc-cranelift` holds the code that runs in the compiler, one module per original crate with
  `cranelift-codegen` at the root, and `rtc-cranelift-gen` holds the generators and is its build dependency, so the
  generated code is never stored. Only the x86_64 and aarch64 back ends are imported. `rt-object` and `rt-dwarf` start
  with 012, with the ELF writer of `object` and the call frame writer of `gimli`; 013 adds the readers (as D-059 does
  for SWC). The other dependencies are replaced by the standard library or by small safe types in `rtc-cranelift`. The
  few `unsafe` blocks of the originals are written in safe Rust, so the four crates forbid `unsafe`. Each crate keeps
  the lint configuration of its source (D-056).
- Affects: 012, 013, 017, 052

## D-064. Compiled code is tested by loading its objects in memory

- Date and author: 22-12-2026, session, on 012 T002
- Context: the tests of a back end have to run what it generates, before the linker of 013 exists and also on a Mac,
  whose system does not run ELF files. Reading a relocatable object, copying its sections to executable memory and
  calling them needs `unsafe`, which the constitution allows in `rt-engine`, `rt-gc`, `rt-abi` and where a decision says.
- Decision: `crates/rtc-codegen-harness` does it, for the tests of 012 and 052 only: no crate depends on it outside
  `[dev-dependencies]`, and `check-deps` lets it hold `unsafe`. It applies the relocations of the same ELF objects that
  the linker takes, gives the runtime functions of `rt-abi` as symbols, registers the unwind tables and resolves the
  thread-local symbols of one thread. It runs the code of the architecture of the machine: x86_64 and aarch64 on Linux,
  aarch64 on a Mac.
- Affects: 012, 052

## D-065. What `rt-link` takes from `wild`

- Date and author: 22-12-2026, session, on 013 T001
- Context: D-048 says that `rt-link` is `wild` reduced, with incremental relinking. The library of `wild` 0.11.0
  (`e856d81f`) is about 30 000 lines that write a memory-mapped output from many threads: it depends on `rayon`,
  `crossbeam`, `bumpalo-herd`, `zerocopy`, `memmap2` and `winnow`, and takes mutable views of the output as structures.
  The crates of rt forbid third-party code (D-046) and `rt-link` forbids `unsafe`. `wild` does not link incrementally.
- Decision: `rt-link` imports what `wild` knows about the two machines, with its tests: the relocations, how each value
  is written and in which range, the relaxations and the entries of the PLT. The phases around it are written in safe
  Rust in the order `wild` has them (resolve the symbols, collect the used sections, scan the relocations, lay out,
  write), over the readers of `rt-object` and `rt-dwarf`, in one thread and without input or output. It writes only
  position-independent executables with the options of `link-command.md`. There is no incremental link: 013 FR-009 skips
  the link when nothing changed.
  The linker refuses with an error what the compilers of rt do not write: indirect functions defined in
  the program, compressed debugging information, relocations without addends, `.ctors` and `.dtors`, thin archives, the
  relocations of the large code model and of APX. On AArch64 it writes no range extension, so the code of an executable
  has a limit of 128 MiB.
- Affects: 013, 052, 058

## D-066. The startup object is a crate of its own

- Date and author: 22-12-2026, session, on 013 T006
- Context: 013 FR-005 places in `rt-runtime` the `main` that the C library calls. That function has a C name, reads the
  arguments through pointers and finds the sections of the executable with symbols that only `rt-link` defines.
  `rt-runtime` forbids `unsafe`, and a library that uses those symbols cannot be linked in a test or in the CLI.
- Decision: the crate `rt-start` holds only that: the allocator of the engine, `main`, and the symbols of the sections
  and of `rt_program_init`, the function of the compiled program that initializes the modules. It may hold `unsafe`. The toolchain
  has it as `librt_runtime.a`, a static library with everything it uses. What to do with
  the arguments and the sections is in `rt_runtime::start`, without `unsafe` and tested on every host.
  The `main` that Rust writes does not run. `rt-start` ignores `SIGPIPE` as it does, and `rt_runtime::start::arguments()`
  gives the arguments, because `std::env::args()` is empty in these executables with musl.
- Affects: 002, 012, 013, 054, 058

## D-067. Processor instructions in the copied hash and cipher crates

- Date and author: 22-12-2026, session, on 021 T001
- Context: `teseladb-hash` and `teseladb-crypto` choose at run time between portable code and the instructions of the
  processor for CRC-32C, Adler-32, SHA-1, SHA-256 and AES. A function with `#[target_feature]` is called from ordinary
  code in an `unsafe` block, because the caller answers for the processor having the instructions. Both crates deny
  `unsafe` at their root and lift that in `src/arch/`. The constitution allows `unsafe` in the modules a decision names.
- Decision: `rt-hash` and `rt-crypto` keep their `unsafe` in `src/arch/`, where every function is called after the
  detection of the instructions it uses. The rest of both crates denies it, and `cargo xtask check-deps` fails when
  another file lifts the lint. Every accelerated function has a portable one that the tests compare it with.
- Affects: 001, 011, 018, 021, 032, 046

## D-068. What is imported from `brotli`

- Date and author: 22-12-2026, session, on 021 T001
- Context: `brotli` 9.1.6 is three crates: the encoder, `brotli-decompressor` 6.4.2 and the allocator traits of
  `alloc-no-stdlib`. They carry a C interface, threads, `Read` and `Write` adapters, dictionaries given by the caller,
  windows over 16 MiB and a log of blocks for other tools. HTTP and the compression streams use none of that. The
  encoder has two tables of logarithms, one with the logarithms of the platform and one of constants.
- Decision: `rt-brotli` is one crate without `unsafe`, with the decoder, the encoder of qualities 0 to 11 and a small
  copy of the traits. What the context lists is left out with its options. The font mode stays for the WOFF2 of 045. The encoder uses the table of
  constants, so a text gives the same bytes on both processors. `Decompressor` takes the largest output it may give and
  stops with an error when a stream passes it. The names of the C code stay, with their lints off in the `Cargo.toml`
  of the crate (D-056).
- Affects: 021, 033, 045

## D-069. The roots of `rt-roots` and their limits

- Date and author: 22-12-2026, session, on 032 T001
- Context: the CCADB publishes the report of D-049 at one address and replaces it when Mozilla changes its store, so a
  SHA-256 pins the content of one day and the download fails after the next change. The report also says things that the
  certificates do not: some CAs are not trusted for certificates issued after a date, and one only for the names of its
  country.
- Decision: the repository keeps the pinned report in `crates/rt-roots/data/ccadb.csv`. `cargo xtask roots <file>` takes a new
  one when its SHA-256 is that of `scripts/fetch-pinned.sh`, and writes the table with the certificates trusted for
  websites. It stops at any value it does not know. `rt_roots::limits` gives the dates and names, and `rt-x509` applies
  them when a path ends at that anchor. The data has the license CDLA-Permissive-2.0, which D-008 admitted for
  `webpki-roots`.
- Affects: 001, 032, 034

## D-070. The `unsafe` of `rt-blake3` and `rt-random`

- Date and author: 22-12-2026, session, on 046 T001
- Context: the fast paths of `blake3` are written with the instructions of the processor, which ordinary code may only
  call in an `unsafe` block, as in D-067. The crate has them in Rust for SSE2, SSE4.1 and AVX2. For NEON it has C, and
  for AVX-512 C and assembly, which D-046 leaves out. `rt-random` asks the kernel for bytes with `getrandom(2)`, a C
  function that Rust can only declare as `unsafe`.
- Decision: `rt-blake3` keeps its `unsafe` in `src/arch/` and `rt-random` in `src/sys.rs`. The rest of both crates denies
  it. `cargo xtask check-deps` fails when another file lifts the lint. `rt-blake3` has the SSE4.1 and AVX2 paths, chosen
  when the processor has the instructions. Its NEON path is `c/blake3_neon.c` translated to Rust. The other processors
  run the portable path. SSE2 is left out because the x86-64 processors made since 2008 have SSE4.1. The tests compare
  every path with the portable one and with the reference implementation.
- Affects: 001, 006, 044, 046

## D-071. Revoked certificates and the limit of a TLS 1.2 key

- Date and author: 22-12-2026, session, on 032 FR-013 and FR-014
- Context: `rt-tls` accepted without a word a certificate whose revocation nobody had checked, also one marked
  must-staple. It had no limit of records for a TLS 1.2 key. RFC 9325 asks for a strategy against revoked certificates
  (section 7.5) and for at most 2^24.5 records with an AES-GCM key (section 4.4). Let's Encrypt closed its OCSP service in
  2025, so its certificates never have a response, and a client that required one by default could not reach those
  servers.
- Decision: a client asks for the stapled response and refuses a certificate that it says is revoked. A missing response
  is accepted, except for a must-staple certificate. `ocsp: "required"` and `crl` make the check mandatory. The client
  does not ask the CA, because that tells the CA which servers it visits and adds a request to each handshake. A CA
  certificate with the TLS feature extension imposes its features on the certificates it signs (RFC 7633, section
  4.2.2). A TLS 1.2 connection closes before the limit of its key: a renegotiation would change the key, but rt refuses
  it, as TLS 1.3 removed it and HTTP/2 forbids it (RFC 9113, section 9.2.1).
- Affects: 032, 033

## D-072. Each type of array and of promise has its own type id

- Date and author: 22-12-2026, session, on a defect of 012
- Context: every array had the type id 3 and the id of a promise depended only on how its value is held. The header is
  what tells the members of a union of pointer types, so in `number[] | string[]` and in
  `Promise<string> | Promise<Point>` the program always took the same member and read strings as numbers.
- Decision: the table of the program has an entry for each type of array and of promise, whose key is the text of the
  type, the same one in every module. The arrays of strings keep the id 3, because `rt_string_split` makes them.
  `rt_alloc_array` takes the id, which changes the ABI to its version 2. The entry of an array has the same mark as
  that of a tuple, and the ids of both follow one another, because `Array.isArray` looks for the id of an `unknown` in
  that range. The program does not look at the type of the elements in the buffer because an empty array has no buffer, and the
  buffers of `Point[]` and of `string[]` have the same type of element.
- Affects: 010, 011, 012

## D-073. The functions of `Math` come from `libm`

- Date and author: 22-12-2026, session, on 019 FR-006
- Context: ECMAScript leaves the precision of `Math.sin`, `Math.exp` and the rest to each engine. The C library of the
  system gives other digits on each platform, and the results of a compiled program would depend on where it was built
  or linked. `powf` of Rust calls that C library too, also for `**` and for the constant expressions of enums.
- Decision: `rt-libm` has 22 functions of the `libm` crate, which are those of musl in Rust. They give the same bits
  on every platform. Compiled code, the checker and the tests call them. `Math.sqrt`, `Math.floor`, `Math.ceil`,
  `Math.trunc`, `Math.abs`, `Math.min` and `Math.max` are operations of the IR, one instruction each. The results are at
  most 1 unit in the last place away from those of Node 24.14 in the reference file of the crate, 2 for `hypot`, `log10`
  and `sinh`, and 3 for `tanh`. `Math.exp(1)` is `Math.E`, as in V8.
- Affects: 004, 009, 010, 019

## D-074. The library a program names

- Date and author: 22-12-2026, session, on 007 T021
- Context: a name of the library of TypeScript without a declaration in rt read as the error type, which fits any use.
  A program that named `document`, or that called `fetch` with wrong arguments, reached the lowering without a diagnostic.
- Decision: the checker declares every name rt has. The names of the language are in `lib.d.ts` and `globals.d.ts`. The
  names of 021 are in `web.d.ts`, with the elements and the events an island takes from the browser.
  Each file is read when a program first names something of it. Any other name of the library is
  `strict::missing-library`, and `tests/library_names.rs` goes through `lib-names.txt` and fails for a name that is
  neither declared nor rejected. The contracts of 021 have the signatures of `web.d.ts`.
- The types of WebAuthn as JSON are declared for `rt:auth` (047), without `evalByCredential`, whose type is a map with
  any key.
- `ReadableStream.from` and the format `"brotli"` are declared although TypeScript 7.0.2 lacks them: the first is in the
  Streams standard and the second is JD-017. The official compiler reports both until its library has them.
- Affects: 003, 007, 019, 021

## D-075. The contracts of the library follow the rules of 003

- Date and author: 22-12-2026, session, on 016 T012
- Context: contracts of `rt:` modules had `Record<string, T>`, index signatures and `{}`, which 003 rejects in a
  program. The declarations of the library go through the same checks, so a module written as its contract said would
  not compile.
- In 003 an object has a fixed shape, with each property at a known offset. An index signature has no
  shape, and reading it by a name that is not there gives `undefined` with the type `T`. `{}` also accepts a
  number or a string.
- Decision: the rules of 003 stay and the contracts change. What a program writes in each case:
  - A map whose keys are data is a `HashMap<string, T>` of `rt:collections`: the query of a request, labels, attributes,
    headers, metadata, pragmas, environment variables, the fields of an error and the routes of `mockFetch`. A program
    writes `new HashMap([["page", "home"]])` where the contract took `{ page: "home" }`, and reads `fields.get("email")`
    where it read `fields.email`. It is the replacement that the table of 003 gives.
  - When the keys are written in the call, the program goes on writing an object literal. The function has a type
    parameter for the names, with `Record<A, T>` or a mapped type, which 003 resolves to a fixed shape: `policy`,
    `cli.command`, `defineMessages` and `select`. An action that a policy does not have is now a type error, as 047
    says. A program that gives the type
    arguments of `policy` gives the names too, `policy<User, Post, "edit">(…)`.
  - `LogFields` was `{ [k: string]: LogValue } | object`, which accepts the same values as `object`.
  - `Sendable` has `object` for the objects. Their fields are checked by the compiler, with `core::not-sendable`
    (030 FR-003).
  - `{}` in `Ctx`, `Middleware` and `Component` is `object`, which has no properties to read either.
- `every_module_has_a_contract_and_checks` in `crates/rt-cli/tests/habits.rs` checks the declarations of the 35 modules
  without exceptions.
- Affects: 003, 016, 030, 033, 034, 036, 038, 039, 044, 047, 049, 050, 051, 053, 055, 067, 069

## D-076. The vector instructions of `rt-std-json`

- Date and author: 22-12-2026, session, on 026 T005
- Context: 026 finds the tokens of a text with vector instructions, which ordinary code may only call in an `unsafe`
  block, as in D-067 and D-070. Its text asked for SSE4.2. The code only compares bytes, for which SSE2 is enough
  and no detection is needed.
- Decision: `rt-std-json` keeps its `unsafe` in `src/arch/`: the calls to the code of each processor and the loads of a
  vector from an array of its size. The rest of the crate denies it, and `cargo xtask check-deps` fails when another
  file lifts the lint. Every x86-64 processor has SSE2 and every arm64 one has NEON. AVX2 is chosen when the processor has it. The tests compare
  every path with the portable one.
- Affects: 001, 026

## D-077. The vector instructions of `rt-std-encoding`

- Date and author: 22-12-2026, session, on 027 T005
- Context: 027 asks for base64, base32 and hexadecimal with vector instructions, which ordinary code may only call in an
  `unsafe` block, as in D-067, D-070 and D-076. The algorithms need a byte shuffle, which SSE2 does not have.
- Decision: `rt-std-encoding` keeps its `unsafe` in `src/arch/`, and `cargo xtask check-deps` fails when another file
  lifts the lint. As in D-070, SSE4.1 and AVX2 are chosen when the processor has them, NEON on arm64, and the portable
  code elsewhere. Only base64 has an AVX2 path, the one SC-002 of 027 measures. The vector code does whole blocks. The
  portable code does the rest of the text and finds the place of an error. The tests compare every path with the
  portable one.
- Affects: 001, 027

## D-078. The `unsafe` of `rt-sqlite` and how it is built

- Date and author: 22-12-2026, session, on 036 T001
- Context: D-051 copies the amalgamation of SQLite, which is C. Rust calls it through declarations that it cannot check, so
  they need `unsafe`. The C compilers of the build image have the headers of glibc, while musl is what a program of rt links.
- Decision: `rt-sqlite` keeps its `unsafe` in `src/ffi.rs`: the declarations, two handles that own what they open, and the
  copies of the texts that the library lends. `cargo xtask check-deps` fails when another file lifts the lint. `build.rs`
  calls the compiler itself. It turns off the checked functions of glibc and the names of large files with `64`, which musl
  does not have. The library is serialized, so a connection can go from one thread of the blocking pool to another. It
  loads no extensions. Double quotes are only for names. Without the cross compiler, `cargo check` passes with a warning
  and programs with SQLite fail to link.
- Affects: 001, 036

## D-079. The binary `rt` unwinds a panic

- Date and author: 22-12-2026, session, on 064 FR-001
- Context: `rt lsp` answers a request whose handler panics with an error, writes the reason in the log of the editor and
  goes on. It does so with `catch_unwind`, which catches nothing under `panic = "abort"`, the choice of the `release`
  profile. The editor would lose its server at the first defect.
- Decision: the profile `toolchain` inherits `release` and unwinds. `cargo build --profile toolchain -p rt-cli` builds
  the `rt` that ships. `librt_start.a` and the programs that rt compiles keep `release`, where a panic aborts (002
  FR-022). A test of Cargo unwinds under any profile. For that reason `crates/rt-lsp/tests/profile.rs` runs a program
  built with that profile: a server that panics in every request has to answer all of them.
- Affects: 001, 058, 064

## D-080. Compiled code runs in turns that can be parked

- Date and author: 23-12-2026, session, on 009 T019
- Context: FR-012 of 009 made a loop inside an `async` function yield through its state machine. The function would have been
  suspended in the middle of synchronous code. Other microtasks of the same request would have run there and changed its
  data between two statements, which JavaScript never allows. The runtime also ran microtasks on
  the stack of the reactor, where nothing can yield.
- Decision: all compiled code runs on a stack of the thread facility of the engine. A turn that yields is parked whole.
  Each continuation of a promise records the request that was running when it was registered, so a microtask always has
  an owner, also when its state is in the heap. The microtasks of a request with a parked turn wait for that turn.
  Module initialization has the core as its owner. The arena of a parked turn is released when the turn ends, also when
  its task was dropped before.
- The stack has 1 MiB, of which the last 64 KiB are for the runtime (005 FR-018). It comes from the memory of the core, so
  the number of parked turns has a limit: 32, which is 33 MiB of stacks at most with the one in use. Above the limit a turn
  does not yield. The core then has the latency of its longest turns.
- Other requests of the core run while a turn is parked, so they can change the bindings of the modules in the middle of
  a loop. JD-052 records it.
- Affects: 002, 005, 009, 011

## D-081. The first blocks of an arena are small

- Date and author: 23-12-2026, session, on 009 T017
- Context: SC-002 of 009 gives an awaiting request under 2 KiB beyond its connection buffers. Every arena started with a
  block of 64 KiB, and an awaiting request keeps its arena, so each one kept at least one page of 4 KiB resident and
  64 KiB reserved from the memory of the core, which is 3 GiB for 50,000 requests.
- Decision: the first block of an arena has 1 KiB, the second 4 KiB, the third 16 KiB, and the others the size of
  `gc.arena_block`. The pool has a free list for each size. A 1 MiB chunk is cut in blocks of one size.
- An arena that grows past 21 KiB takes three blocks more than before. A core that has used the four sizes reserves up to
  3 MiB more, of which only the pages in use are resident.
- Affects: 009, 011

## D-082. The engine reads into the memory of a `Bytes`

- Date and author: 23-12-2026, session, on 024 T008
- Context: 024 FR-003 asks that a `Bytes` has what a socket or a file gave without a copy, and that the memory is free
  when the last one dies. The plan was a `Bytes` with a handle to a `temporary_buffer` of the engine. The memory of that
  buffer comes from `malloc`, while the elements of an array follow a preamble that the collector reads, and an arena
  runs no finalizers that could release it.
- Decision: the memory is an array of the heap from the start. `rt-std-bytes` lends its elements to the engine as a
  `temporary_buffer` whose deleter keeps the array alive. When the read ends, the array goes to the `Bytes`. The
  collector does not move it, and frees it when nothing has it, also when the `Bytes` was in an arena.
- `rt-std-bytes` keeps its `unsafe` in `src/shared.rs`. The rest of the crate denies it, and `cargo xtask check-deps`
  fails when another file lifts the lint.
- A `Bytes` with a few bytes of a read keeps the memory of the whole read.
- Affects: 001, 024, 031, 032
