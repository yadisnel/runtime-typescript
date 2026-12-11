# rt

rt is a runtime for web applications and APIs. You write a strict subset of TypeScript; rt compiles it ahead of time to
machine code and links it with a runtime written in Rust that runs one thread per core and shares no mutable memory
between cores. The result is one static Linux executable for x86_64 or arm64, with the standard library, the assets and
the prerendered pages inside.

This repository holds everything: the specifications, the compiler, the runtime, the standard library, the CLI, the
package registry, the system tests, the benchmarks, the editor extension and the examples.

## Layout

| Path | Contents |
| --- | --- |
| `.specify/` | Spec Kit with the [constitution](.specify/memory/constitution.md), its templates and its scripts |
| `specs/` | One folder per specification, in the order below |
| `docs/` | [Decisions](docs/decisions.md), [JavaScript divergences](docs/js-divergences.md), [glossary](docs/glossary.md), [code origin](docs/origin.md), [design document map](docs/design-map.md), [tracking](docs/tracking.md), audits |
| `crates/` | Cargo workspace: compiler (`rtc-*`), runtime (`rt-engine`, `rt-runtime`, `rt-gc`, `rt-abi`), native standard library (`rt-std-*`), CLI (`rt-cli`) and `xtask` |
| `std/` | The standard library written in rt's strict TypeScript, one folder per `rt:*` module |
| `registry/` | The package registry, an rt application |
| `e2e/` | System tests of the CLI, the examples and the life cycle of an executable |
| `bench/` | Performance scenarios against Node, Bun and Rust with axum |
| `editors/` | The VS Code extension and the configuration for other editors |
| `examples/` | The example applications that close each milestone |
| `scripts/` | The checks of traceability, of the API inventory and of prose over the specifications |

## Checks of the specifications

```sh
scripts/check-traceability.sh   # every requirement has tasks; every task cites requirements of its specification
scripts/check-api.sh            # every public symbol of an API contract has a signature and a task
scripts/check-prose.sh          # the prose rules of the project common block, in English
```

## Specifications

The milestones are those of chapter 16 of the design document. A specification may have tasks in several
milestones; its row shows the milestone where it starts. Implement them milestone by milestone; within a milestone,
in this order. A specification depends only on specifications of its own or an earlier milestone, and within its
milestone only on those above it. A task that needs a specification of a later milestone says so ("M3, once 033 exists:") and is
done in that milestone.

