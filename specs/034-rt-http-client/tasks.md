# Tasks: 034 `rt:http` client

**Input**: [spec.md](./spec.md), [plan.md](./plan.md), [contracts/](./contracts/).

Tests of each story come first and are seen to fail.

## Phase 1: tests first
- [ ] T001 [US1] `std/http/client/tests/`: local test server fixture with every behaviour of the acceptance scenarios; fail first (FR-001, FR-004, FR-005)
- [ ] T002 [US2] `std/http/client/tests/`: pool and multiplexing tests; fail first (FR-002, FR-003)

## Phase 2: the client
- [ ] T003 [US1] `std/http/client/` and `crates/rt-std-http`: `httpClient`, `HttpClient`, `HttpClient.prototype.request`, `HttpClient.prototype.get`, `HttpClient.prototype.post`, `HttpClient.prototype.put`, `HttpClient.prototype.patch`, `HttpClient.prototype.delete`, `HttpClient.prototype.head`, `HttpClient.prototype.getJson`, `HttpClient.prototype.postJson`, `HttpClient.prototype.stats`, `HttpClient.prototype.close`, `CookieJar` (FR-001, FR-002, FR-003, FR-004, FR-005, FR-006, FR-007)
- [ ] T004 [US1] `std/http/client/` and `crates/rt-std-http`: `CookieJar.prototype.get`, `CookieJar.prototype.set`, `CookieJar.prototype.clear`, `CookieJar.prototype.toJSON`, `CookieJar.fromJSON`, `HttpClientError`, `ClientRequestInit` (FR-001, FR-005, FR-007)
- [ ] T005 `crates/rt-std-http/src/client/pool.rs`: per-core pools (FR-002)
- [ ] T006 `crates/rt-std-http/src/client/h2.rs`: HTTP/2 client streams on the 033 implementation (FR-003)
- [ ] T007 proxy and `CONNECT` support (FR-006)
- [ ] T008 `std/http/client/client.ts`: cancellation and trace propagation (FR-007, FR-008)

## Fuzzing (D-054)

- [ ] T009 `fuzz/targets/h1_response.rs`, `h2_client_frames.rs`, `set_cookie.rs`, with seed corpora, run by `cargo xtask fuzz` for 24 hours on both architectures before closing (FR-001)

## Security review (D-054)

- [ ] T010 `std/http/client/tests/`: SSRF corpus and DNS rebinding test with a controlled resolver; fail first (FR-009, SC-004)
- [ ] T011 M3, once 051 exists: `crates/rt-std-http/src/client/policy.rs`: the `outbound policy` and `strictPolicy`, from the logic of `viuzi-safeurl`, applied to `fetch` (021), the client, the image route (051) and webhooks (FR-009)
## Phase 3: closing
- [ ] T012 leak test and comparison with `reqwest` (SC-002, SC-003)
- [ ] T013 `docs/tracking.md`: coverage at 95 % (SC-001)

