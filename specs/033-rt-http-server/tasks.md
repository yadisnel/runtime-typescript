# Tasks: 033 `rt:http` server

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: copied and imported code (D-046)

- [x] T001 `crates/rt-http-proto` copied from `teseladb-http` for HTTP/1.1 parsing, HTTP/2, HPACK and SSE, `crates/rt-compress` copied from `teseladb-compress` for zstd; `compress` also uses `rt-deflate` and `rt-brotli` of 021 (FR-003, FR-004, FR-010)

## Phase 2: tests first
- [ ] T002 [US1] `examples/rest-api` routes and `e2e/tests/routes.rs`: methods, 404, 405, typed params; fail first (FR-005, FR-006, FR-008)
- [ ] T003 [US2] `crates/rtc-tests/middleware/`: typed middleware programs, accepted and rejected (FR-007)
- [ ] T004 [US3] `std/http/server/tests/`: h2spec and HTTP/1.1 conformance harness in the Linux image; fail first (FR-003, FR-004, SC-001)
- [ ] T005 [US4] `std/http/server/tests/`: limit tests of D-035 and rate-limit tests (FR-010)

## Phase 3: the server
- [ ] T006 [US1] `std/http/server/` and `crates/rt-std-http`: `serve`, `Server.prototype.port`, `Server.prototype.stop`, `FetchApp`, `route`, `router`, `middleware`, `Ctx`, `Ctx.of`, `Ctx.prototype.req`, `Ctx.prototype.url`, `Ctx.prototype.method`, `Ctx.prototype.params`, `Ctx.prototype.query`, `Ctx.prototype.body` (FR-001, FR-002, FR-005, FR-006, FR-007, FR-008)
- [ ] T007 [US1] `std/http/server/` and `crates/rt-std-http`: `Ctx.prototype.headers`, `Ctx.prototype.cookies`, `Ctx.prototype.ip`, `Ctx.prototype.traceId`, `Ctx.prototype.signal`, `Ctx.prototype.set`, `Ctx.prototype.get`, `Ctx.prototype.state`, `Ctx.prototype.json`, `Ctx.prototype.text`, `Ctx.prototype.html`, `Ctx.prototype.redirect`, `Ctx.prototype.notFound`, `Ctx.prototype.status` (FR-001, FR-008, FR-010)
- [ ] T008 [US1] `std/http/server/` and `crates/rt-std-http`: `Ctx.prototype.stream`, `Ctx.prototype.file`, `Ctx.prototype.header`, `Ctx.prototype.answered`, `Ctx.prototype.waitUntil`, `Cookies`, `Cookies.of`, `Cookies.prototype.get`, `Cookies.prototype.getAll`, `Cookies.prototype.set`, `Cookies.prototype.delete`, `parseCookie`, `serializeCookie`, `CookieOptions`, `cors`, `compress`, `securityHeaders` (FR-001, FR-009, FR-010)
- [ ] T009 [US1] `std/http/server/` and `crates/rt-std-http`: `rateLimit`, `bodyLimit`, `requestTimeout`, `serveDir`, `requestLog`, `HttpError` (FR-001, FR-009, FR-010, FR-011)
- [ ] T010 `crates/rt-std-http/src/h1.rs` on the HTTP/1.1 parser and writer of `rt-http-proto` over the engine's sockets, zero-copy headers; 014's example moved onto it with its tests green (FR-003)
- [ ] T011 `crates/rt-http-proto/src/http2*.rs`, served by `crates/rt-std-http/src/fetch_bridge.rs`: frames, HPACK, flow control, priorities, `GOAWAY` (FR-004)
- [ ] T012 `crates/rtc-resolve/src/route_tree.rs` with `tests/route_tree.rs`, `std/web/router.ts` with `crates/rtc-tests/std/http/router.ts`, then the router that `crates/rtc-types/src/application.rs` writes: decision-tree router generation from route files and literal arrays, as `contracts/router.md` says (FR-005, FR-006)
- [ ] T013 per-folder middleware chains and typed `ctx.set` (FR-007)
- [ ] T014 `std/http/server/ctx.ts`: decoding of params, query and bodies with 048 validators and RFC 9457 problems (FR-008)
- [ ] T015 streaming, `sendfile`, conditional and range requests (FR-009)
- [ ] T016 defaults for cookies, security headers and request logs, configurable in `rt.toml` (FR-010)
- [ ] T017 `HttpError` mapping and the 005 error path (FR-011)
- [ ] T018 `crates/rt-std-http/src/serve.rs`: per-route metrics (FR-012)
- [ ] T019 `crates/rt-std-http/src/serve.rs`: per-core server on the listeners of 002 (FR-002)

## Additions from the modern-frameworks review (D-039)

- [ ] T020 `crates/rt-std-http/tests/routing.rs` and `crates/rt-project/tests/manifest.rs`: routing corpus of redirects, rewrites, trailing slashes, base path and hosts; fail first (FR-013, FR-014, SC-004)
- [ ] T021 `[[redirects]]`, `[[rewrites]]`, `[routing]` and `host folders` in `crates/rt-project/src/routing.rs` and `crates/rt-std-http/src/routing.rs`, and the hosts in the router (FR-013, FR-014)

## Fuzzing (D-054)

- [ ] T022 `fuzz/targets/h1_request.rs`, `h2_frames.rs`, `hpack.rs`, `cookies.rs`, `router_paths.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)

## Security review (D-054)

- [ ] T023 `crates/rt-http-proto/src/http2_tests.rs` and `crates/rt-std-http/tests/fetch_bridge.rs`: abuse test clients for Rapid Reset, CONTINUATION floods, HPACK bombs, control-frame floods and zero windows; fail first (FR-015, SC-005)
- [ ] T024 `[limits.h2]` enforcement in `crates/rt-http-proto/src/http2_abuse.rs` with `GOAWAY` codes and metrics (FR-015)
- [ ] T025 `decodeBody` and `[limits.multipart]` in `crates/rt-std-http/src/message.rs` and `crates/rt-std-web/src/multipart.rs`, with their tests (FR-016)
## Phase 4: closing
- [ ] T026 M4, once 057 exists: `docs/tracking.md`: TechEmpower comparison with axum through 057 and routing benchmark (SC-002, SC-003)
- [ ] T027 coverage of `std/http/server/` and `rt-std-http` at 95 % (SC-001)
- [ ] T028 `crates/rt-std-http/tests/limits.rs` and `e2e/tests/settings.rs` first, then `crates/rt-project/src/settings.rs`, `crates/rt-runtime/src/settings.rs`, `crates/rt-std-http/src/limits.rs` and `connection.rs`: `[limits]`: what it, `server`, `gc` and `blocking` of `rt.toml` set goes in the executable and reaches the cores, the heaps and the server, with the time to answer a request (FR-003, FR-015)