| # | Specification | Milestone | Depends on |
| --- | --- | --- | --- |
| 001 | [Foundation](specs/001-foundation/spec.md): workspace, toolchain, gates, CI, copying and importing code, origin register | M0 | |
| 002 | [Runtime engine](specs/002-runtime-engine/spec.md): the Upstream engine copied and adapted to one thread per core | M0 | 001 |
| 003 | [Strict language](specs/003-strict-language/spec.md): the accepted subset of TypeScript and every rejection rule | M0 | 001 |
| 004 | [Numbers and strings](specs/004-numbers-and-strings/spec.md): native integer types, `decimal`, WTF-8 strings | M0 | 003 |
| 005 | [Errors and exceptions](specs/005-errors-and-exceptions/spec.md): `throw`, `try`, zero-cost unwinding, 500 on uncaught | M1 | 003 |
| 006 | [Parser and module graph](specs/006-parser-and-modules/spec.md): SWC, resolution of `rt:*`, `crate:*`, packages and paths | M0 | 001 |
| 007 | [Type checker](specs/007-type-checker/spec.md): the own checker of the subset, checked against the official compiler | M0 | 003, 006 |
| 008 | [Analysis](specs/008-analysis/spec.md): shapes, integer inference, escape analysis, devirtualization, monomorphization | M0 | 007 |
| 009 | [IR and lowering](specs/009-ir-and-lowering/spec.md): typed IR, async and generators to state machines, closures, unwinding tables | M0 | 008 |
| 010 | [ABI and value representation](specs/010-abi-and-values/spec.md): layouts, strings, arrays, closures, vtables, calls into the runtime | M0 | 009 |
| 011 | [Memory, the collector and the arenas](specs/011-memory-gc-arenas/spec.md): per-core heap, mark-sweep, generations, request arenas | M0 | 002, 010 |
| 012 | [Cranelift code generation](specs/012-codegen-cranelift/spec.md): development builds | M0 | 009, 010 |
| 013 | [Linking and the executable](specs/013-linking-and-binary/spec.md): `rt-link`, musl, targets, embedded data | M0 | 012 |
| 014 | [Prototype: the fetch handler](specs/014-prototype-fetch-handler/spec.md): the M0 exit criterion | M0 | 002, 011, 013 |
| 015 | [Compile-time evaluation](specs/015-comptime/spec.md): `comptime` in a child process with capabilities | M1 | 012 |
| 016 | [Diagnostics](specs/016-diagnostics/spec.md): format, codes and the full catalogue | M0 | 007 |
| 017 | [Debugging and stack traces](specs/017-debugging-and-stack-traces/spec.md): DWARF, `.rt_lines`, profilers | M4 | 013 |
| 018 | [Incremental compilation and cache](specs/018-incremental-compilation/spec.md) | M2 | 012 |
| 019 | [Language core](specs/019-language-core/spec.md): `Array`, `Map`, `Set`, `String`, `Promise`, `JSON`, `Date`, `RegExp`, `Math`, `Intl`… | M1 | 010, 011 |
| 020 | [Differential tests](specs/020-differential-tests/spec.md): rt against a reference JavaScript engine | M1 | 019 |
| 021 | [Web standards](specs/021-web-standards/spec.md): `fetch`, `Request`, `Response`, `URL`, streams, `crypto.subtle`… | M2 | 019 |
| 022 | [`rt:num`](specs/022-rt-num/spec.md) | M1 | 004 |
| 023 | [`rt:collections`](specs/023-rt-collections/spec.md) | M1 | 019 |
| 024 | [`rt:bytes`](specs/024-rt-bytes/spec.md) | M2 | 019 |
| 025 | [`rt:text`](specs/025-rt-text/spec.md) | M2 | 024 |
| 026 | [`rt:json`](specs/026-rt-json/spec.md) | M2 | 019, 048 |
| 027 | [`rt:encoding`](specs/027-rt-encoding/spec.md) | M2 | 024, 048 |
| 028 | [`rt:time`](specs/028-rt-time/spec.md) | M2 | 022 |
| 029 | [`rt:result`](specs/029-rt-result/spec.md) | M1 | 005 |
| 030 | [`rt:core`, `rt:sync` and `rt:timer`](specs/030-rt-core-sync-timer/spec.md) | M1 (backends: M2) | 002, 027, 037 |
| 031 | [`rt:fs`](specs/031-rt-fs/spec.md) | M2 | 002, 024 |
| 032 | [`rt:net`](specs/032-rt-net/spec.md): TCP, UDP, TLS, DNS, automatic HTTPS with ACME | M2 | 002, 024 |
| 033 | [`rt:http` server](specs/033-rt-http-server/spec.md): server, file routes, middleware, context, HTTP/1.1 and HTTP/2 | M2 | 021, 032 |
| 034 | [`rt:http` client](specs/034-rt-http-client/spec.md) | M2 | 033 |
| 035 | [`rt:ws` and `rt:sse`](specs/035-rt-ws-sse/spec.md) | M2 | 033 |
| 036 | [`rt:sql` and its drivers](specs/036-rt-sql-and-drivers/spec.md): PostgreSQL, MySQL, SQLite, migrations, queries checked against the schema | M2 | 032 |
| 037 | [`rt:redis`, `rt:cache` and `rt:nats`](specs/037-rt-redis-cache-nats/spec.md) | M2 | 032 |
| 038 | [`rt:log`](specs/038-rt-log/spec.md) | M2 | 030 |
| 039 | [`rt:cli` and `rt:config`](specs/039-rt-cli-config/spec.md) | M2 | 026, 048 |
| 040 | [CLI and project](specs/040-cli-and-project/spec.md): every `rt` command, `rt.toml`, `rt.lock`, `rt new`, the experimental `rtx:*` modules | M0 | 013 |
| 041 | [`rt dev`](specs/041-rt-dev/spec.md): watch, rebuild, socket handover, island hot reload | M2 | 018, 040 |
| 042 | [`rt:ui` and SSR](specs/042-rt-ui-ssr/spec.md): JSX, signals, components, streaming, `Suspense`, `Head`, forms | M3 | 033 |
| 043 | [Islands and static pages](specs/043-islands-and-static-pages/spec.md) | M3 | 042, 015 |
| 044 | [Server functions](specs/044-server-functions/spec.md): `query`, `action`, `stream`, `task`, forms with optimistic UI, scheduled jobs | M3 | 043, 048 |
| 045 | [Assets](specs/045-assets/spec.md): images, CSS modules, fonts, hashing, serving | M3 | 042 |
| 046 | [`rt:crypto`](specs/046-rt-crypto/spec.md) | M3 | 024 |
| 047 | [`rt:auth`](specs/047-rt-auth/spec.md): sessions, signed cookies, JWT, argon2, OAuth2/OIDC | M3 | 046, 034 |
| 048 | [`rt:validate`](specs/048-rt-validate/spec.md) | M1 | 008 |
| 049 | [`rt:i18n`](specs/049-rt-i18n/spec.md) | M3 | 019 |
| 050 | [`rt:mail`](specs/050-rt-mail/spec.md) | M3 | 032, 042 |
| 051 | [`rt:storage` and image transforms](specs/051-rt-storage-and-images/spec.md) | M3 | 034, 045 |
| 052 | [LLVM code generation](specs/052-codegen-llvm/spec.md): release builds and LTO, through own bindings | M4 | 012 |
| 053 | [Observability](specs/053-observability/spec.md): `rt:metrics`, `rt:trace`, endpoints, error reports, Web Vitals, profiles, size analysis | M4 | 038 |
| 054 | [Production life cycle](specs/054-production-lifecycle/spec.md): startup, health, shutdown, handover, failures | M4 | 033, 053 |
| 055 | [`rt:test` and `rt bench`](specs/055-rt-test-and-bench/spec.md): tests in process and in the browser | M4 | 033 |
| 056 | [Secure defaults](specs/056-secure-defaults/spec.md) | M4 | 044, 047 |
| 057 | [Performance](specs/057-performance/spec.md): the `bench/` scenarios of chapter 14 | M4 | 054 |
| 058 | [Toolchain distribution](specs/058-toolchain-distribution/spec.md): archives, signatures, `install.sh`, `rt upgrade` | M4 | 052 |
| 059 | [Dependencies](specs/059-dependencies/spec.md): resolution, `rt.lock`, `rt add`, `rt audit`, workspaces and module boundaries | M5 | 040 |
| 060 | [FFI](specs/060-ffi/spec.md): Rust crates with `#[rt::export]` and C libraries | M5 | 059 |
| 061 | [Registry](specs/061-registry/spec.md): the service and `rt publish` | M5 | 059 |
| 062 | [`rt doc`](specs/062-rt-doc/spec.md) | M5 | 007 |
| 063 | [`rt fmt` and `rt lint`](specs/063-fmt-and-lint/spec.md) | M5 | 006 |
| 064 | [LSP and editors](specs/064-lsp-and-editors/spec.md) | M5 | 016, 018 |
| 065 | [System tests and examples](specs/065-e2e-and-examples/spec.md) | M0 | 040 |
| 066 | [Data cache and partial prerendering](specs/066-data-cache-and-partial-prerendering/spec.md): `cached`, tags, `updateTag`, static shells with streamed holes, draft mode, static export | M3 | 043, 030 |
| 067 | [Client router and navigation](specs/067-client-router-and-navigation/spec.md): `Link`, prefetch, soft navigation, route conventions, parallel routes and intercepting routes | M3 | 043 |
| 068 | [Metadata, SEO and page resources](specs/068-metadata-seo-and-page-resources/spec.md): metadata API, sitemaps, social images, scripts, Early Hints | M3 | 042, 045 |
| 069 | [Content collections and MDX](specs/069-content-and-mdx/spec.md) | M3 | 042, 015 |
| 070 | [Development with AI agents](specs/070-ai-agent-development/spec.md): `rt migrate`, agent skills, evaluation corpus | M5 | 040, 064 |
